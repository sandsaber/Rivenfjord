extends RefCounted
## Physical keys stay independent of the player's keyboard layout. IDs match
## the native edit API and the materials exposed by fracture.gd.

const MODES := ["Smooth", "Cubes"]
const BRUSHES := ["Sphere", "Cube", "Capsule", "Crystal"]
const MATERIALS := ["Stone", "Wood", "Brick", "Concrete", "Metal", "Glass", "Charred wood"]

var mode := 0
var material_id := 1
var shape := 0
var restore := false
var _crystal: ArrayMesh


func key(keycode: int) -> bool:
	match keycode:
		KEY_V: mode = 1 - mode
		KEY_B: shape = (shape + 1) % BRUSHES.size()
		KEY_C: material_id = material_id % MATERIALS.size() + 1
		KEY_R: restore = not restore
		_: return false
	return true


func mode_name() -> String:
	return MODES[mode]


func brush_name() -> String:
	return BRUSHES[shape]


func material_name() -> String:
	return MATERIALS[material_id - 1]


func extent(radius: float) -> Vector3:
	return Vector3.ONE * radius


## Drill along the inward normal. Pass the opposite normal for extrusion.
func endpoint(point: Vector3, normal: Vector3, radius: float) -> Vector3:
	return point - normal * radius * 1.6 if shape == 2 else point


func stamp() -> Mesh:
	if shape != 3:
		return null
	if not _crystal:
		_crystal = _gemstone()
	return _crystal


## Eight facets around a tapered base and a bevelled crown. Use shared ring
## indices so that the last edge closes exactly at the first corner.
static func _gemstone() -> ArrayMesh:
	var vertices := PackedVector3Array([Vector3.UP * 0.68, Vector3.DOWN])
	var indices := PackedInt32Array()
	for i in 8:
		var angle := TAU * i / 8.0
		var spoke := Vector3(cos(angle), 0.0, sin(angle))
		vertices.append(spoke * 0.55 + Vector3.UP * 0.68)
		vertices.append(spoke + Vector3.UP * 0.18)
		var a := 2 + i * 2
		var b := 2 + ((i + 1) % 8) * 2
		indices.append_array(PackedInt32Array([
			0, a, b,
			a, a + 1, b + 1,
			a, b + 1, b,
			1, b + 1, a + 1
		]))
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = vertices
	arrays[Mesh.ARRAY_INDEX] = indices
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh
