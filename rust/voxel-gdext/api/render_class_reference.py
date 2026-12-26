#!/usr/bin/env python3
"""Renders the class reference of the documentation from what the extension
really registers: ``doc/source/api/class_reference.md``.

The member lists come from Godot itself, so they cannot drift from the code
as a hand-written page did. Each class also tells how it stands against the
pinned upstream: which members upstream gives it that this port lacks, and
which members are this port's own.

To regenerate, build the library with the two script classes
(``run_smoke_test.sh --script-callbacks`` does, and lists the whole surface),
then:

    cd rust/voxel-gdext/smoke_test
    godot --headless --path . --script class_dump.gd -- /tmp/class_dump.json
    python3 ../api/render_class_reference.py /tmp/class_dump.json \
        > ../../../doc/source/api/class_reference.md

``--check`` before the dump writes nothing: it fails where the committed page
is not what the dump renders to, and prints the difference.

Fetch the pinned C++ reference first, as described in rust/cpp-baseline/README.md.
"""

from __future__ import annotations

import difflib
import json
import sys
from pathlib import Path

import compare_upstream as upstream_api

MANIFEST = upstream_api.MANIFEST
VOID = upstream_api.VOID
PAGE = Path(__file__).resolve().parents[3] / "doc/source/api/class_reference.md"

