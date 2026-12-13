#!/usr/bin/env bash
# Launch from an extracted package or a source checkout.
set -euo pipefail
cd "$(dirname "$0")"
engine="${GODOT:-godot}"
if ! command -v "$engine" >/dev/null; then
    echo "Install Godot 4.7+ or set GODOT to the editor executable." >&2
    exit 1
fi
if [[ ! -s bin/libvoxel_gdext.so ]]; then
    if [[ ! -f ../voxel-gdext/Cargo.toml ]]; then
        echo "Missing bin/libvoxel_gdext.so. Extract the entire Rivenfjord package." >&2
        exit 1
    fi
    mkdir -p bin
    (cd .. && cargo build --locked --release -p voxel-gdext && cp "${CARGO_TARGET_DIR:-target}/release/libvoxel_gdext.so" demo/bin/)
fi
# GDScript resolves native class names before parsing the first scene.
mkdir -p .godot
if ! grep -Fxq 'res://voxel.gdextension' .godot/extension_list.cfg 2>/dev/null; then
    printf '%s\n' 'res://voxel.gdextension' >> .godot/extension_list.cfg
fi
exec "$engine" --path . "$@"
