#!/usr/bin/env bash
# Cross-build the Rust voxel workspace for Android, working around the
# rustc↔NDK LLVM skew.
#
# Context (Phase 0 finding, see REPORT.md): rustc 1.96.1 ships LLVM 22; NDK r29
# and r30 ship LLVM 21. The NDK's bundled lld cannot read objects emitted by the newer
# rustc ("Unknown attribute kind (103)"), so linking a final .so fails. The .a
# (static archive) is unaffected because archiving doesn't parse object attrs.
#
# Fix: keep the NDK clang as the linker DRIVER (it provides the Android sysroot
# and libc), but force it to link with rust's bundled lld (LLVM 22) via
# `-fuse-ld=lld` plus a search-path symlink named `ld.lld` → rust-lld.
#
# The same clang is also exported as CC/CXX, so that any C a dependency
# builds, and the link step, use the NDK for the Android target.
#
# Usage:
#   ./android-build.sh                      # voxel-gdext release .so, aarch64 (device)
#   ./android-build.sh --target x86_64-linux-android   # .so for emulator
#   ./android-build.sh --server           # standalone Rapier replay executable
#   ./android-build.sh --server-serial      # Rapier without the Rayon backend
#   ./android-build.sh --jolt-server        # standalone Jolt replay executable
#   ./android-build.sh --core               # voxel-core staticlib (.a) only
#   ./android-build.sh --core --so          # voxel-core cdylib (.so)
#   ./android-build.sh --debug
#   ./android-build.sh --strip              # drop the symbol table of the .so
#                                           # (14.0 MB to 11.4 MB on arm64)
#   ANDROID_API=24 ./android-build.sh
#   ./android-build.sh --test noise_lanes_parity     # a test of voxel-core as a
#   ./android-build.sh --bench noise_lanes_bench     # binary for a device

set -euo pipefail

TARGET=aarch64-linux-android
ANDROID_API="${ANDROID_API:-21}"
PROFILE=release
CRATE=gdext          # gdext (voxel-gdext .so) | core (voxel-core .a or .so)
# Default per-crate output: gdext is always cdylib; core defaults to staticlib
# (matching the original Phase 0 behaviour), unless --so flips it to cdylib.
OUT_TYPE=staticlib   # staticlib (.a) | cdylib (.so); overridden for gdext below
STRIP=0
BINARY=              # test | bench: an integration test or a benchmark of voxel-core, as a binary
NAME=

while [[ $# -gt 0 ]]; do
    case "$1" in
        --test|--bench|--target)
            if [[ $# -lt 2 || -z "$2" || "$2" == --* ]]; then
                echo "$1 requires a value" >&2
                exit 2
            fi;;
    esac
    case "$1" in
        --so)        OUT_TYPE=cdylib; shift;;
        --a)         OUT_TYPE=staticlib; CRATE=core; shift;;
        --core)      CRATE=core; shift;;
        --gdext)     CRATE=gdext; shift;;
        --server)    BINARY=server; shift;;
        --server-serial) BINARY=serial; shift;;
        --jolt-server) BINARY=jolt; shift;;
        --test)      BINARY=test; NAME="$2"; shift 2;;
        --bench)     BINARY=bench; NAME="$2"; shift 2;;
        --target)    TARGET="$2"; shift 2;;
        --debug)     PROFILE=debug; shift;;
        --release)   PROFILE=release; shift;;
        --strip)     STRIP=1; shift;;
        --)          shift; break;;
        *) echo "unknown arg: $1" >&2; exit 2;;
    esac
done

# `--so` on its own implies gdext (a .so is the GDExtension artifact). `--core`
# keeps whatever OUT_TYPE was set (default staticlib, or cdylib via `--core --so`).
if [[ "$CRATE" == "gdext" && "$OUT_TYPE" == "staticlib" ]]; then
    OUT_TYPE=cdylib   # gdext has no staticlib form; it's a cdylib by definition
fi

