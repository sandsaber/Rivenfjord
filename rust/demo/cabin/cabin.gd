extends "res://addons/rivenfjord/destructible.gd"

const Lodge = preload("res://cabin/lodge.gd")
const Solids = preload("res://fortress/solids.gd")
const SIZE := Vector3i(72, 60, 66)
const GROUND := Vector3(0, 12, 0)
const OFFSET := Vector3i(36, 5, 33)
var _layout := 2
var _lights: Array[OmniLight3D] = []
var _ramp_planks: Array[MeshInstance3D] = []
var _ramp_shapes: Array[CollisionShape3D] = []


func setup(saved: Dictionary) -> void:
	_layout = 2 if saved.is_empty() or saved.get("layout", 1) in [2, 2.0] else 1
	var buffer := VoxelBuffer.new()
	var padded_size := SIZE + 2 * PADDING
	buffer.create(padded_size.x, padded_size.y, padded_size.z)
	Lodge.new().build(buffer, OFFSET + PADDING, _layout)
	var pane := StandardMaterial3D.new()
	pane.albedo_color = Color("ffc362")
	pane.emission_enabled = true
	pane.emission = Color("ffac38")
	pane.emission_energy_multiplier = 1.15
	_mesher.transparent_material = pane
	_lights.clear()
	_ramp_planks.clear()
	_ramp_shapes.clear()
	_install_grid(buffer, SIZE, OFFSET, GROUND, Lodge.PITCH, Lodge.palette(), Lodge.TIMBER, saved, 2)
	_body.name = "CabinWalls"
	if _layout == 2:
		_add_lamp(Vector3(-14, 6, -8), Color("ff944c"), 4.5, 1.8)
		_add_lamp(Vector3(0, 18, -.5), Color("ffe2b2"), 5.5, 1.6)
		_sync_lights()
		_add_ramp()
		_sync_ramp()


func _add_lamp(at: Vector3, color: Color, reach: float, energy: float) -> void:
	var lamp := OmniLight3D.new()
	lamp.position = (Vector3(OFFSET) + at) * Lodge.PITCH
	lamp.light_color = color
	lamp.light_energy = energy
	lamp.omni_range = reach
	lamp.shadow_enabled = true
	_body.add_child(lamp)
	_lights.append(lamp)


func _sync_lights() -> void:
	var cells := [Lodge.HEARTH_LIGHT_CELL, Lodge.LANTERN_LIGHT_CELL]
	for i in _lights.size():
		_lights[i].visible = _buffer.get_voxel_v(OFFSET + PADDING + cells[i], CHANNEL) == Lodge.LIGHT


func _add_ramp() -> void:
	# Four sloped planks sit over the two voxel steps, with a flush top at
	# the porch. A capsule can traverse the incline without jumping.
	var profile := PackedVector2Array([Vector2(-3, -1) * Lodge.PITCH, Vector2(3, -1) * Lodge.PITCH,
		Vector2(3, 0) * Lodge.PITCH, Vector2(-3, 2) * Lodge.PITCH])
	var mesh := Solids.new().extrude(profile, 4 * Lodge.PITCH)
	var shape := mesh.create_convex_shape()
	for i in 4:
		var at := (Vector3(OFFSET) + Vector3(-6 + 4 * i, 0, 29)) * Lodge.PITCH
		var plank := MeshInstance3D.new()
		plank.mesh = mesh
		plank.position = at
		plank.rotation.y = -PI / 2
		var material := StandardMaterial3D.new()
		material.albedo_color = Color("b37949" if i % 2 else "a86c41")
		material.roughness = .94
		plank.material_override = material
		_body.add_child(plank)
		_ramp_planks.append(plank)
		var collider := CollisionShape3D.new()
		collider.shape = shape
		collider.position = at
		collider.rotation.y = plank.rotation.y
		_body.add_child(collider)
		_ramp_shapes.append(collider)


func _sync_ramp() -> void:
	for i in _ramp_planks.size():
		var supported := true
		for x in range(-8 + 4 * i, -4 + 4 * i):
			for z in range(25, 32):
				var y := 1 if z == 25 else (0 if z < 29 else -1)
				if _buffer.get_voxel_v(OFFSET + PADDING + Vector3i(x, y, z), CHANNEL) == Lodge.AIR:
					supported = false
		_ramp_planks[i].visible = supported
		_ramp_shapes[i].set_deferred("disabled", not supported)


func sculpt(world_hit: Vector3, normal: Vector3, radius: float, add: bool) -> bool:
	if not super.sculpt(world_hit, normal, radius, add):
		return false
	_sync_lights()
	_sync_ramp()
	return true


func snapshot() -> Dictionary:
	var state := super.snapshot()
	state["layout"] = _layout
	return state


func chimney_intact() -> bool:
	return _buffer.get_voxel_v(OFFSET + PADDING + Vector3i(-14, 50, -15), CHANNEL) != 0
