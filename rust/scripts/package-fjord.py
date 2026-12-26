#!/usr/bin/env python3
"""Build a playable Linux or macOS demo and verify the actual ZIP in fresh Godot processes."""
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


def host_package(system, machine):
    """Match the native library and platform selectors in demo/voxel.gdextension."""
    if system == "Darwin" and machine in ("arm64", "x86_64"):
        return f"macos-{machine}", "libvoxel_gdext.dylib"
    if system == "Linux" and machine in ("x86_64", "aarch64", "arm64"):
        return f"linux-{machine}", "libvoxel_gdext.so"
    raise SystemExit(f"Unsupported Shattered Coast host: {system}/{machine}")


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
            (["--script", "res://tools/tour_check.gd"], "TOUR PASS"),
            (["--script", "res://tools/destructible_check.gd"], "DESTRUCTIBLE PASS"),
            (["--script", "res://tools/fracture_check.gd"], "FRACTURE PASS"),
            (["--script", "res://tools/debris_check.gd"], "DEBRIS PASS"),
            (["--script", "res://tools/impact_check.gd"], "IMPACT PASS"),
            (["--script", "res://tools/damage_check.gd"], "DAMAGE PASS"),
            (["--script", "res://tools/elements_check.gd"], "ELEMENTS PASS"),
            (["--fixed-fps", "60", "--script", "res://tools/contact_graph_check.gd"], "CONTACT_GRAPH_FAILURES 0"),
            (["--fixed-fps", "60", "--script", "res://tools/assembly_check.gd"], "ASSEMBLY PASS"),
            (["--fixed-fps", "60", "--script", "res://tools/handoff_check.gd"], "HANDOFF PASS"),
            (["--fixed-fps", "60", "--script", "res://tools/ground_contact_check.gd"], "GROUND CONTACT PASS"),
            (["--script", "res://tools/workers_check.gd"], "WORKERS PASS"),
            (["--script", "res://tools/load_check.gd"], "LOAD PASS"),
            (["--script", "res://tools/loose_parts_check.gd"], "LOOSE PARTS PASS"),
            (["--script", "res://tools/balance_check.gd"], "BALANCE PASS"),
            (["--script", "res://tools/furniture_check.gd"], "FURNITURE PASS"),
            (["--fixed-fps", "60", "--script", "res://tools/stress_check.gd"], "STRESS PASS"),
            (["--script", "res://tools/feedback_check.gd"], "FEEDBACK PASS"),
            (["--script", "res://tools/compute_check.gd"], "COMPUTE_CHECK "),
            (["--script", "res://tools/import_check.gd", "--",
              str(ROOT / "voxel-gdext/tests/fixtures/panel.glb")], "IMPORT PASS"),
            (["--fixed-fps", "60", "--script", "res://fortress/check.gd"], "CITADEL PASS"),
            (["--fixed-fps", "60", "--script", "res://tools/cabin_interior_check.gd"], "CABIN INTERIOR PASS"),
            (["--fixed-fps", "60", "--script", "res://tools/tower_interior_check.gd"], "TOWER INTERIORS PASS"),
            (["--script", "res://tools/checkpoint_check.gd"], "CHECKPOINT PASS"),
            (["--script", "res://tools/checkpoint_check.gd", "--", "--short-write"], "CHECKPOINT PASS"),
            (["--script", "res://tools/world_commit_check.gd"], "WORLD COMMIT PASS"),
            (["--script", "res://tools/castle_replica_check.gd"], "REPLICA PASS"),
            (["--script", "res://tools/quality_check.gd"], "QUALITY PASS"),
            (["--max-fps", "60", "--script", "res://tools/world_interaction_check.gd", "--",
              "--profile=high"], "WORLD INTERACTION PASS"),
            (["--script", "res://tools/coverage_check.gd"], "COVERAGE PASS"),
            (["--script", "res://tools/district_check.gd", "--", "--write"], "DISTRICT WRITE PASS"),
            (["--script", "res://tools/district_check.gd", "--", "--read"], "DISTRICT READ PASS"),
        ]
        if jolt:
            movie = ["--resolution", "1280x720", "--fixed-fps", "60",
                     "--script", "res://tools/rockfall.gd"]
            probes.append((movie, "ROCKFALL PASS"))
            probes.append(([*movie, "--", "--cascade"], "ROCKFALL PASS"))
        # macOS uses ~/Library/Application Support. Both halves of a save
        # test must see the same isolated home, including on first launch.
        home = path / "home"
        home.mkdir()
        for args, marker in probes:
            result = subprocess.run(
                ["bash", "start.sh", "--headless", *args],
                cwd=path / "Rivenfjord", env={**os.environ, "HOME": str(home), "XDG_DATA_HOME": str(path / "saves")},
                preexec_fn=limit_output_file if "--short-write" in args else None,
                stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=60, check=False,
            )
            print(result.stdout.strip())
            if (result.returncode or marker not in result.stdout or
                    any(error in result.stdout for error in ("ERROR:", "panicked at", "leaked at exit", "FAIL "))):
                raise SystemExit(f"Godot verification failed in {args}")
            backend = "JoltPhysicsDirectSpaceState3D" if jolt else "GodotPhysicsDirectSpaceState3D"
            if marker == "COVERAGE PASS" and backend not in result.stdout:
                raise SystemExit(f"Packaged demo did not start {backend}")
        print(f"Verified {len(probes)} packaged checks with {backend}")


