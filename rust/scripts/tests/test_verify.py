"""verify.sh repeats the `verify` job of the workflow and stops at its first
failure. It runs here against executables that log their calls: nothing is
built or copied into the smoke project, and nothing reaches Godot or the
network."""
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

RUST = Path(__file__).resolve().parents[2]
SCRIPT = RUST / "scripts" / "verify.sh"
WORKFLOW = RUST.parent / ".github" / "workflows" / "rust.yml"
PYTHON_TESTS = "python3 -m unittest discover -s scripts/tests"
BUILDS = ["cargo build --locked --workspace --release", "cargo build --locked --workspace"]
DRIVER = "./voxel-gdext/smoke_test/run_smoke_test.sh --script-callbacks"
PROBE = "git ls-remote --exit-code https://github.com/RustSec/advisory-db.git HEAD"
AUDITS = ["cargo audit --deny warnings --file Cargo.lock",
          "cargo audit --deny warnings --file fuzz/Cargo.lock",
          "cargo audit --deny warnings --file standalone-world/Cargo.lock",
          "cargo audit --deny warnings --file riven-host/Cargo.lock",
          "cargo audit --deny warnings --file voxel-jolt/Cargo.lock"]
HOST = "aarch64-apple-darwin"
TSAN = f"cargo +nightly test -p tsan -Zbuild-std --target {HOST} --lib --tests -- --test-threads=1"
NOT_GIVEN = ["[skip] Godot smoke driver: --with-godot not given",
             "[skip] API dumps and comparison: --with-api not given",
             "[skip] ThreadSanitizer tests: --with-tsan not given",
             "[skip] cargo audit: --with-audit not given"]
REFERENCE = "python3 voxel-gdext/api/render_class_reference.py --check "
COMPARE = "python3 voxel-gdext/api/compare_upstream.py"
API_DUMP = "godot --headless --path voxel-gdext/smoke_test --script api_dump.gd -- "
GATE = ("[skip] API comparison as a gate: compare_upstream.py takes no --fail-on-differ; "
        "the report above did not fail the run")

STUB = """#!/usr/bin/env bash
# Logs "<name> <arguments>" and answers 0, or VERIFY_STUB_CODE where the call
# is VERIFY_STUB_FAIL. A call ending in --help prints VERIFY_STUB_HELP.
NAME="${0##*/}"
echo "$NAME $*" >> "$VERIFY_STUB_LOG"
[[ "$NAME $*" == "${VERIFY_STUB_FAIL:-}" ]] && exit "${VERIFY_STUB_CODE:-1}"
[[ "${@: -1}" == --help && -n "${VERIFY_STUB_HELP:-}" ]] && echo "$VERIFY_STUB_HELP"
exit 0
"""


def workflow_job(name):
    """The lines of the workflow's job `name`, without their indentation."""
    job, lines = None, []
    for line in WORKFLOW.read_text(encoding="utf-8").splitlines():
        stripped = line.strip()
        if line.startswith("  ") and not line.startswith("   ") and stripped.endswith(":"):
            job = stripped[:-1]
        if job == name:
            lines.append(stripped)
    return lines


def workflow_cargo_commands():
    """The `cargo` commands of the workflow's `verify` job, in its order."""
    return [
        line.removeprefix("run: ") for line in workflow_job("verify")
        if line.removeprefix("run: ").startswith("cargo ")
    ]


def documented_tsan():
    """The TSan command as AGENTS.md writes it, between backticks."""
    text = (RUST.parent / "AGENTS.md").read_text(encoding="utf-8")
    found = re.search(r"cargo \+nightly test -p tsan[^`]*", text)
    assert found, "AGENTS.md no longer gives the TSan command"
    return found.group(0)


def documented_reference():
    """The two lines cpp-baseline/README.md has a clone fetch the pinned
    revision with."""
    text = (RUST / "cpp-baseline" / "README.md").read_text(encoding="utf-8")
    found = re.findall(r"^(?:pin=|git fetch --no-tags )[^\n]*", text, re.M)
    assert len(found) == 2, "cpp-baseline/README.md no longer gives the fetch commands"
    return found


