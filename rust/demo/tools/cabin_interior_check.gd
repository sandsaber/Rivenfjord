extends SceneTree
## Exercise the same collision and damage path as the playable cabin.
const Cabin = preload("res://cabin/cabin.gd")
const Explorer = preload("res://explorer.gd")
var cabin := Cabin.new()
var failed := false


func _initialize() -> void:
	_run.call_deferred()


func _check(ok: bool, label: String) -> void:
	print("CABIN ", "PASS " if ok else "FAIL ", label)
	failed = failed or not ok


func _clear_path(from: Vector3, to: Vector3) -> bool:
	var capsule := CapsuleShape3D.new()
	capsule.height = 1.8
	capsule.radius = .34
	var query := PhysicsShapeQueryParameters3D.new()
	query.shape = capsule
	query.collision_mask = 2
	for i in 25:
		query.transform = Transform3D(Basis.IDENTITY, from.lerp(to, float(i) / 24))
		if not root.world_3d.direct_space_state.intersect_shape(query, 1).is_empty():
			return false
	return true


func _cell(at: Vector3i) -> int:
	return cabin._buffer.get_voxel_v(Cabin.OFFSET + Cabin.PADDING + at, Cabin.CHANNEL)


func _settle() -> void:
	await physics_frame
	await physics_frame


func _walk_in() -> bool:
	# The Fjord generator has a flat 12 m lawn around the cabin. Recreate
	# that approach and use the exact controller and collision mask of the game.
	var lawn := StaticBody3D.new()
	var shape := CollisionShape3D.new()
	var box := BoxShape3D.new()
	box.size = Vector3(12, 1, 16)
	shape.shape = box
	lawn.position = Vector3(0, 11.5, 0)
	lawn.add_child(shape)
	root.add_child(lawn)
	var explorer := Explorer.new()
	root.add_child(explorer)
	explorer.place(Vector3(0, 13.59, 5.85), Vector3(0, 13.59, 0))
	explorer.flying = false
	await _settle()
	var event := InputEventKey.new()
	event.physical_keycode = KEY_W
	event.pressed = true
	Input.parse_input_event(event)
	for i in 150:
		await physics_frame
		explorer.walk(1.0 / 60.0, false)
		if explorer.position.z < 1.6:
			break
	event.pressed = false
	Input.parse_input_event(event)
	var arrived := explorer.position.z < 1.6 and explorer.is_on_floor()
	print("CABIN walk position ", explorer.position, " floor=", explorer.is_on_floor())
	explorer.queue_free()
	lawn.queue_free()
	await process_frame
	return arrived


func _run() -> void:
	root.add_child(cabin)
	cabin.setup({})
	await _settle()
	var entry := Vector3(0, 13.27, 4.8)
	var center := Vector3(0, 13.27, 0)
	_check(_clear_path(entry, center), "open entrance admits the player from the porch")
	_check(await _walk_in(), "explorer walks from the lawn into cabin without jumping")
	_check(not _clear_path(Vector3(6, 13.27, 1.3), Vector3(2, 13.27, 1.3)), "original side wall blocks the player")
	_check(_cell(Vector3i(13, 6, -14)) == Cabin.Lodge.LINEN and _cell(Vector3i(-15, 6, 3)) == Cabin.Lodge.HONEY,
		"furniture belongs to the voxel field")
	_check(_cell(Vector3i(-13, 3, -3)) == Cabin.Lodge.AIR and _cell(Vector3i(-15, 3, -3)) == Cabin.Lodge.OAK,
		"table legs leave open room on the sides")
	_check(_cell(Vector3i(-13, 7, 0)) == Cabin.Lodge.TEAL and _cell(Vector3i(-13, 13, 0)) == Cabin.Lodge.CREAM,
		"voxel vase and flowers are present")
	var flower := Cabin.GROUND + Vector3(-12.5, 13.5, .5) * Cabin.Lodge.PITCH
	_check(cabin.sculpt(flower, Vector3.UP, .22, false) and _cell(Vector3i(-13, 13, 0)) == Cabin.Lodge.AIR,
		"bouquet can be cut")
	var ray := PhysicsRayQueryParameters3D.create(Vector3(-2.2, 14, .50), Vector3(-2.2, 12.5, .50), 2)
	var hit := root.world_3d.direct_space_state.intersect_ray(ray)
	_check(not hit.is_empty() and hit.collider == cabin._body and hit.position.y > 13.0, "table has a physical surface")
	_check(not hit.is_empty() and cabin.sculpt(hit.position, hit.normal, .26, false), "table can be carved")
	var saved := cabin.snapshot()
	_check(saved.layout == 2 and not saved.cells.is_empty(), "furniture damage persisted with layout")
	cabin.setup(JSON.parse_string(JSON.stringify(saved)))
	await _settle()
	_check(cabin.snapshot() == saved and cabin.get_child_count() == 1, "furniture damage restored without duplicated body")
	_check(cabin._lights.size() == 2 and cabin._lights[0].visible and cabin._lights[1].visible, "warm hearth and lantern lights restored")
	var lamp := Cabin.GROUND + Vector3(Cabin.Lodge.LANTERN_LIGHT_CELL) * Cabin.Lodge.PITCH
	_check(cabin.sculpt(lamp, Vector3.FORWARD, .5, false) and not cabin._lights[1].visible, "destroyed lantern extinguishes")
	var side := Vector3(4, 13.4, 1.3)
	_check(cabin.sculpt(side, Vector3.RIGHT, 1.2, false), "side wall can be carved")
	await _settle()
	_check(_clear_path(Vector3(6, 13.27, 1.3), Vector3(2, 13.27, 1.3)), "existing side-wall excavation admits the player")
	_check(cabin.sculpt(Vector3(-1.0, 12.2, 4.7), Vector3.UP, .27, false), "ramp support can be carved")
	await _settle()
	_check(not cabin._ramp_planks[0].visible and cabin._ramp_shapes[0].disabled and cabin._ramp_planks[3].visible,
		"unsupported ramp plank and collider disappear together")
	cabin.setup(cabin.snapshot())
	await _settle()
	_check(not cabin._ramp_planks[0].visible and cabin._ramp_shapes[0].disabled, "ramp damage persists across reload")
	# Missing-layout saves retain the original filled door and cell coordinates.
	var old := {"cells": [[36, 9, 49, 0]]}
	cabin.setup(old)
	await _settle()
	_check(cabin.snapshot().layout == 1 and cabin.snapshot().cells == old.cells and cabin._lights.is_empty(), "legacy cells are kept in layout 1")
	_check(not _clear_path(entry, center), "legacy door remains closed")
	cabin.queue_free()
	await process_frame
	print("CABIN INTERIOR ", "FAIL" if failed else "PASS")
	quit(int(failed))
