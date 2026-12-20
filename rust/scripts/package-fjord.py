#!/usr/bin/env python3
"""Build a playable Linux demo and verify the actual ZIP in fresh Godot processes."""
import argparse
import hashlib
import importlib.util
import os
from pathlib import Path
import platform
import shutil
import subprocess
import tempfile
import zipfile

from coast_process import extract


ROOT = Path(__file__).resolve().parents[1]
DEMO = ROOT / "demo"
LIBRARY = "libvoxel_gdext.so"


def limit_output_file():
    """Cause buffered writes beyond 512 bytes to fail only in this test child."""
    import resource
    import signal
    signal.signal(signal.SIGXFSZ, signal.SIG_IGN)
    resource.setrlimit(resource.RLIMIT_FSIZE, (512, 512))


def verify(archive, jolt=False):
    with tempfile.TemporaryDirectory(prefix="fjord-check-") as directory:
        path = Path(directory)
        with zipfile.ZipFile(archive) as package:
            extract(package, path)
        # Exercise first boot without any editor-generated files.
        probes = [
            (["--", "--verify-write"], "VERIFY PASS"),
            (["--", "--verify-read"], "VERIFY PASS"),
            (["--script", "res://tools/controls.gd"], "PASS close checkpoint"),
            (["--script", "res://tools/destructible_check.gd"], "DESTRUCTIBLE PASS"),
            (["--script", "res://tools/fracture_check.gd"], "FRACTURE PASS"),
            (["--script", "res://tools/debris_check.gd"], "DEBRIS PASS"),
            (["--script", "res://tools/impact_check.gd"], "IMPACT PASS"),
            (["--script", "res://tools/damage_check.gd"], "DAMAGE PASS"),
            (["--script", "res://tools/workers_check.gd"], "WORKERS PASS"),
            (["--script", "res://tools/load_check.gd"], "LOAD PASS"),
            (["--script", "res://tools/compute_check.gd"], "COMPUTE_CHECK "),
            (["--script", "res://tools/import_check.gd", "--",
              str(ROOT / "voxel-gdext/tests/fixtures/panel.glb")], "IMPORT PASS"),
            (["--fixed-fps", "60", "--script", "res://fortress/check.gd"], "CITADEL PASS"),
            (["--script", "res://tools/checkpoint_check.gd"], "CHECKPOINT PASS"),
            (["--script", "res://tools/checkpoint_check.gd", "--", "--short-write"], "CHECKPOINT PASS"),
            (["--script", "res://tools/coverage_check.gd"], "COVERAGE PASS"),
            (["--script", "res://tools/district_check.gd", "--", "--write"], "DISTRICT WRITE PASS"),
            (["--script", "res://tools/district_check.gd", "--", "--read"], "DISTRICT READ PASS"),
        ]
        if jolt:
            movie = ["--resolution", "1280x720", "--fixed-fps", "60",
                     "--script", "res://tools/rockfall.gd"]
            probes.append((movie, "ROCKFALL PASS"))
            probes.append(([*movie, "--", "--cascade"], "ROCKFALL PASS"))
        for args, marker in probes:
            result = subprocess.run(
                ["bash", "start.sh", "--headless", *args],
                cwd=path / "Rivenfjord", env={**os.environ, "XDG_DATA_HOME": str(path / "saves")},
                preexec_fn=limit_output_file if "--short-write" in args else None,
                stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=60, check=False,
            )
            print(result.stdout.strip())
            if (result.returncode or marker not in result.stdout or
                    any(error in result.stdout for error in ("ERROR:", "panicked at", "leaked at exit", "FAIL "))):
                raise SystemExit(f"Godot verification failed in {args}")
            if jolt and marker == "COVERAGE PASS" and "JoltPhysicsDirectSpaceState3D" not in result.stdout:
                raise SystemExit("Packaged demo did not start Jolt Physics")


def jolt_settings(settings: bytes) -> bytes:
    """Keep the demo's collision settings and change only the backend."""
    section = b"[physics]"
    if settings.count(section) != 1 or b"3d/physics_engine=" in settings:
        raise SystemExit("Update the Jolt package override for the new physics settings")
    return settings.replace(section, section + b'\n3d/physics_engine="Jolt Physics"', 1)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--jolt", action="store_true", help="Select Jolt in a separate demo archive")
    args = parser.parse_args()
    if platform.system() != "Linux":
        raise SystemExit("This launcher targets a Linux host.")
    spec = importlib.util.spec_from_file_location("desktop", ROOT / "scripts/package-desktop.py")
    desktop = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(desktop)
    subprocess.run(["cargo", "build", "--release", "--locked", "-p", "voxel-gdext"], cwd=ROOT, check=True)
    lib = ROOT / os.environ.get("CARGO_TARGET_DIR", "target") / "release" / LIBRARY
    (DEMO / "bin").mkdir(exist_ok=True)
    # Replace atomically so an already-running editor can keep its own mapping.
    with tempfile.NamedTemporaryFile(dir=DEMO / "bin", delete=False) as out:
        with lib.open("rb") as source:
            shutil.copyfileobj(source, out)
    Path(out.name).chmod(0o755)
    Path(out.name).replace(DEMO / "bin" / LIBRARY)
    target = ROOT / "target/packages"
    target.mkdir(parents=True, exist_ok=True)
    suffix = "-jolt" if args.jolt else ""
    name = f"Rivenfjord-linux-{platform.machine()}{suffix}.zip"
    with tempfile.TemporaryDirectory(dir=target) as directory:
        archive = Path(directory) / name
        with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED) as package:
            for file in sorted(DEMO.rglob("*")):
                rel = file.relative_to(DEMO)
                if (not file.is_file() or rel.parts[0] in {".godot", "bin"} or
                        (rel != Path("i18n/OFL.txt") and file.suffix not in {
                            ".ttf", ".gd", ".godot", ".tscn", ".gdextension", ".gdshader", ".md", ".sh"})):
                    continue
                target_file = "Rivenfjord/" + rel.as_posix()
                if args.jolt and rel == Path("project.godot"):
                    package.writestr(target_file, jolt_settings(file.read_bytes()))
                else:
                    package.write(file, target_file)
            package.write(ROOT / "scripts/capture-rockfall.gd", "Rivenfjord/tools/rockfall.gd")
            package.write(lib, "Rivenfjord/bin/" + LIBRARY)
            package.write(ROOT.parent / "LICENSE.md", "Rivenfjord/LICENSE.md")
            package.write(ROOT.parent / "CREDITS.md", "Rivenfjord/CREDITS.md")
            package.writestr("Rivenfjord/THIRD_PARTY.txt", desktop.dependency_notices([]))
        verify(archive, args.jolt)
        sha = hashlib.sha256(archive.read_bytes()).hexdigest()
        archive.replace(target / name)
        (target / (name + ".sha256")).write_text(f"{sha}  {name}\n")
        print(target / name, sha)


if __name__ == "__main__":
    main()
