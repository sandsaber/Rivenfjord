"""Export an isolated live client using the demo's Android build tooling."""
import argparse
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
import tempfile
from types import SimpleNamespace
import zipfile

SCRIPTS = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(SCRIPTS))
bench = runpy.run_path(str(SCRIPTS/"benchmark-android.py"))
ROOT = bench["ROOT"]
PACKAGE = "org.rivenfjord.castle.live82"


CITY_MODES = ("periodic", "disabled", "adaptive", "cached")
CITY_PACKAGE = "org.rivenfjord.castle.study112"


def city_shader(demo, effects=None):
    from compute_lab import compile_shader
    if effects=="on":
        compile_shader(demo, "debris.comp", "debris_gpu.gd", "BYTECODE", "-O0",
                       defines=("RIVEN_ENERGY", "RIVEN_GROUPS"))
    compile_shader(demo, "direct_faces.comp", "surface_lab.gd", "SURFACE_CODE", "-O0")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("visual", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--godot", default=os.environ.get("GODOT", "godot"))
    parser.add_argument("--auto-cut", action="store_true")
    parser.add_argument("--frame-probe", choices=["before", "after", "scan"])
    parser.add_argument("--edit", action="store_true")
    water = parser.add_mutually_exclusive_group()
    water.add_argument("--flood", action="store_true")
    water.add_argument("--breaches", action="store_true")
    water.add_argument("--drift", action="store_true")
    parser.add_argument("--profile",choices=["auto","low","medium","high"],default="auto")
    parser.add_argument("--reference-district",action="store_true",help="Use the original low harbour detail and shadow settings")
    parser.add_argument("--reference-room",action="store_true",help="Keep drawing the exterior for the low-profile control")
    parser.add_argument("--town",choices=["bare","full","auto","impact","chain","district","wake","repeat","rooms"])
    parser.add_argument("--city-mode", choices=CITY_MODES)
    parser.add_argument("--city-effects", choices=("on","off"))
    parser.add_argument("--trio", action="store_true")
    parser.add_argument("--peer", choices=["A16","S26"],default="A16")
    parser.add_argument("--record", action="store_true")
    args = parser.parse_args()
    if args.city_effects and args.city_mode!="cached":
        parser.error("--city-effects requires --city-mode cached")
    if args.output.exists():
        parser.error("Choose a new APK path")
    package = "org.rivenfjord.castle.flood10" if args.flood or args.breaches else PACKAGE
    if args.town:
        args.drift = True
    if args.drift:
        package = "org.rivenfjord.castle.drift102"
    if args.city_mode:
        if args.town != "rooms" or not args.auto_cut:
            parser.error("--city-mode needs --town rooms --auto-cut")
        package = CITY_PACKAGE
    setup = SimpleNamespace(
        demo=ROOT/"demo", package=package, template=None, godot=args.godot,
        library=ROOT/"target/aarch64-linux-android/release/libvoxel_gdext.so",
        keystore=Path(os.environ.get("RV_ANDROID_KEYSTORE", Path.home()/".android/debug.keystore")),
        keystore_alias=os.environ.get("RV_ANDROID_KEYSTORE_ALIAS", "androiddebugkey"),
        password=os.environ.get("RV_ANDROID_KEYSTORE_PASSWORD", "android"))
    with tempfile.TemporaryDirectory() as work:
        folder = Path(work)
        demo, _ = bench["materialize"](setup, folder)
        shutil.copyfile(args.visual, demo/"restart.visual.json")
        project = demo/"project.godot"
        config = project.read_text().replace("res://world.tscn", "res://tools/castle_client.tscn")
        config = config.replace('stretch/mode="canvas_items"', 'stretch/mode="viewport"')
        config = config.replace("viewport_width=1920", "viewport_width=1280")
        config = config.replace("viewport_height=1080", "viewport_height=720")
        project.write_text(config)
        preset = demo/"export_presets.cfg"
        config = bench["setting"](preset.read_text(), "permissions/internet", "true")
        config = bench["setting"](config, "package/name", "Rivenfjord Live")
        config = bench["setting"](config, "include_filter", "i18n/OFL.txt,restart.visual.json", "preset.0")
        preset.write_text(config)
        subprocess.run([args.godot, "--headless", "--path", demo, "--import"], check=True)
        extra = ["--peer="+args.peer]
        if args.city_mode:
            city_shader(demo,args.city_effects)
            if args.city_effects:
                extra.append("--city-effects="+args.city_effects)
            extra.append("--city-mode="+args.city_mode)
        if args.town:
            extra.append("--town="+args.town)
        if args.reference_district:
            extra.append("--reference-district")
        if args.reference_room:
            extra.append("--reference-room")
        if args.profile != "auto":
            extra.append("--profile="+args.profile)
        if args.drift:
            extra.append("--drift")
            if args.trio:
                extra.append("--trio")
            if not args.record:
                extra.append("--frame-probe=drift")
        if args.frame_probe:
            extra.append("--frame-probe="+args.frame_probe)
        if args.breaches:
            extra.append("--breaches")
        if args.flood:
            extra.append("--flood")
        if args.edit:
            extra.append("--edit")
        if args.auto_cut:
            extra.append("--auto-cut")
        if args.record:
            extra.append("--film-port=42824" if args.peer == "S26" else "--film-port=42822")
        bench["export"](setup, demo, folder/"export.log", extra)
        with zipfile.ZipFile(folder/"rivenfjord.apk") as apk:
            if apk.read("assets/restart.visual.json") != args.visual.read_bytes():
                raise RuntimeError("District changed during export")
        shutil.copyfile(folder/"rivenfjord.apk", args.output)
        print("Exported", package, args.output)


if __name__ == "__main__":
    main()
