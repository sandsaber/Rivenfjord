"""Generate an original two-material glTF or GLB for the destruction integration test.

Run in a separate Blender 5.3 process with --background --factory-startup
--python-exit-code 1 --python scripts/export-fracture-fixture.py -- /path/panel.glb.
The file contains one closed manifold, a UV seam and a compass texture (embedded in GLB).
"""
from pathlib import Path
import math
import sys

import bmesh
import bpy


def slate(x, z):
    # A continuous compass inlay over staggered slate. The concentric lines
    # make a projection error at a UV seam visible from either side.
    row = int(z * 4)
    horizontal = (x + (row % 2) * 0.375) % 0.75
    vertical = z % 0.25
    edge = min(horizontal, 0.75 - horizontal, vertical, 0.25 - vertical)
    blue = (0.055, 0.255, 0.29)
    light = (0.35, 0.75, 0.68)
    gold = (0.96, 0.65, 0.245)
    if edge < 0.007:
        return (0.035, 0.115, 0.14)
    if abs(x) > 1.80 or z < 0.2:
        if abs(abs(x) - 1.87) < 0.015 or abs(z - 0.12) < 0.015:
            return gold
        return blue
    y = z - 1.52
    radius = math.hypot(x, y)
    angle = math.atan2(y, x)
    if abs(radius - 1.19) < 0.018 or abs(radius - 1.28) < 0.009:
        return gold
    if 1.21 < radius < 1.26 and math.cos(48 * angle) > 0.80:
        return light
    # Fold eight compass points into one wedge, then shade the two facets.
    local = math.remainder(angle, math.pi / 4)
    along = radius * math.cos(local)
    across = radius * math.sin(local)
    if along + 3.75 * abs(across) < 1.13:
        return gold if across > 0 else (0.65, 0.32, 0.10)
    if abs(abs(x) - 1.55) + abs(y) < 0.115 or abs(x) + abs(y - 1.54) < 0.115:
        return gold
    shade = 0.88 + 0.14 * math.sin(35 * row + 9 * (x - horizontal))
    if vertical > 0.23:
        shade += 0.22
    return tuple(value * shade for value in (0.10, 0.415, 0.435))


def finishes():
    width, height = 512, 448
    tile = bpy.data.images.new("Salt tile", width=width, height=height, alpha=True)
    pixels = []
    for y in range(height):
        for x in range(width):
            pixels.extend((*slate((x + 0.5) / 128 - 2, (y + 0.5) / 128), 1.0))
    tile.pixels[:] = pixels
    tile.pack()
    stone = bpy.data.materials.new("Salt slate")
    texture = stone.node_tree.nodes.new("ShaderNodeTexImage")
    texture.image = tile
    shader = stone.node_tree.nodes.get("Principled BSDF")
    shader.inputs["Roughness"].default_value = 0.78
    stone.node_tree.links.new(texture.outputs["Color"], shader.inputs["Base Color"])
    metal = bpy.data.materials.new("Ochre trim")
    trim = metal.node_tree.nodes.get("Principled BSDF")
    trim.inputs["Base Color"].default_value = (0.86, 0.35, 0.06, 1.0)
    trim.inputs["Metallic"].default_value = 0.35
    trim.inputs["Roughness"].default_value = 0.55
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
