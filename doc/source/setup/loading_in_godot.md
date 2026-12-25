# Loading the extension in Godot

Start with a Godot 4.7+ project and close its editor before installing or
replacing native libraries. Choose one installation method.

For a first look at the engine, the [demo launcher](../demos/index.md#run-from-source)
already supplies its own descriptor. Use the instructions below for a
separate project. Keep the sample project and the add-on in different
directories so Godot loads only one copy of each native class.

## Install the desktop ZIP

Extract the [desktop add-on ZIP](building.md#desktop-builds) beside
`project.godot`. Keep the archive's directory structure. For example, on
Linux the project should contain these files.

```text
project.godot
addons/
  rivenfjord/
    fracture.gd
    fracture_compute.gd
    fracture_effects.gd
    fracture_template.gd
    fracture_tiles.gd
    debris.gd
    debris_assembly.gd
    debris_body.gd
    debris_state.gd
    destructible.gd
    mesh_stamp.gd
  voxel/
    voxel_gdext.gdextension
    libvoxel_gdext.so
    CREDITS.md
    LICENSE.md
    THIRD_PARTY.txt
  voxel_graph_editor/
    plugin.cfg
    …
```

The packaged descriptor already selects the matching library. Continue
with [Open the project](#open-the-project). The default and optional
builds share the same paths. Install only one variant at a time.

## Manual installation

Use this route if you built the [library only](building.md#library-only).
Copy the library into your Godot project. For a Linux release build, run
these commands from `Rivenfjord/rust/`, replacing the project path first.

```sh
project="/path/to/your/project"
mkdir -p "$project/addons/voxel"
cp target/release/libvoxel_gdext.so "$project/addons/voxel/"
```

Create `addons/voxel/voxel_gdext.gdextension` in the project. Keep the
`[libraries]` lines for the binaries you copied and adjust the CPU tags
to match. Every `res://` path starts beside `project.godot`.

```ini
[configuration]
entry_symbol = "gdext_rust_init"
compatibility_minimum = "4.7"
reloadable = false

[libraries]
linux.x86_64 = "res://addons/voxel/libvoxel_gdext.so"
windows.x86_64 = "res://addons/voxel/voxel_gdext.dll"
macos.arm64 = "res://addons/voxel/libvoxel_gdext.dylib"
```

If you start from `voxel-gdext/voxel_gdext.gdextension.in`, remove the
`.in` suffix and replace its example paths. Its `res://rust/target/…`
entries assume the build directory is inside the Godot project.

## Open the project

Open the project in the Godot editor and wait for the filesystem scan.
In **Add Child Node**, search for `VoxelTerrain`. Its presence confirms
that Godot registered the native terrain class. Check the **Output** panel
for loading errors.

The ZIP also includes **VoxelGraphEditor**. Enable it under **Project →
Project Settings → Plugins** to edit graph resources visually. The terrain
classes work with the plugin disabled.

For first discovery in a headless environment, let the editor initialize
before the import pass. This avoids an early exit crash observed on Linux
with Godot 4.7.2. Run these commands from the Godot project directory.

```sh
godot --headless --editor --quit-after 60
godot --headless --import
```

## Quick sanity check

Attach this script to a `Node` in a new scene and run it with **F6**.

```gdscript
extends Node

func _ready() -> void:
    for type_name in ["VoxelTerrain", "VoxelViewer", "VoxelGeneratorWaves"]:
        print(type_name, " registered = ", ClassDB.class_exists(type_name))
```

All three lines should end in `true`. Next, create a
[terrain with a camera and light](../terrain_setup.md#minimal-setup-in-gdscript).

## Troubleshooting

| Symptom | What to check |
|---|---|
| `Could not load GDExtension library` | Match the library path and filename, OS and CPU to the running editor. Check the first loader error for missing system libraries. |
| No terrain classes | Check the descriptor extension, `gdext_rust_init`, the Godot version and the initial editor scan. Look for an extra directory above `addons/`. |
| Duplicate class registration | Keep a single descriptor. Use a standard Godot build without another module registering the same voxel classes. |
| Only `VoxelGeneratorScript` and `VoxelStreamScript` are missing | [Build with script callbacks](building.md#optional-features) if your project implements those callbacks. |
| Classes load, but the game window is blank | Verify the camera, light and direct `VoxelViewer` child in the [terrain quickstart](../terrain_setup.md). |
