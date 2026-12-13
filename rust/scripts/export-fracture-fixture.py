"""Generate an original two-material glTF or GLB for the destruction integration test.

Run in a separate Blender process with --background --factory-startup
--python-exit-code 1 --python scripts/export-fracture-fixture.py -- /path/panel.glb.
The file contains one closed manifold, a UV seam and an embedded texture.
"""
from pathlib import Path
import math
import sys

import bmesh
import bpy


def finishes():
    tile = bpy.data.images.new("Salt tile", width=16, height=16, alpha=True)
    pixels = []
    for y in range(16):
        for x in range(16):
            light = (x // 4 + y // 4) % 2 == 0
            pixels.extend((0.16, 0.53, 0.49, 1.0) if light else (0.10, 0.25, 0.31, 1.0))
    tile.pixels[:] = pixels
    tile.pack()
    stone = bpy.data.materials.new("Salt slate")
    stone.use_nodes = True
    texture = stone.node_tree.nodes.new("ShaderNodeTexImage")
    texture.image = tile
    shader = stone.node_tree.nodes.get("Principled BSDF")
    stone.node_tree.links.new(texture.outputs["Color"], shader.inputs["Base Color"])
    metal = bpy.data.materials.new("Ochre trim")
    metal.diffuse_color = (0.86, 0.35, 0.06, 1.0)
    return stone, metal


def panel():
    # A single extruded wall with a pitched crown. The top strip meets the
    # vertical sides along shared edges. Bottom centre is the local origin.
    profile = [(-2, 0), (2, 0), (2, 2.5), (1.5, 3.0), (0, 3.5), (-1.5, 3.0), (-2, 2.5)]
    n = len(profile)
    vertices = [(x, y, z) for y in (-0.25, 0.25) for x, z in profile]
    faces = [list(range(n)), list(reversed(range(n, 2 * n)))]
    for i in range(n):
        j = (i + 1) % n
        faces.append((i, i + n, j + n, j))
    mesh = bpy.data.meshes.new("Panel")
    mesh.from_pydata(vertices, [], faces)
    mesh.update()
    assert not mesh.validate()
    bm = bmesh.new()
    bm.from_mesh(mesh)
    assert all(e.is_manifold and e.is_contiguous for e in bm.edges)
    assert math.isclose(bm.calc_volume(signed=True), 6.25, abs_tol=0.00001)
    bm.free()
    for material in finishes():
        mesh.materials.append(material)
    uv = mesh.uv_layers.new(name="Stone UV")
    for face in mesh.polygons:
        face.material_index = int(face.index >= 2)
        for corner in face.loop_indices:
            p = mesh.vertices[mesh.loops[corner].vertex_index].co
            uv.data[corner].uv = ((p.x + 2.0) / 4.0, p.z / 3.5)
    obj = bpy.data.objects.new("RivenfjordPanel", mesh)
    bpy.context.scene.collection.objects.link(obj)
    return obj


def export_selected(obj, dest):
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    form = {".glb": "GLB", ".gltf": "GLTF_SEPARATE"}[dest.suffix.lower()]
    result = bpy.ops.export_scene.gltf(
        filepath=str(dest), export_format=form, use_selection=True,
        export_texcoords=True, export_materials="EXPORT", export_normals=True
    )
    assert result == {"FINISHED"} and dest.is_file()


if __name__ == "__main__":
    export_selected(panel(), Path(sys.argv[sys.argv.index("--") + 1]).resolve())