# One sentence per class: what it is for. What works and what does not is
# the status line and the manifest's, not this.
GLOSSES = {
    "RivenCrowdGrid": "Routes pedestrians to shared exits and reserves their next steps on an editable grid.",
    "RivenHybridRoom": "Compares authored seams, dense cells and local cuts on a cell-aligned room.",
    "RivenCaveWater": "Simulates water in editable voxel cavities and exports padded rock pages.",
    "RivenMineLevels": "Transfers water between stacked galleries through holes cut in two-layer rock floors.",
    "RivenMineStream": "Streams mine chunks and restores cuts, roof motion and water from a common checkpoint.",
    "RivenWetDeck": "Runs the coupled timber, sediment and water experiment.",
    "RivenGrains": "Simulates a dry granular column on a removable deck with dense or active-cell updates.",
    "RivenTimberBeam": "Loads timber profiles and tests bending, midspan fracture and recovery of a simply supported voxel beam.",
    "RivenEditJournal": "Records atomic palette edits and checks the region revisions read by pending jobs.",
    "RivenDebrisBudget": "Budgets cosmetic debris before launch and advances a fixed 120 Hz clock from elapsed microseconds.",
    "RivenSurfaceScheduler": "Chooses a CPU or GPU rebuild for one surface. Report completed frame timings to adapt the next decision.",
    "RivenVolume": "Prepares an editable mesh field. Use `rebuild_impact()` to transfer struck material into fragments, or `edit()` and `rebuild()` for a brush stroke. Call `poll()` until an asynchronous request completes before draining results.",
    "VoxelGeneratorScript": "Extend this resource in GDScript to fill voxel blocks on the terrain’s paging threads.",
    "VoxelStreamScript": "Extend this resource in GDScript to load and save blocks on the terrain’s paging threads.",
    "VoxelBuffer": "A rectangular grid of voxels with up to eight channels. Generators fill buffers, meshers read them and tools edit them.",
    "VoxelFormat": "The bit depth of each of the eight channels. `configure_buffer` and `create_buffer` give a buffer those depths.",
    "VoxelColorPalette": "The 256 colors the cubes mesher maps channel values to.",
    "VoxelCompressedData": "Stores compressed bytes. Use `compress_bytes` and `decompress_bytes` to convert a byte array.",
    "VoxelBlockSerializer": "Writes the voxels of a `VoxelBuffer` to bytes and reads them back, compressed or not.",
    "VoxelRaycastResult": "Read-only hit information from a voxel tool, including the hit voxel, previous voxel, surface distance and face normal.",
    "VoxelBlockRaycastResult": "A raycast hit that also keeps the id of the voxel. No tool answers it yet.",
    "VoxelDataBlockEnterInfo": "What `_on_data_block_entered` gives: the position and level of the block, whether its voxels were edited, the voxels, and the peer of the viewer that asked.",
    "VoxelSaveCompletionTracker": "Counts pending and completed blocks for one asynchronous save. Check `is_aborted()` after completion to detect a failed save.",
    "VoxelTaskIndicator": "Tracks active tasks. `is_busy()` stays true while work remains.",
    "VoxelTerrain": "Pages fixed-resolution blocks around each viewer and remeshes affected blocks after edits.",
    "VoxelLodTerrain": "Streams several levels of detail. Blocks split and merge as viewers move.",
    "VoxelViewer": "Defines the area that a terrain loads and specifies whether to build visual meshes and colliders. A data-only viewer is useful on a headless server.",
    "VoxelNode": "Use `VoxelTerrain` or `VoxelLodTerrain` in scenes and scripts. Both implement this API directly on `Node3D`. Neither satisfies a `VoxelNode` type annotation. The `NODE_CONVERSION_INCLUDE_*` flags remain available on all three classes.",
    "VoxelEngine": "Godot singleton for thread settings, runtime statistics and version information. Each terrain owns a worker pool.",
    "VoxelTerrainReplicator": "Tracks changed blocks per peer. The server polls for frames and the client applies them. Your game supplies the transport.",
    "VoxelGenerator": "Base generator API. Calling `generate_block` on this class alone leaves the buffer unchanged.",
    "VoxelGeneratorFjord": "Seeded signed-distance landscape with a sheltered coastline, ridges and dry cave galleries. Used by the Rivenfjord demo. Query the original terrain with `height_at` and `sdf_at`.",
    "VoxelGeneratorFlat": "Fills voxels below the configured `height`.",
    "VoxelGeneratorWaves": "Generates rolling terrain controlled by `pattern_size` and `pattern_offset`.",
    "VoxelGeneratorNoise2D": "A heightmap terrain from a 2D noise, shaped by a curve.",
    "VoxelGeneratorNoise": "A terrain from a 3D noise: `height_start` and `height_range` pick an isosurface of it.",
    "VoxelGeneratorImage": "A terrain whose heights are the red channel of an image.",
    "VoxelGeneratorHeightmap": "Builds a height field from seeded noise. Set `frequency` to control the scale of hills and `height_range` for their vertical extent.",
    "VoxelGeneratorGraph": "Evaluates a node graph for each block. Edit the graph through `get_main_function()`. The older `add_node` and `get_graph_json` interface remains available.",
    "VoxelGeneratorMultipass": "Applies generators in sequence. The upstream `VoxelGeneratorMultipassCB` API remains deferred.",
    "FastNoise2": "The noise of FastNoise2, sampled in 2D and 3D and as an image.",
    "ZN_FastNoiseLite": "The noise of FastNoiseLite, with the settings of upstream's own copy of it.",
    "ZN_FastNoiseLiteGradient": "The gradient of a `ZN_FastNoiseLite`, for domain warp.",
    "ZN_SpotNoise": "A noise of scattered spots: cells with a jittered point each, nearest to a position or within an area.",
    "NoisePattern2D": "A 2D noise pattern of a seed and a scale.",
    "VoxelMesher": "Base mesher API. Use a concrete mesher to obtain a mesh from `build_mesh`.",
    "VoxelMesherTransvoxel": "Extracts smooth triangle meshes from signed distances and joins neighbouring levels of detail.",
    "VoxelMesherCubes": "Builds coloured cube faces with optional greedy merging and palette lookup.",
    "VoxelMesherBlocky": "Selects a library model for each block type.",
    "VoxelBlockyLibrary": "Maps voxel values to models. Reserve index zero for an empty model to represent air.",
    "VoxelBlockyTypeLibrary": "Maps each combination of block type and attribute values to a model index. Save its ID map to preserve existing worlds. Index zero represents air.",
    "VoxelBlockyType": "Defines a base model and variants. A variant can override the model or use a rotated copy of the base.",
    "VoxelBlockyModel": "Describes colour, transparency, collision boxes and per-surface settings shared by block models.",
    "VoxelBlockyModelCube": "A cube with a tile per face. `height` makes it shorter; the six tiles are also the dynamic properties `tile_left`, `tile_right`, `tile_bottom`, `tile_top`, `tile_back` and `tile_front`.",
    "VoxelBlockyModelEmpty": "Represents empty space.",
    "VoxelBlockyModelMesh": "Bakes a mesh in a voxel's unit box. A model centred on the origin will be offset by half a voxel.",
    "VoxelBlockyModelFluid": "A fluid at one level. Adjacent levels determine its surface slope.",
    "VoxelBlockyFluid": "The material and flow settings shared by a fluid’s levels.",
    "VoxelBlockyAttribute": "Shared interface for block attributes. A bare instance has one value and the name `base`.",
    "VoxelBlockyAttributeAxis": "Aligns the model with the X, Y or Z axis. Defaults to Z.",
    "VoxelBlockyAttributeRotation": "Provides 12 orthogonal orientations by default. Call `set_horizontal_roll_enabled(true)` to allow all 24.",
    "VoxelBlockyAttributeDirection": "Faces one of six directions. Defaults to negative Z.",
    "VoxelBlockyAttributeCustom": "Defines named values for custom block variants.",
    "VoxelStream": "Base stream API. Choose a concrete stream to load or save blocks.",
    "VoxelStreamMemory": "A stream that keeps its blocks in memory.",
    "VoxelStreamRegionFiles": "A stream that keeps its blocks in region files on disk.",
    "VoxelStreamSQLite": "Stores the configured path only. Reading and writing SQLite databases remains deferred.",
    "VoxelInstancer": "Scatters library items over terrain meshes. Mesh items use one MultiMesh per block. Scene items create one scene per instance.",
    "VoxelInstancerRigidBody": "Provides a stationary rigid body with a collision node for each configured shape. Freeing the body removes the instance.",
    "VoxelInstanceLibrary": "The items an instancer places, by id.",
    "VoxelInstanceLibraryItem": "Shared placement settings for an item, including density, size and ground alignment.",
    "VoxelInstanceLibraryMultiMeshItem": "An item drawn as a `MultiMesh`, with meshes of several levels of detail and the colliders of its instances.",
    "VoxelInstanceLibrarySceneItem": "An item that is a scene, instantiated once per instance.",
    "VoxelInstanceComponent": "A child node that links a scene instance to its instancer and tracks removal.",
    "VoxelModifier": "The base of the modifiers: `operation` and `smoothness`. The kinds are its siblings here and carry both themselves.",
    "VoxelModifierSphere": "Adds or removes a sphere where it is placed, as a child of a `VoxelLodTerrain`.",
    "VoxelModifierMesh": "Adds or removes the shape of a mesh baked with `VoxelMeshSDF`.",
    "VoxelMeshSDF": "A mesh baked into a signed distance field, for `VoxelModifierMesh` and the `do_mesh` of a tool.",
    "VoxelTool": "The base of the tools. It edits nothing by itself: every brush reports an error when called on it.",
    "VoxelToolBuffer": "The tool of a `VoxelBuffer`, editing it in place.",
    "VoxelToolTerrain": "The tool of a `VoxelTerrain`: every voxel it writes is an edit of the terrain.",
    "VoxelToolLodTerrain": "The tool of a `VoxelLodTerrain`.",
    "VoxelBoxMover": "Tells how far a box-shaped character may move without crossing a voxel box.",
    "VoxelAStarGrid3D": "A* pathfinding for agents walking on blocky terrain.",
    "VoxelGraphFunction": "Describes nodes, parameters, connections and calls to other functions in a generator graph.",
    "VoxelGraphNode": "The type of a node of a graph.",
    "VoxelGraphConnection": "A connection between two ports of a graph.",
    "VoxelGraphPreview": "The resolution of a preview of a graph.",
    "VoxelGraphNodesDocData": "A list of documentation entries for the kinds of graph nodes.",
    "VoxelGraphEditorWindow": "Whether the window of a graph is open, and whether the graph has unsaved changes.",
    "ZN_Curve": "A curve through points, sampled by `VoxelGeneratorNoise2D` and by graph nodes.",
    "VoxelVoxLoader": "Loads the first model of a `.vox` file of MagicaVoxel into a `VoxelBuffer` of the model's size. A `RefCounted`, whose `load_from_file` is static.",
    "VoxelAboutWindow": "The version the about window shows.",
    "VoxelEditorCameraCache": "Remembers one camera position for the editor.",
}

