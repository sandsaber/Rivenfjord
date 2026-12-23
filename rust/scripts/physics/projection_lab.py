"""Run the adaptive edit sequence against an explicit native library."""
import argparse
import hashlib
import os
from pathlib import Path
import shutil

import adaptive_lab
import gallery
import rockfall
from rockfall_report import require

BUILDS = ("before", "after")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("build", choices=BUILDS)
    parser.add_argument("--godot", default=os.environ.get("GODOT", "godot"))
    parser.add_argument("--library", type=Path)
    parser.add_argument("--listen-port", type=int, default=42910)
    parser.add_argument("--film", action="store_true")
    parser.add_argument("--blocks", action="store_true", help="Compare adaptive support with shared collision blocks")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--export", action="store_true")
    mode.add_argument("--device")
    args = parser.parse_args()
    package = "org.rivenfjord.projection" + args.build
    options = []
    if not args.device:
        if not args.library or not args.library.is_file():
            parser.error("Pass the release library for the selected build")
        digest = hashlib.sha256(args.library.read_bytes()).hexdigest()
        options = [f"--projection={args.build}-{digest}"]
        if args.blocks:
            options.append("--blocks")

    def install(demo):
        adaptive_lab.install(demo)
        target = demo/"bin"
        path = target/"android/arm64-v8a/libvoxel_gdext.so" if args.export else target/"libvoxel_gdext.dylib"
        shutil.copyfile(args.library, path)

    def verify(data):
        require(data.get("projection", "").startswith(args.build + "-"), "wrong projection build")
        require(data.get("blocks", False) == args.blocks, "wrong experiment")
        return adaptive_lab.validate(data)

    if args.export:
        if args.output.exists():
            parser.error("Choose a fresh APK path")
        rockfall.export(args.godot, args.output, install, package, "Projection Lab", options)
    else:
        gallery.run(args, "adaptive", adaptive_lab.TRIALS, 600, install, package, options, verify, timeout=300)


if __name__ == "__main__":
    main()
