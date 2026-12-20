#!/usr/bin/env python3
"""Build a native Godot add-on and verify the archive in an empty project."""

import argparse
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import tempfile
import zipfile

from coast_process import extract


ROOT = Path(__file__).resolve().parents[1]
SMOKE = ROOT / "voxel-gdext/smoke_test"
DEMO = ROOT / "demo"


def dependency_notices(features):
    """Include license notices from the exact normal dependencies Cargo resolved."""
    host = next(line.split()[1] for line in subprocess.check_output(
        ["rustc", "-vV"], text=True, cwd=ROOT
    ).splitlines() if line.startswith("host:"))
    cargo_flags = ["--locked"]
    tree = subprocess.check_output(
        ["cargo", "tree", *cargo_flags, "--edges", "normal", "--prefix", "none",
         "--no-dedupe", "--target", host, "-p", "voxel-gdext", *features],
        text=True, cwd=ROOT,
    )
    selected = {tuple(line.split()[:2]) for line in tree.splitlines()}
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", *cargo_flags, "--format-version", "1",
         "--filter-platform", host, *features], text=True, cwd=ROOT,
    ))
    scalar = ROOT / "voxel-core/src/generators/fast_noise2/scalar.rs"
    notices = ["FastNoise2\n" + scalar.read_text(encoding="utf-8").split("//!", 1)[0].strip()]
    for crate in metadata["packages"]:
        name, version = crate["name"], crate["version"]
        if (name, "v" + version) not in selected or name.startswith("voxel-"):
            continue
        root = Path(crate["manifest_path"]).parent
        license_field = crate.get("license") or "no license field"
        notices.append(f"{name} {version} ({license_field})\nhttps://crates.io/crates/{name}/{version}")
        if name == "fastnoise-lite":
            notices.append((root / "src/lib.rs").read_text(encoding="utf-8").split("// SOFTWARE.", 1)[0]
                           + "// SOFTWARE.")
            notices.append((root / "PATCH.md").read_text(encoding="utf-8"))
        elif name == "godot" or name.startswith("godot-"):
            notices.append("Copyright (c) godot-rust, Bromeon and contributors. MPL 2.0.")
        else:
            files = sorted(f for f in root.iterdir() if f.name.startswith(
                ("COPYRIGHT", "LICENSE", "LICENCE")) and f.is_file())
            if name == "zstd-sys":
                files.append(root / "zstd/LICENSE")
            if not files:
                raise SystemExit(f"Missing packaged license for {name} {version}")
            for file in files:
                try:
                    notices.append(file.read_text(encoding="utf-8"))
                except UnicodeDecodeError as exc:
                    raise SystemExit(f"Cannot decode license file {file} for {name} {version}") from exc
    return "\n\n".join(notices)