# The classes by subject, in the order of the page.
GROUPS = [
    ("Voxels and data", [
        "RivenVolume", "RivenCaveWater", "RivenMineLevels", "RivenMineStream", "RivenWetDeck", "RivenHybridRoom", "RivenGrains", "RivenTimberBeam", "RivenEditJournal", "RivenCrowdGrid", "RivenDebrisBudget", "RivenSurfaceScheduler",
        "VoxelBuffer", "VoxelFormat", "VoxelColorPalette", "VoxelCompressedData",
        "VoxelBlockSerializer", "VoxelRaycastResult", "VoxelBlockRaycastResult",
        "VoxelDataBlockEnterInfo", "VoxelSaveCompletionTracker", "VoxelTaskIndicator",
    ]),
    ("Terrains", [
        "VoxelTerrain", "VoxelLodTerrain", "VoxelViewer", "VoxelNode", "VoxelEngine",
        "VoxelTerrainReplicator",
    ]),
    ("Generators", [
        "VoxelGenerator", "VoxelGeneratorFlat", "VoxelGeneratorFjord", "VoxelGeneratorWaves", "VoxelGeneratorNoise2D",
        "VoxelGeneratorNoise", "VoxelGeneratorImage", "VoxelGeneratorHeightmap",
        "VoxelGeneratorGraph", "VoxelGraphFunction", "VoxelGeneratorMultipass", "FastNoise2", "ZN_FastNoiseLite",
        "ZN_FastNoiseLiteGradient", "ZN_SpotNoise", "NoisePattern2D",
    ]),
    ("Meshers", [
        "VoxelMesher", "VoxelMesherTransvoxel", "VoxelMesherCubes", "VoxelMesherBlocky",
    ]),
    ("Blocky models and types", [
        "VoxelBlockyLibrary", "VoxelBlockyTypeLibrary", "VoxelBlockyType", "VoxelBlockyModel",
        "VoxelBlockyModelCube", "VoxelBlockyModelEmpty", "VoxelBlockyModelMesh",
        "VoxelBlockyModelFluid", "VoxelBlockyFluid", "VoxelBlockyAttribute",
        "VoxelBlockyAttributeAxis", "VoxelBlockyAttributeRotation", "VoxelBlockyAttributeDirection",
        "VoxelBlockyAttributeCustom",
    ]),
    ("Streams", [
        "VoxelStream", "VoxelStreamMemory", "VoxelStreamRegionFiles", "VoxelStreamSQLite",
    ]),
    ("Instancing", [
        "VoxelInstancer", "VoxelInstanceLibrary", "VoxelInstanceLibraryItem",
        "VoxelInstanceLibraryMultiMeshItem", "VoxelInstanceLibrarySceneItem",
        "VoxelInstancerRigidBody", "VoxelInstanceComponent",
    ]),
    ("Modifiers", [
        "VoxelModifier", "VoxelModifierSphere", "VoxelModifierMesh", "VoxelMeshSDF",
    ]),
    ("Editing tools and physics", [
        "VoxelTool", "VoxelToolBuffer", "VoxelToolTerrain", "VoxelToolLodTerrain",
        "VoxelBoxMover", "VoxelAStarGrid3D",
    ]),
    ("Graph and editor helpers", [
        "VoxelGraphNode", "VoxelGraphConnection", "VoxelGraphPreview",
        "VoxelGraphNodesDocData", "VoxelGraphEditorWindow", "ZN_Curve", "VoxelVoxLoader",
        "VoxelAboutWindow", "VoxelEditorCameraCache",
    ]),
]


