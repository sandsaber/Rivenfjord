#!/usr/bin/env bash
# Runs the whole local verification from rust/ and stops at the first step that
# fails: the `verify` job of .github/workflows/rust.yml, its Cargo commands in
# its order, then the Python tests of scripts/tests.
#
# Unlike godot-smoke, --with-godot uses local Godot in debug and omits the
# 4.7.2 pin, release pass, Zstd with script callbacks and package-desktop.py.
# Usage:  scripts/verify.sh [--with-godot] [--with-api] [--with-tsan] [--with-audit]
#                          [--skip-build] [--dry-run]
#
# A step that needs what not every machine has waits for its flag:
#   --with-godot   the smoke driver with --script-callbacks: the library with
#                  the two script classes, and all twenty-one checks
#   --with-api     the API dumps of that build and their comparison with the
#                  pinned upstream, which fails the run where a declaration
#                  differs while compare_upstream.py takes --fail-on-differ
#   --with-tsan    the TSan tests, on nightly
#   --with-audit   cargo audit of all five lockfiles; [skip] with the reason where
#                  cargo-audit is not installed or the network is down
# A step left out prints [skip] with the reason. --skip-build leaves out the two
# `cargo build` steps. --dry-run prints the commands and runs none.
#
# The Cargo commands live here and in the workflow: change both.
# scripts/tests/test_verify.py fails where they differ.
set -euo pipefail

WITH_GODOT= WITH_API= WITH_TSAN= WITH_AUDIT= SKIP_BUILD= DRY_RUN=
while [[ $# -gt 0 ]]; do
    case "$1" in
        --with-godot)  WITH_GODOT=1; shift;;
        --with-api)    WITH_API=1; shift;;
        --with-tsan)   WITH_TSAN=1; shift;;
        --with-audit)  WITH_AUDIT=1; shift;;
        --skip-build)  SKIP_BUILD=1; shift;;
        --dry-run)     DRY_RUN=1; shift;;
        *) echo "unknown arg: $1" >&2; exit 2;;
    esac
done

cd "$(dirname "${BASH_SOURCE[0]}")/.."
GODOT="${GODOT:-godot}"
ADVISORY_DB=https://github.com/RustSec/advisory-db.git
LIB=libvoxel_gdext.so
if [[ "$(uname -s)" == Darwin ]]; then
    LIB=libvoxel_gdext.dylib
fi
ran=0
skipped=0

die() {
    echo "verify: $*" >&2
    exit 1
}

skip() {
    echo "[skip] $1: $2"
    skipped=$((skipped + 1))
}

# Prints the command, quoted so that a line of a dry run can be pasted, then
# runs it unless this is a dry run. A failing command ends the script with its
# own status.
run() {
    local arg status=0
    printf '>>'
    for arg in "$@"; do printf ' %q' "$arg"; done
    printf '\n'
    ran=$((ran + 1))
    if [[ -n "$DRY_RUN" ]]; then
        return
    fi
    "$@" || status=$?
    if (( status != 0 )); then
        echo "verify: exited $status: $*" >&2
        exit "$status"
    fi
}

build_or_skip() {
    if [[ -n "$SKIP_BUILD" ]]; then
        skip "$*" "--skip-build"
    else
        run "$@"
    fi
}

# Whether the advisory database cargo audit fetches can be reached. Bounded
# where `timeout` is: with packets dropped, a connect waits for minutes.
reachable() {
    local status=0
    if command -v timeout >/dev/null 2>&1; then
        timeout 20 git ls-remote --exit-code "$ADVISORY_DB" HEAD >/dev/null 2>&1 || status=$?
    else
        git ls-remote --exit-code "$ADVISORY_DB" HEAD >/dev/null 2>&1 || status=$?
    fi
    (( status == 0 ))
}

# What an asked-for step needs is checked before the first command runs, so
# that a missing tool costs nothing. A dry run prints on regardless.
if [[ -z "$DRY_RUN" ]]; then
    if [[ -n "$WITH_GODOT" || -n "$WITH_API" ]] && ! command -v "$GODOT" >/dev/null 2>&1; then
        die "--with-godot and --with-api need Godot 4.7+ on PATH (GODOT names another binary)"
    fi
    if [[ -n "$WITH_TSAN" ]] && ! cargo +nightly --version >/dev/null 2>&1; then
        die "--with-tsan needs the nightly toolchain:
  rustup toolchain install nightly --profile minimal --component rust-src"
    fi
fi
if [[ -n "$WITH_API" ]]; then
    API_TMP="$(mktemp -d "${TMPDIR:-/tmp}/voxel-verify-api.XXXXXX")"
    trap 'rm -rf "$API_TMP"' EXIT
fi