def verify(archive, expected_scripts):
    with tempfile.TemporaryDirectory(prefix="voxel-package-") as directory:
        project = Path(directory)
        with zipfile.ZipFile(archive) as package:
            extract(package, project)
        (project / "project.godot").write_text(
            'config_version=5\n[application]\nconfig/name="Voxel package check"\n'
            '[editor_plugins]\nenabled=PackedStringArray("res://addons/voxel_graph_editor/plugin.cfg")\n'
        )
        shutil.copy(SMOKE / "runtime_process.gd", project)
        # Test the shipped scripts with only the native add-on installed.
        (project / "tools").mkdir()
        probes = {"destructible": "DESTRUCTIBLE PASS", "fracture": "FRACTURE PASS",
                  "debris": "DEBRIS PASS", "impact": "IMPACT PASS",
                  "damage": "DAMAGE PASS", "import": "IMPORT PASS"}
        shutil.copy(DEMO / "tools/compute_probe.gd", project / "tools")
        probes["compute"] = "COMPUTE_CHECK "
        commands = []
        for name, marker in probes.items():
            script = f"tools/{name}_check.gd"
            shutil.copy(DEMO / script, project / "tools")
            args = ["--script", f"res://{script}"]
            if name == "import":
                args.extend(["--", str(ROOT / "voxel-gdext/tests/fixtures/panel.glb")])
            commands.append((args, marker))
        # No explicit GDExtension resource. The editor must discover the
        # packaged descriptor, then a separate game process must load it.
        (project / "main.tscn").write_text(
            '[gd_scene load_steps=2 format=3]\n'
            '[ext_resource type="Script" path="res://runtime_process.gd" id="1"]\n'
            '[node name="Test" type="Node3D"]\nscript = ExtResource("1")\n'
        )
        (project / "check.gd").write_text(
            'extends SceneTree\nfunc _initialize():\n'
            f'    var expected := {str(expected_scripts).lower()}\n'
            '    var valid := ClassDB.class_exists("VoxelTerrain")\n'
            '    for type in ["VoxelGeneratorScript", "VoxelStreamScript"]:\n'
            '        valid = valid and ClassDB.class_exists(type) == expected\n'
            '    quit(0 if valid else 1)\n'
        )
        # On Godot 4.7.2 an immediate headless exit on first discovery can
        # crash even with one empty RefCounted extension class. Allow the
        # editor to finish initialization before also checking --import.
        checks = [(["--editor", "--quit-after", "60"], "VoxelGraphEditor: plugin entered tree"),
                  (["--import"], None), (["--script", "check.gd"], None),
                  (["main.tscn"], "[runtime] DONE with 0 failure(s)")]
        def check(args, marker):
            result = subprocess.run(
                [os.getenv("GODOT", "godot"), "--headless", "--path", directory, *args],
                stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=90,
            )
            if result.returncode or any(marker in result.stdout for marker in (
                "ERROR:", "panicked at", "ObjectDB instances leaked", "[runtime] FAIL",
            )):
                raise SystemExit(f"Godot {args} exited {result.returncode}\n{result.stdout}")
            if marker:
                if marker not in result.stdout:
                    raise SystemExit(f"Missing {marker} in Godot output\n{result.stdout}")
                print(marker)

        for args, marker in checks + commands:
            check(args, marker)

        # Install the fixture only after the actual archive has passed clean
        # discovery. Neither test plugin nor the generated grid ships to games.
        shutil.copytree(ROOT / "voxel-gdext/tests/editor_bake", project / "addons/editor_bake")
        (project / "project.godot").write_text(
            'config_version=5\n[application]\nconfig/name="Voxel package check"\n'
            '[editor_plugins]\nenabled=PackedStringArray("res://addons/editor_bake/plugin.cfg")\n'
        )
        check(["--editor", "--quit-after", "170", "res://addons/editor_bake/wall.tscn"],
              "INSPECTOR BAKE PASS")
        check(["--script", "res://addons/editor_bake/reopen.gd"], "BAKED SCENE PASS")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--script-callbacks", action="store_true")
    parser.add_argument("--zstd", action="store_true")
    args = parser.parse_args()
    system = platform.system().lower()
    arch = platform.machine().lower()
    arch = {"amd64": "x86_64", "aarch64": "arm64"}.get(arch, arch)
    if system not in {"linux", "windows", "darwin"} or arch not in {"x86_64", "arm64"}:
        parser.error(f"Unsupported desktop platform {system}/{arch}")
    system = "macos" if system == "darwin" else system
    features = []
    if args.script_callbacks:
        features.append("script-callbacks")
    if args.zstd:
        features.append("zstd")
    # This build's stderr passes through to whoever runs the packager, and
    # on Linux the release link of the extension prints one line of it:
    # "__cxa_thread_atexit_impl changed binding to STB_WEAK". The line is
    # expected and benign, and no linker flag is wanted against it:
    # godot-ffi 0.5.6 defines the symbol hidden inside this library (the
    # global_asm! trampoline of register_hot_reload_workaround!), and the
    # fat LTO of the release profile merges it with the weak declaration
    # of Rust's standard library, which the linker reports. The artifact
    # keeps the symbol local and hidden (readelf -sW on it shows LOCAL
    # HIDDEN), and the trampoline forwards to glibc's function through
    # dlsym(RTLD_NEXT). A real link problem is a failing build whose log
    # has "undefined reference" or "multiple definition" errors, not this
    # one line beside a finished build. INTEGRATION.md has the paragraph.
    command = ["cargo", "build", "--locked", "--release", "-p", "voxel-gdext",
               "--message-format=json-render-diagnostics"]
    feature_flags = [arg for feature in features for arg in ("--features", feature)]
    command.extend(feature_flags)
    messages = subprocess.check_output(command, cwd=ROOT, text=True)
    artifact, = [
        Path(filename)
        for event in map(json.loads, messages.splitlines())
        if event["reason"] == "compiler-artifact" and event["target"]["name"] == "voxel_gdext"
        for filename in event["filenames"]
        if Path(filename).suffix in {".so", ".dll", ".dylib"}
    ]
    name = "-".join(["voxel", system, arch, *features]) + ".zip"
    out = ROOT / "target/packages"
    out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=out) as directory:
        archive = Path(directory) / name
        with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED) as package:
            package.write(artifact, f"addons/voxel/{artifact.name}")
            package.write(ROOT.parent / "LICENSE.md", "addons/voxel/LICENSE.md")
            package.write(ROOT.parent / "CREDITS.md", "addons/voxel/CREDITS.md")
            package.writestr("addons/voxel/THIRD_PARTY.txt", dependency_notices(feature_flags))
            for file in sorted((DEMO / "addons/rivenfjord").glob("*.gd")):
                package.write(file, file.relative_to(DEMO))
            for file in sorted((SMOKE / "addons/voxel_graph_editor").iterdir()):
                if file.suffix in {".gd", ".cfg", ".uid"}:
                    package.write(file, file.relative_to(SMOKE))
            package.writestr(
                "addons/voxel/voxel_gdext.gdextension",
                '[configuration]\nentry_symbol = "gdext_rust_init"\n'
                'compatibility_minimum = "4.7"\nreloadable = false\n\n[libraries]\n'
                f'{system}.{arch} = "res://addons/voxel/{artifact.name}"\n',
            )
        verify(archive, args.script_callbacks)
        archive.replace(out / name)
    print(out / name)


if __name__ == "__main__":
    main()