# Members upstream's terrain nodes get from the engine's `GeometryInstance3D`.
# The port's nodes are plain `Node3D`, so they register these themselves: they
# are upstream's, not the port's own.
ENGINE_INHERITED = {
    "cast_shadow", "get_cast_shadow", "set_cast_shadow",
    "gi_mode", "get_gi_mode", "set_gi_mode",
    "render_layers_mask", "get_render_layers_mask", "set_render_layers_mask",
}

# `graph_data` and its accessors, which upstream registers on both graph
# classes with `PROPERTY_USAGE_INTERNAL`. Godot's doc generator leaves such a
# property out of the class XML, so the pinned reference lacks what is
# upstream's.
INTERNAL_UPSTREAM = {
    "graph_data", "_get_graph_data", "_set_graph_data",
}


def load_manifest() -> dict:
    return json.loads(MANIFEST.read_text())


def method_line(name: str, method: dict) -> str:
    arguments = ", ".join(f"{argument['name']}: {argument['type']}" for argument in method["args"])
    if method.get("vararg"):
        arguments = f"{arguments}, ..." if arguments else "..."
    result = method["return"]
    return f"`{name}({arguments})`" if result == VOID else f"`{name}({arguments}) -> {result}`"


def upstream_method_line(name: str, method: dict) -> str:
    arguments = ", ".join(
        f"{argument or '_'}: {argument_type}"
        for argument, argument_type in zip(method["args"], method["arg_types"])
    )
    result = method["return"]
    return f"`{name}({arguments})`" if result == VOID else f"`{name}({arguments}) -> {result}`"