# --- locate the NDK ----------------------------------------------------------
NDK_ROOT="${ANDROID_NDK_HOME:-${ANDROID_NDK:-}}"
if [[ -z "$NDK_ROOT" ]]; then
    NDK_CANDIDATES=(/opt/android-ndk)
    [[ -n "${ANDROID_HOME:-}" ]] && NDK_CANDIDATES+=("$ANDROID_HOME/ndk"/*)
    [[ -n "${ANDROID_SDK_ROOT:-}" ]] && NDK_CANDIDATES+=("$ANDROID_SDK_ROOT/ndk"/*)
    NDK_CANDIDATES+=("$HOME/Library/Android/sdk/ndk"/* "$HOME/Android/Sdk/ndk"/*)
    # Compare numeric revisions, including on macOS where sort -V is optional.
    NDK_ROOT="$(python3 - "${NDK_CANDIDATES[@]}" <<'PYTHON'
import re, sys
from pathlib import Path
def revision(path):
    props = path / "source.properties"
    match = re.search(r"Pkg.Revision\s*=\s*([0-9.]+)", props.read_text()) if props.is_file() else None
    return tuple(map(int, match[1].split("."))) if match else ()
print(max((p for p in map(Path, sys.argv[1:]) if (p / "toolchains/llvm").is_dir()),
          key=revision, default=""))
PYTHON
)"
fi
if [[ -z "$NDK_ROOT" || ! -d "$NDK_ROOT/toolchains/llvm" ]]; then
    echo "Android NDK not found. Set ANDROID_NDK_HOME or install an Android SDK NDK." >&2
    exit 1
fi
case "$(uname -s)" in
    Darwin) HOST_OS=darwin;;
    Linux)  HOST_OS=linux;;
    *) echo "unsupported host OS for Android NDK: $(uname -s)" >&2; exit 1;;
esac
case "$(uname -m)" in
    arm64|aarch64) HOST_ARCH=aarch64;;
    x86_64|amd64)  HOST_ARCH=x86_64;;
    *) echo "unsupported host arch for Android NDK: $(uname -m)" >&2; exit 1;;
esac
NDK_BIN="$NDK_ROOT/toolchains/llvm/prebuilt/${HOST_OS}-${HOST_ARCH}/bin"
if [[ ! -d "$NDK_BIN" && "$HOST_OS" == "darwin" && "$HOST_ARCH" == "aarch64" ]]; then
    # NDK packages commonly ship only darwin-x86_64 host tools; they run on
    # Apple Silicon via Rosetta. Prefer native darwin-aarch64 when present.
    NDK_BIN="$NDK_ROOT/toolchains/llvm/prebuilt/darwin-x86_64/bin"
fi
if [[ ! -d "$NDK_BIN" ]]; then
    echo "Android NDK host tools not found for ${HOST_OS}-${HOST_ARCH} under $NDK_ROOT/toolchains/llvm/prebuilt." >&2
    exit 1
fi
ARCH="${TARGET%%-*}"   # aarch64 | x86_64
CLANG="$NDK_BIN/$ARCH-linux-android${ANDROID_API}-clang"
CLANGXX="$NDK_BIN/$ARCH-linux-android${ANDROID_API}-clang++"
echo "NDK:        $NDK_ROOT"
echo "NDK host:   ${NDK_BIN%/bin}"
echo "clang:      $CLANG"

# --- locate rust's lld (same LLVM as rustc) ---------------------------------
RUST_LLD="$(rustc --print sysroot)/lib/rustlib/$(rustc -vV | sed -n 's/^host: //p')/bin/rust-lld"
if [[ ! -x "$RUST_LLD" ]]; then
    echo "rust-lld not found at $RUST_LLD" >&2
    exit 1
fi
LLD_DIR="$(mktemp -d)"
trap 'rm -rf "$LLD_DIR"' EXIT
# clang -fuse-ld=lld looks up an executable named `ld.lld`; rust-lld dispatches
# on argv[0], so a symlink named ld.lld makes it behave as the GNU ELF linker.
ln -sf "$RUST_LLD" "$LLD_DIR/ld.lld"
echo "rust-lld:   $RUST_LLD"

# --- drive cargo ------------------------------------------------------------
cd "$(dirname "$0")/.."   # rust/ workspace root
TARGET_ENV="$(echo "$TARGET" | tr 'a-z-' 'A-Z_')"
export CARGO_TARGET_${TARGET_ENV}_LINKER="$CLANG"
export CARGO_TARGET_${TARGET_ENV}_AR="$NDK_BIN/llvm-ar"
# Force the NDK clang to link with rust's lld instead of its own (older) lld.
export RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }-C link-arg=-fuse-ld=lld -C link-arg=-B$LLD_DIR"
# Point any `cc`/`cxx` crate build at the NDK clang, so the binding links for
# the same Android target.
export CC_$TARGET_ENV="$CLANG"
export CXX_$TARGET_ENV="$CLANGXX"

case "$PROFILE" in
    release) CARGO_PROFILE_FLAG=--release;;
    debug)   CARGO_PROFILE_FLAG=;;
esac

OUTPUT_DIR="${CARGO_TARGET_DIR:-target}/$TARGET/$PROFILE"

if [[ "$BINARY" == "server" || "$BINARY" == "serial" || "$BINARY" == "jolt" ]]; then
    if [[ "$BINARY" == "jolt" ]]; then
        export ANDROID_NDK_HOME="$NDK_ROOT"
        export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-target}"
        export RUSTFLAGS="$RUSTFLAGS -C link-arg=-lc++_static -C link-arg=-lc++abi -C link-arg=-llog"
        cargo build --locked $CARGO_PROFILE_FLAG --target "$TARGET" --manifest-path voxel-jolt/Cargo.toml --bin jolt_server
        OUT="$OUTPUT_DIR/jolt_server"
    else
        features=(--no-default-features)
        if [[ "$BINARY" == "server" ]]; then features=(--features parallel); fi
        cargo build --locked $CARGO_PROFILE_FLAG --target "$TARGET" -p voxel-rapier "${features[@]}" --example rigid_server
        OUT="$OUTPUT_DIR/examples/rigid_server"
    fi
    if [[ "$STRIP" == "1" ]]; then
        "$NDK_BIN/llvm-strip" "$OUT"
    fi
    echo "produced: $OUT"
    exit 0
fi

# --- a test or a benchmark of voxel-core, as a binary for a device ---------------
# Built and not run: a device has no Cargo. The golden data of a test is not on a
# device either; `noise_lanes_parity` takes it from RV_GOLDEN_FILE there.
if [[ -n "$BINARY" ]]; then
    echo "→ $TARGET $PROFILE voxel-core $BINARY $NAME (a binary for a device)"
    PROFILE_FLAG=()
    if [[ "$BINARY" == "test" && "$PROFILE" == release ]]; then
        PROFILE_FLAG=(--release)
    elif [[ "$BINARY" == bench && "$PROFILE" == debug ]]; then
        PROFILE_FLAG=(--profile dev)
    fi
    BUILD_LOG="$(mktemp)"
    if ! cargo "$BINARY" "${PROFILE_FLAG[@]}" --target "$TARGET" -p voxel-core "--$BINARY" "$NAME" --no-run 2>&1 | tee "$BUILD_LOG"; then
        rm -f "$BUILD_LOG"
        exit 1
    fi
    # Cargo ends with a line per executable: its source, and the binary in brackets.
    BIN="$(sed -n "s|^ *Executable .*[(]\(.*/deps/${NAME}-[^()/]*\))[)]*\$|\1|p" "$BUILD_LOG" | head -1)"
    rm -f "$BUILD_LOG"
    if [[ -z "$BIN" || ! -x "$BIN" ]]; then
        echo "no executable of $BINARY $NAME among the ones Cargo built" >&2
        exit 1
    fi
    OUT="$OUTPUT_DIR/$NAME-$ARCH"
    cp "$BIN" "$OUT"
    if [[ "$STRIP" == "1" ]]; then
        "$NDK_BIN/llvm-strip" "$OUT"
        echo "stripped:   $OUT"
    fi
    echo "produced:   $OUT"
    ls -la "$OUT"
    file "$OUT"
    RUN="/data/local/tmp/$NAME-$ARCH"
    if [[ "$BINARY" == "bench" ]]; then
        RUN="$RUN --bench"   # a criterion binary measures only under --bench
    fi
    echo "on the device: adb push '$OUT' /data/local/tmp/ && adb shell '$RUN'"
    exit 0
