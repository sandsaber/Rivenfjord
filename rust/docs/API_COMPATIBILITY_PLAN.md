# Godot API compatibility plan

Older documents call this track R9. It has a separate scope and numbering from the destruction experiments. The
[manifest](../voxel-gdext/api/port_status.json) compares Rivenfjord with
[Zylann/godot_voxel at `44ef4bf1`](https://github.com/Zylann/godot_voxel/tree/44ef4bf1e9914fed7c02b5577c494ff11342d2d2).
As of 2026-12-23, it lists **61 complete, 5 partial and 7 deferred** classes.
A complete class implements the pinned public API and cites executable
behavioral tests. The manifest covers optional builds too. Rivenfjord additions
such as `VoxelGeneratorFjord` and `VoxelTerrainReplicator` are tracked separately.

## What keeps five classes partial

| Classes | Available now | Missing behavior |
|---|---|---|
| `VoxelTerrain`, `VoxelLodTerrain` | CPU generation, paging, editing, rendering, collision and saves | Both lack GPU block generation. The LOD terrain stores detail normal map settings without generating those maps. |
| `VoxelInstanceLibraryItem`, `VoxelInstanceLibraryMultiMeshItem`, `VoxelInstanceLibrarySceneItem` | The instancer places items, tracks edits and saves persistent LOD0 layers in a memory stream. | The `generator` property depends on the deferred `VoxelInstanceGenerator`. |

Both dependencies are outside the current scope. Completing these classes
would require testing the missing behavior in Godot. Registering additional
properties alone would leave the gaps open.

## Work remaining

| Track | Scope | Validation |
|---|---|---|
| API-A | GPU block generation and detail normal maps | Compare generated terrain, edits and LOD transitions with the CPU reference. |
| API-B | Instance generation and the three library item classes | Check placement, reload and removal through the public generator property. |
| API-C | Other deferred classes | Review the blocky base class, multipass tools, SQLite stream, multiplayer synchronizer and threaded task against the pinned engine before scheduling work. |

These are separate decisions. The live castle protocol does not implement the upstream synchronizer.

## Review and evidence

The eight R9 stages covered generators and noise, meshers and serialization,
streams, terrain and engine, blocky libraries, tools, instancing, and auxiliary
classes. Each cohort records its remaining exceptions in the manifest.

For an API compatibility change, compare the pinned surface, review runtime correctness and
test coverage, and run formatting, Clippy, tests and Godot smoke checks before
pushing to the working branch. The compatibility process calls for separate reviewers for
parity, runtime behavior, test quality and verification. Reviewers rotate by
stage. Resolve blocking findings before pushing commits directly to the
working branch. See the [contributor guide](../../doc/source/contributing.md)
and [manifest checks](../voxel-gdext/tests/port_status.rs).