# The `verify` job of .github/workflows/rust.yml, in its order.
run cargo fmt -p voxel-core -p voxel-gdext -p voxel-rapier -p riven-crowd -p tsan --check
run cargo fmt --manifest-path standalone-world/Cargo.toml --check
run cargo test --locked --manifest-path standalone-world/Cargo.toml
run cargo clippy --locked --manifest-path standalone-world/Cargo.toml --all-targets -- -D warnings
run cargo fmt --manifest-path riven-host/Cargo.toml --check
run cargo test --locked --release --manifest-path riven-host/Cargo.toml
run cargo clippy --locked --release --manifest-path riven-host/Cargo.toml --all-targets -- -D warnings
run cargo fmt --manifest-path voxel-jolt/Cargo.toml --check
run cargo test --locked --release --manifest-path voxel-jolt/Cargo.toml
run cargo clippy --locked --release --manifest-path voxel-jolt/Cargo.toml --all-targets -- -D warnings
run cargo test --locked --workspace
run cargo clippy --locked --workspace --all-targets -- -D warnings
run cargo clippy --locked -p voxel-gdext --all-targets --features script-callbacks -- -D warnings
run cargo test --locked -p voxel-gdext --features script-callbacks
run cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
run cargo test --locked --workspace --all-features
build_or_skip cargo build --locked --workspace --release
run cargo test --locked -p voxel-gdext --test port_status
build_or_skip cargo build --locked --workspace
run python3 -m unittest discover -s scripts/tests

if [[ -n "$WITH_GODOT" ]]; then
    run ./voxel-gdext/smoke_test/run_smoke_test.sh --script-callbacks
else
    skip "Godot smoke driver" "--with-godot not given"
fi

if [[ -n "$WITH_API" ]]; then
    # The library with the two script classes goes next to its .gdextension
    # before Godot dumps the surface (see "Build, test, verify" in AGENTS.md).
    run cargo build --locked -p voxel-gdext --features script-callbacks
    run cp "${CARGO_TARGET_DIR:-target}/debug/$LIB" "voxel-gdext/smoke_test/$LIB"
    run "$GODOT" --headless --path voxel-gdext/smoke_test --script api_dump.gd -- "$API_TMP/api_dump.json"
    run "$GODOT" --headless --path voxel-gdext/smoke_test --script class_dump.gd -- "$API_TMP/class_dump.json"
    # The comparison ends the run where a declaration differs only where
    # compare_upstream.py takes --fail-on-differ. Without the flag its report
    # is still made, and the step says that the report did not gate.
    if [[ -n "$DRY_RUN" ]] || python3 voxel-gdext/api/compare_upstream.py --help 2>/dev/null \
            | grep -q -- --fail-on-differ; then
        run python3 voxel-gdext/api/compare_upstream.py --fail-on-differ "$API_TMP/api_dump.json"
    else
        run python3 voxel-gdext/api/compare_upstream.py "$API_TMP/api_dump.json"
        skip "API comparison as a gate" "compare_upstream.py takes no --fail-on-differ; the report above did not fail the run"
    fi
    run python3 voxel-gdext/api/render_class_reference.py --check "$API_TMP/class_dump.json"
else
    skip "API dumps and comparison" "--with-api not given"
fi

if [[ -n "$WITH_TSAN" ]]; then
    # As the TSan workflow runs it: the first race ends the run, and not with
    # incremental compilation, which -Zbuild-std mixes with another ABI.
    host="$(rustc -vV | sed -n 's/^host: //p')"
    [[ -n "$host" ]] || die "cannot determine the Rust host target"
    run env TSAN_OPTIONS="halt_on_error=1 exitcode=66" CARGO_INCREMENTAL=0 RUSTFLAGS="-Zsanitizer=thread" \
        cargo +nightly test -p tsan -Zbuild-std --target "$host" --lib --tests -- --test-threads=1
else
    skip "ThreadSanitizer tests" "--with-tsan not given"
fi

if [[ -n "$WITH_AUDIT" ]]; then
    reason=
    if [[ -z "$DRY_RUN" ]] && ! cargo audit --version >/dev/null 2>&1; then
        reason="cargo-audit is not installed (cargo install cargo-audit --locked)"
    elif [[ -z "$DRY_RUN" ]] && ! reachable; then
        reason="no network: $ADVISORY_DB cannot be reached"
    fi
    if [[ -n "$reason" ]]; then
        skip "cargo audit" "$reason"
    else
        run cargo audit --deny warnings --file Cargo.lock
        run cargo audit --deny warnings --file fuzz/Cargo.lock
        run cargo audit --deny warnings --file standalone-world/Cargo.lock
        run cargo audit --deny warnings --file riven-host/Cargo.lock
        run cargo audit --deny warnings --file voxel-jolt/Cargo.lock
    fi
else
    skip "cargo audit" "--with-audit not given"
fi

if [[ -n "$DRY_RUN" ]]; then
    echo "verify: dry run, $ran commands to run, $skipped skipped"
elif (( skipped )); then
    echo "verify: OK, $ran steps run, $skipped skipped"
else
    echo "verify: OK, $ran steps run"
fi