fi

if [[ "$CRATE" == "core" ]]; then
    # Let Cargo plan the library format so it builds all target rlibs.
    echo "→ $TARGET $PROFILE voxel-core $OUT_TYPE"
    cargo rustc --locked $CARGO_PROFILE_FLAG --target "$TARGET" -p voxel-core --lib --crate-type "$OUT_TYPE"
    if [[ "$OUT_TYPE" == staticlib ]]; then
        ls -l "$OUTPUT_DIR/libvoxel_core.a"
    fi
else   # gdext (always cdylib)
    echo "→ $TARGET $PROFILE voxel-gdext shared library (.so; uses NDK sysroot + rust-lld)"
    cargo build $CARGO_PROFILE_FLAG --target "$TARGET" -p voxel-gdext
fi

# --- locate + report the produced .so --------------------------------------
if [[ "$OUT_TYPE" == "cdylib" ]]; then
    if [[ "$CRATE" == "gdext" ]]; then
        SO="$OUTPUT_DIR/libvoxel_gdext.so"
    else
        SO="$OUTPUT_DIR/libvoxel_core.so"
    fi
    if [[ -z "$SO" || ! -f "$SO" ]]; then
        echo "produced .so not found" >&2
        exit 1
    fi
    if [[ "$STRIP" == "1" ]]; then
        # The whole symbol table, not only debug sections: a release build has
        # no debug info to speak of, and almost all the bulk is the symbols.
        # The dynamic symbols stay, `gdext_rust_init` among them.
        "$NDK_BIN/llvm-strip" "$SO"
        echo "stripped:   $SO"
    fi
    echo "produced:   $SO"
    ls -la "$SO"
    file "$SO"
    if "$NDK_BIN/llvm-nm" -D "$SO" 2>/dev/null | grep -q 'T gdext_rust_init'; then
        echo "symbol:     gdext_rust_init ✓"
    fi
fi