# Classes a plain build leaves out: they need the cargo feature
# `script-callbacks`, which guards every call from a script. This page is
# rendered from a build that has them, so it lists the whole surface.
FEATURE_CLASSES = {
    "VoxelGeneratorScript",
    "VoxelStreamScript",
}


def short(text: str, limit: int = 48) -> str:
    return text if len(text) <= limit else f"{text[:limit - 3]}..."


def render_class(name: str, registered: dict, classes: dict, statuses: dict) -> list[str]:
    chain = upstream_api.upstream_ancestors(name, classes)
    expected = {
        "methods": {},
        "properties": {},
        "accessors": {},
        "signals": {},
        "constants": {},
    }
    for ancestor in chain:
        for kind, members in upstream_api.upstream_surface(classes[ancestor]).items():
            expected[kind].update(members)
    own = name not in classes

    lines = [f"### {name}", "", f"Inherits `{registered['parent']}`."]
    if registered.get("abstract"):
        lines[-1] += " Abstract. Godot cannot instantiate this class."
    status = statuses.get(name, {}).get("status")
    if own:
        lines[-1] += " **Rivenfjord extension**."
    elif status == "complete":
        lines[-1] += " **Complete** against the pinned API."
    elif status == "partial":
        lines[-1] += " **Partial** support for the pinned API."
    else:
        lines[-1] += " **Deferred**. The registered class is a placeholder."
    if name in FEATURE_CLASSES:
        lines[-1] += (
            " Requires the `script-callbacks` Cargo feature."
        )
    lines.append("")
    if name in GLOSSES:
        lines += [GLOSSES[name], ""]
    else:
        lines += [f"(No description yet: `{name}`.)", ""]

    properties = registered["properties"]
    accessors = {line[side] for line in properties.values() for side in ("setter", "getter") if side in line}
    methods = {key: value for key, value in registered["methods"].items() if key not in accessors}

    if methods:
        lines += ["**Methods**", ""]
        lines += [f"- {method_line(key, value)}" for key, value in methods.items()]
        lines.append("")
    if properties:
        lines += ["**Properties**", ""]
        for key, value in properties.items():
            default = short(value["default"]) if "default" in value else None
            if default is not None and "[" in default:
                # `Array[AABB]([])` reads as a link to a markdown parser.
                default = f"`{default}`"
            suffix = f" = {default}" if default is not None else ""
            if value.get("saved") and not value.get("shown"):
                suffix += " *(saved, not in the inspector)*"
            elif value.get("shown") and not value.get("saved"):
                suffix += " *(inspector only, not saved)*"
            lines.append(f"- `{key}: {value['type']}`{suffix}")
        lines.append("")
    if registered["signals"]:
        lines += ["**Signals**", ""]
        for key, arguments in registered["signals"].items():
            names = ", ".join(f"{argument['name']}: {argument['type']}" for argument in arguments)
            lines.append(f"- `{key}({names})`")
        lines.append("")
    if registered["constants"]:
        lines += ["**Constants**", ""]
        lines.append(
            ", ".join(f"`{key} = {value}`" for key, value in registered["constants"].items())
        )
        lines.append("")

    if own:
        return lines + [""]

    # An accessor upstream binds as a method belongs to its property.
    upstream_accessors = {accessor for pair in expected["accessors"].values() for accessor in pair}
    port_only = [
        method_line(key, value)
        for key, value in registered["methods"].items()
        if key not in expected["methods"]
        and key not in upstream_accessors
        and key not in ENGINE_INHERITED
        and key not in INTERNAL_UPSTREAM
    ]
    port_only += [
        f"`{key}`" for key in properties
        if key not in expected["properties"]
        and key not in ENGINE_INHERITED
        and key not in INTERNAL_UPSTREAM
    ]
    port_only += [f"`{key}(...)`" for key in registered["signals"] if key not in expected["signals"]]
    port_only += [f"`{key}`" for key in registered["constants"] if key not in expected["constants"]]
    if port_only:
        lines += ["**Rivenfjord additions**", "", ", ".join(port_only), ""]

    missing = [
        upstream_method_line(key, value)
        for key, value in expected["methods"].items()
        if key not in registered["methods"] and key not in accessors
    ]
    missing += [
        f"`{key}: {kind}`" for key, kind in expected["properties"].items() if key not in properties
    ]
    missing += [f"`{key}(...)`" for key in expected["signals"] if key not in registered["signals"]]
    missing += [f"`{key}`" for key in expected["constants"] if key not in registered["constants"]]
    if missing:
        lines += ["**Missing upstream members**", "", ", ".join(missing), ""]
    return lines + [""]


