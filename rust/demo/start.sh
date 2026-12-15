#!/usr/bin/env bash
# Launch from an extracted package or a source checkout.
set -euo pipefail
cd "$(dirname "$0")"
engine="${GODOT:-godot}"
if ! command -v "$engine" >/dev/null; then
    echo "Install Godot 4.7+ or set GODOT to the editor executable." >&2
    exit 1
fi
library=libvoxel_gdext.so
if [[ "$(uname -s)" == Darwin ]]; then
    library=libvoxel_gdext.dylib
fi
if [[ -f ../voxel-gdext/Cargo.toml ]]; then
    # Ask Cargo to check freshness. A cached library may predate a demo API.
    mkdir -p bin
    (
        cd ..
        cargo build --locked --release -p voxel-gdext
        lib="${CARGO_TARGET_DIR:-target}/release/$library"
        if ! cmp -s "$lib" "demo/bin/$library"; then
            tmp=$(mktemp demo/bin/.voxel.XXXXXX)
            trap 'rm -f "$tmp"' EXIT
            install -m 755 "$lib" "$tmp"
            mv -f "$tmp" "demo/bin/$library"
        fi
    )
elif [[ ! -s "bin/$library" ]]; then
    echo "Missing bin/$library. Use a package for this platform or a source checkout." >&2
    exit 1
fi
# GDScript resolves native class names before parsing the first scene.
mkdir -p .godot
if ! grep -Fxq 'res://voxel.gdextension' .godot/extension_list.cfg 2>/dev/null; then
    printf '%s\n' 'res://voxel.gdextension' >> .godot/extension_list.cfg
fi
exec "$engine" --path . "$@"