def physics_settings(settings: bytes, jolt: bool) -> bytes:
    """Preserve the authored Jolt defaults and override only a comparison build."""
    entry = b'3d/physics_engine="Jolt Physics"'
    if settings.count(b"[physics]") != 1 or settings.count(b"3d/physics_engine=") != 1 or entry not in settings:
        raise SystemExit("Expected an explicit Jolt default in the demo project")
    if jolt:
        return settings
    return settings.replace(entry, b'3d/physics_engine="GodotPhysics3D"', 1)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    backend = parser.add_mutually_exclusive_group()
    backend.add_argument("--jolt", action="store_true", help="Name the default Jolt archive with the legacy -jolt suffix")
    backend.add_argument("--godot-physics", action="store_true", help="Build a separate Godot Physics comparison archive")
    args = parser.parse_args()
    use_jolt = not args.godot_physics
    host, library = host_package(platform.system(), platform.machine())
    spec = importlib.util.spec_from_file_location("desktop", ROOT / "scripts/package-desktop.py")
    desktop = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(desktop)
    subprocess.run(["cargo", "build", "--release", "--locked", "-p", "voxel-gdext"], cwd=ROOT, check=True)
    lib = ROOT / os.environ.get("CARGO_TARGET_DIR", "target") / "release" / library
    (DEMO / "bin").mkdir(exist_ok=True)
    # Replace atomically so an already-running editor can keep its own mapping.
    with tempfile.NamedTemporaryFile(dir=DEMO / "bin", delete=False) as out:
        with lib.open("rb") as source:
            shutil.copyfileobj(source, out)
    Path(out.name).chmod(0o755)
    Path(out.name).replace(DEMO / "bin" / library)
    target = ROOT / "target/packages"
    target.mkdir(parents=True, exist_ok=True)
    suffix = "-godot-physics" if args.godot_physics else ("-jolt" if args.jolt else "")
    name = f"Rivenfjord-{host}{suffix}.zip"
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
                if rel == Path("project.godot"):
                    package.writestr(target_file, physics_settings(file.read_bytes(), use_jolt))
                else:
                    package.write(file, target_file)
            package.write(ROOT / "scripts/capture-rockfall.gd", "Rivenfjord/tools/rockfall.gd")
            package.write(lib, "Rivenfjord/bin/" + library)
            package.write(ROOT.parent / "LICENSE.md", "Rivenfjord/LICENSE.md")
            package.write(ROOT.parent / "CREDITS.md", "Rivenfjord/CREDITS.md")
            package.writestr("Rivenfjord/THIRD_PARTY.txt", desktop.dependency_notices([]))
        verify(archive, use_jolt)
        sha = hashlib.sha256(archive.read_bytes()).hexdigest()
        archive.replace(target / name)
        (target / (name + ".sha256")).write_text(f"{sha}  {name}\n")
        print(target / name, sha)


if __name__ == "__main__":
    main()