class VerifyScript(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.work = Path(work.name)
        self.log = self.work / "calls"
        self.bin = self.work / "bin"
        self.bin.mkdir()
        rustc = self.bin / "rustc"
        rustc.write_text(f"#!/bin/sh\necho 'host: {HOST}'\n")
        rustc.chmod(0o755)

    def stub(self, *names):
        """Executables on PATH that log a call and answer as `verify` says."""
        for name in names:
            path = self.bin / name
            path.write_text(STUB, encoding="utf-8")
            path.chmod(0o755)

    def verify(self, *arguments, fail=None, code=0, godot=None, help=None):
        """What verify.sh printed and its code, run from another directory with
        the stubs first on PATH. A call equal to `fail` answers `code`, and a
        call ending in --help prints `help`. Only PATH comes from the caller's
        environment: the script reads GODOT and CARGO_TARGET_DIR, which would
        change what it prints."""
        environment = {"PATH": f"{self.bin}{os.pathsep}{os.environ['PATH']}",
                       "HOME": str(self.work), "TMPDIR": str(self.work),
                       "VERIFY_STUB_LOG": str(self.log)}
        if fail is not None:
            environment.update(VERIFY_STUB_FAIL=fail, VERIFY_STUB_CODE=str(code))
        if godot is not None:
            environment["GODOT"] = godot
        if help is not None:
            environment["VERIFY_STUB_HELP"] = help
        self.log.unlink(missing_ok=True)
        return subprocess.run([str(SCRIPT), *arguments], cwd=self.work, env=environment,
                              capture_output=True, text=True)

    def calls(self):
        """What the stubs were asked, in order: the calls of the last run."""
        if self.log.exists():
            return self.log.read_text(encoding="utf-8").splitlines()
        return []

    @staticmethod
    def commands(result):
        """The commands verify.sh announced, in their order."""
        return [line[3:] for line in result.stdout.splitlines() if line.startswith(">> ")]

    @staticmethod
    def skips(result):
        return [line for line in result.stdout.splitlines() if line.startswith("[skip] ")]

    def test_dry_run_prints_the_verify_job_then_the_python_tests(self):
        self.stub("cargo", "python3")
        result = self.verify("--dry-run")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.commands(result), workflow_cargo_commands() + [PYTHON_TESTS])
        self.assertEqual(self.calls(), [])

    def test_the_steps_wait_for_their_flag_and_say_so(self):
        self.stub("cargo", "godot", "cargo-audit", "git")
        result = self.verify("--dry-run")
        self.assertEqual(self.skips(result), NOT_GIVEN)
        result = self.verify("--dry-run", "--with-godot", "--with-api", "--with-tsan", "--with-audit")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.skips(result), [])
        self.assertEqual(self.calls(), [])
        commands = self.commands(result)
        base = workflow_cargo_commands() + [PYTHON_TESTS]
        self.assertEqual(commands[:len(base)], base)
        commands = commands[len(base):]
        self.assertEqual(commands[0], DRIVER)
        library = "dylib" if sys.platform == "darwin" else "so"
        self.assertEqual(commands[1], "cargo build --locked -p voxel-gdext --features script-callbacks")
        self.assertEqual(commands[2], f"cp target/debug/libvoxel_gdext.{library}"
                                       f" voxel-gdext/smoke_test/libvoxel_gdext.{library}")
        dumps = [command.split(" -- ")[0] for command in commands[3:5]]
        self.assertEqual(dumps, ["godot --headless --path voxel-gdext/smoke_test --script api_dump.gd",
                                 "godot --headless --path voxel-gdext/smoke_test --script class_dump.gd"])
        # The comparison reads the API dump the step has just made.
        self.assertEqual(commands[5], "python3 voxel-gdext/api/compare_upstream.py --fail-on-differ "
                                       + commands[3].split(" -- ")[1])
        self.assertEqual(commands[6], REFERENCE + commands[4].split(" -- ")[1])
        self.assertEqual(commands[7].split("RUSTFLAGS=-Zsanitizer=thread ", 1)[1], documented_tsan().replace("x86_64-unknown-linux-gnu", HOST))
        self.assertEqual(commands[8:], AUDITS)
        self.assertEqual(len(commands), 8 + len(AUDITS))
        self.assertEqual(list(self.work.glob("voxel-verify-api.*")), [])

    def test_the_callers_godot_and_target_dir_do_not_change_the_printed_commands(self):
        # A shell with these set would print another binary and another copy.
        library = "dylib" if sys.platform == "darwin" else "so"
        with patch.dict(os.environ, {"GODOT": "/opt/godot-4.8", "CARGO_TARGET_DIR": "/elsewhere/target"}):
            result = self.verify("--dry-run", "--with-api")
        self.assertEqual(result.returncode, 0, result.stderr)
        commands = self.commands(result)
        self.assertIn(f"cp target/debug/libvoxel_gdext.{library}"
                      f" voxel-gdext/smoke_test/libvoxel_gdext.{library}", commands)
        self.assertTrue(any(command.startswith("godot --headless --path voxel-gdext/smoke_test"
                                              " --script api_dump.gd -- ") for command in commands))

    def test_api_comparison_gates_only_where_the_tool_takes_the_flag(self):
        # The copy is a stub: the real one would replace the smoke project's
        # library with whatever the target directory holds.
        self.stub("cargo", "python3", "godot", "cp")
        library = "dylib" if sys.platform == "darwin" else "so"
        for help_text, takes_flag in [(None, False), ("  --strict         fail when anything differs", False),
                                      ("  --fail-on-differ  fail where a declaration differs", True)]:
            with self.subTest(help=help_text):
                result = self.verify("--with-api", help=help_text)
                self.assertEqual(result.returncode, 0, result.stderr)
                calls = self.calls()
                base = workflow_cargo_commands() + [
                    PYTHON_TESTS, "cargo build --locked -p voxel-gdext --features script-callbacks",
                    f"cp target/debug/libvoxel_gdext.{library} voxel-gdext/smoke_test/libvoxel_gdext.{library}"]
                self.assertEqual(calls[:len(base)], base)
                calls = calls[len(base):]
                self.assertTrue(calls[0].startswith(API_DUMP), calls)
                dump = calls[0][len(API_DUMP):]
                self.assertEqual(calls[1:3], [
                    "godot --headless --path voxel-gdext/smoke_test --script class_dump.gd -- "
                    + dump.rsplit("/", 1)[0] + "/class_dump.json",
                    COMPARE + " --help"])
                flag = "--fail-on-differ " if takes_flag else ""
                self.assertEqual(calls[3:], [f"{COMPARE} {flag}{dump}",
                                             REFERENCE + dump.rsplit("/", 1)[0] + "/class_dump.json"])
                # A report that did not gate says so; a gate has nothing to say.
                self.assertEqual(GATE in self.skips(result), not takes_flag)
                self.assertEqual(list(self.work.glob("voxel-verify-api.*")), [])

    def test_skip_build_leaves_out_the_two_builds(self):
        unbuilt = [command for command in workflow_cargo_commands() if command not in BUILDS]
        result = self.verify("--dry-run", "--skip-build")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.commands(result), unbuilt + [PYTHON_TESTS])
        self.assertEqual(self.skips(result)[:2], [f"[skip] {build}: --skip-build" for build in BUILDS])
        self.stub("cargo", "python3")
        result = self.verify("--skip-build")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.calls(), unbuilt + [PYTHON_TESTS])

    def test_runs_the_commands_in_order_and_stops_at_the_first_failure(self):
        self.stub("cargo", "python3")
        expected = workflow_cargo_commands() + [PYTHON_TESTS]
        clippy = "cargo clippy --locked -p voxel-gdext --all-targets --features script-callbacks -- -D warnings"
        for failing, code in [(None, 0), ("cargo fmt -p voxel-core -p voxel-gdext -p voxel-rapier -p riven-crowd -p tsan --check", 101), (clippy, 1),
                              ("cargo build --locked --workspace", 2), (PYTHON_TESTS, 3)]:
            with self.subTest(failing=failing):
                result = self.verify(fail=failing, code=code)
                self.assertEqual(result.returncode, code, result.stderr)
                ran = expected if failing is None else expected[:expected.index(failing) + 1]
                self.assertEqual(self.calls(), ran)
                if failing is None:
                    self.assertEqual(result.stdout.strip().splitlines()[-1],
                                     f"verify: OK, {len(expected)} steps run, 4 skipped")
                else:
                    self.assertEqual(result.stderr.strip(), f"verify: exited {code}: {failing}")

    def test_audit_needs_cargo_audit_and_a_network(self):
        self.stub("cargo", "python3", "git")
        asked = workflow_cargo_commands() + [PYTHON_TESTS]
        result = self.verify("--with-audit", fail="cargo audit --version", code=101)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.skips(result)[-1], "[skip] cargo audit: cargo-audit is not installed "
                                                  "(cargo install cargo-audit --locked)")
        self.assertEqual(self.calls(), asked + ["cargo audit --version"])
        result = self.verify("--with-audit", fail=PROBE, code=128)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue(self.skips(result)[-1].startswith("[skip] cargo audit: no network"))
        self.assertEqual(self.calls(), asked + ["cargo audit --version", PROBE])
        result = self.verify("--with-audit")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.calls(), asked + ["cargo audit --version", PROBE, *AUDITS])
        self.assertNotIn("cargo audit", "".join(self.skips(result)))
        result = self.verify("--with-audit", fail=AUDITS[1], code=5)
        self.assertEqual(result.returncode, 5)
        self.assertEqual(self.calls()[-2:], AUDITS[:2])
        self.assertEqual(result.stderr.strip(), f"verify: exited 5: {AUDITS[1]}")

    def test_tsan_needs_the_nightly_toolchain_unless_it_is_a_dry_run(self):
        self.stub("cargo", "python3")
        result = self.verify("--with-tsan")
        self.assertEqual(result.returncode, 0, result.stderr)
        # The toolchain is asked for before the first command, not at the step.
        self.assertEqual(self.calls()[0], "cargo +nightly --version")
        self.assertEqual(self.calls()[-1], TSAN)
        result = self.verify("--with-tsan", fail="cargo +nightly --version", code=1)
        self.assertEqual(result.returncode, 1)
        self.assertIn("nightly", result.stderr)
        self.assertEqual(self.calls(), ["cargo +nightly --version"])
        self.assertEqual(self.commands(result), [])
        result = self.verify("--with-tsan", "--dry-run", fail="cargo +nightly --version", code=1)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue(self.commands(result)[-1].endswith(TSAN))
        self.assertEqual(self.calls(), [])

    def test_a_missing_godot_stops_the_run_before_the_first_command(self):
        self.stub("cargo", "python3")
        for flag in ("--with-godot", "--with-api"):
            with self.subTest(flag=flag):
                result = self.verify(flag, godot="not-on-PATH")
                self.assertEqual(result.returncode, 1)
                self.assertIn("Godot", result.stderr)
                self.assertEqual(self.commands(result), [])
                self.assertEqual(self.calls(), [])

    def test_an_unknown_argument_is_refused(self):
        result = self.verify("--no-such-flag")
        self.assertEqual(result.returncode, 2)
        self.assertEqual(result.stderr.strip(), "unknown arg: --no-such-flag")


class Workflow(unittest.TestCase):
    def test_the_verify_job_runs_the_python_tests_after_its_cargo_commands(self):
        runs = [line.removeprefix("run: ") for line in workflow_job("verify")
                if line.removeprefix("run: ").startswith(("cargo ", "python3 "))]
        self.assertEqual(runs, workflow_cargo_commands() + [PYTHON_TESTS])

    def test_the_godot_smoke_job_compares_the_api_as_a_gate(self):
        # The pinned reference, fetched as cpp-baseline/README.md says; the
        # dumps of the build with the two script classes, which the reference
        # lists; the comparison with the flag that fails on a difference.
        smoke = "\n".join(workflow_job("godot-smoke"))
        for command in documented_reference():
            self.assertIn(command, smoke)
        for command in ("cargo build --locked -p voxel-gdext --features script-callbacks",
                        "--script api_dump.gd", "--script class_dump.gd",
                        f"{COMPARE} --fail-on-differ"):
            self.assertIn(command, smoke)


if __name__ == "__main__":
    unittest.main()