def check(page: str) -> int:
    """Whether the committed page is this one."""
    committed = PAGE.read_text()
    if committed == page:
        print(f"{PAGE.name} is what the extension registers")
        return 0
    sys.stdout.writelines(difflib.unified_diff(
        committed.splitlines(keepends=True), page.splitlines(keepends=True),
        "committed", "registered", n=0))
    print(f"{PAGE.name} is out of date, render it again", file=sys.stderr)
    return 1


def main() -> int:
    arguments = sys.argv[1:]
    checking = arguments[:1] == ["--check"]
    if checking:
        arguments = arguments[1:]
    if len(arguments) != 1:
        print(__doc__, file=sys.stderr)
        return 2
    registered = json.loads(Path(arguments[0]).read_text())
    manifest = load_manifest()
    commit = manifest["upstream"]["commit"]
    statuses = {entry["name"]: entry for entry in manifest["classes"]}
    classes = upstream_api.upstream_classes(commit)

    listed = [name for _, names in GROUPS for name in names]
    unlisted = sorted(set(registered) - set(listed))
    if unlisted:
        GROUPS.append(("Other", unlisted))

    counts = manifest["status_counts"]
    own = len(registered.keys() - classes.keys())
    absent = sorted(classes.keys() - registered.keys())

    out = [
        "# Class reference",
        "",
        "Godot reports the methods, properties, signals and constants below.",
        "This reference includes the optional `script-callbacks` feature,",
        "which enables `VoxelGeneratorScript` and `VoxelStreamScript`.",
        "",
        f"Of {len(classes)} classes in [the reference revision](https://github.com/Zylann/godot_voxel/tree/{commit}),",
        f"the [compatibility report](../status.md#api-compatibility) lists {counts['complete']} complete,",
        f"{counts['partial']} partial and {counts['deferred']} deferred. This build registers {len(registered)} classes,",
        f"including {own} Rivenfjord extensions.",
        "",
        "## Find a class",
        "",
    ]
    for title, names in GROUPS:
        links = [f"[`{name}`](#{name.lower()})" for name in names if name in registered]
        if links:
            out += [f"- **{title}** " + ", ".join(links)]
    out += [
        "",
        "## Compatibility notes",
        "",
        "The binding preserves upstream class names. With gdext, extension classes",
        "cannot inherit from each other. Each concrete class declares the shared",
        "API directly, including the relevant `GeometryInstance3D` members.",
        "",
    ]
    if absent:
        out.extend([
            "The following upstream classes are absent from this build.",
            "",
            ", ".join(f"`{name}`" for name in absent) + ".",
            "",
        ])
    out += [
        "See [contributing](../contributing.md#regenerate-the-class-reference) for the generation steps.",
        "",
    ]
    for title, names in GROUPS:
        out += [f"## {title}", ""]
        for name in names:
            if name in registered:
                out += render_class(name, registered[name], classes, statuses)
    page = "\n".join(out).rstrip() + "\n"
    if checking:
        return check(page)
    print(page, end="")
    return 0


if __name__ == "__main__":
    sys.exit(main())
