extends SceneTree
## Check the live collision and voxel fields independently of the source walk.
const District = preload("res://fortress/district.gd")
const TOWERS := ["Raven", "Watch", "Crown", "Salt", "Beacon"]
var fort := District.new()
var failed := false


func _initialize() -> void:
	_run.call_deferred()


func _check(ok: bool, label: String) -> void:
	if not ok:
		failed = true
		push_error(label)


func _idle() -> void:
	var deadline := Time.get_ticks_msec() + 20000
	while fort.is_busy() and Time.get_ticks_msec() < deadline:
		await process_frame
		OS.delay_msec(1)
	await physics_frame
	await physics_frame
	_check(fort.can_edit() and not fort.stats().failed, "District did not drain")


func _target(part: Node3D, a: Vector3, b: Vector3) -> String:
	var query := PhysicsRayQueryParameters3D.create(part.to_global(a), part.to_global(b), District.LAYER)
	var hit := root.world_3d.direct_space_state.intersect_ray(query)
	var owner := fort.owner_of(hit.get("collider"))
	return owner.debris_source_id if owner else ""


func _empty_core(id: String) -> void:
	var actor := fort.actor(id)
	var probe = actor.volume.fork_edit()
	var count := actor.solid_count()
	var center := actor.source_mesh.get_aabb().get_center()
	probe.edit(0, 0, center, Vector3.ONE * .65, Vector3.ZERO, 1, null)
	_check(count > 0 and probe.solid_count() == count, "Solid core in " + id)


func _run() -> void:
	var field := VoxelGeneratorFjord.new()
	field.seed = 731
	fort.cascading = false
	root.add_child(fort)
	fort.setup(field, {})
	await _idle()
	var hollow := TOWERS.duplicate()
	hollow.append_array(["RavenSpire", "SaltSpire", "CrownSpire"])
	for id in hollow + ["WatchDesk"]:
		_check(fort.actor(id).prepare(), "Preparation failed for " + id)
	await _idle()
	for id in hollow:
		_empty_core(id)
	for id in TOWERS:
		var wall := fort.actor(id)
		var dir := Vector3.RIGHT if id in ["Watch", "Crown"] else Vector3(1, 0, 1).normalized()
		var eye := Vector3.UP * 1.55
		_check(_target(wall, eye + dir * 4., eye + dir * 2.2).is_empty(), "Blocked door in " + id)
		var window := -dir
		_check(_target(wall, eye + window * 2.35, eye + window * 3.65).is_empty(), "Blocked window in " + id)
		_check(_target(wall, window * 2.5 + Vector3.UP * .58, window * 3.6 + Vector3.UP * .58) == id,
			"Missing stone below window in " + id)
	var desk := fort.actor("WatchDesk")
	_check(_target(desk, Vector3(-.4, .35, -.55), Vector3(-.4, .35, .55)).is_empty(), "Desk has no knee space")
	# Stay inside a triangle. Godot Physics can miss the shared diagonal.
	var top := Vector3(.11, .87, 0)
	_check(_target(desk, top + Vector3.UP, top - Vector3.UP * .4) == "WatchDesk", "Missing desk top")
	_check(desk.stroke(0, desk.to_global(top), Vector3.ONE * .36), "Desk cut refused")
	await _idle()
	var raven := fort.actor("Raven")
	var at := Vector3(0, 1.5, -3.1)
	_check(raven.stroke(0, raven.to_global(at), Vector3.ONE * 1.45), "Masonry cut refused")
	await _idle()
	var saved: Dictionary = JSON.parse_string(JSON.stringify(fort.snapshot()))
	_check(saved.get("layout") == District.Structure.CURRENT_LAYOUT and saved.objects.has("WatchDesk") and saved.objects.has("Raven"),
		"Missing tower or furniture damage")
	_check(fort.restore(saved), "Restore refused")
	await _idle()
	desk = fort.actor("WatchDesk")
	raven = fort.actor("Raven")
	_check(_target(desk, top + Vector3.UP, top - Vector3.UP * .4).is_empty(), "Desk damage filled on reload")
	_check(_target(raven, at + Vector3.FORWARD, at + Vector3.BACK).is_empty(), "Breach filled on reload")
	_check(_target(raven, at + Vector3(0, 1.7, -1), at + Vector3(0, 1.7, 1.5)) == "Raven",
		"Missing masonry above breach")
	print("TOWER INTERIORS ", "FAIL" if failed else "PASS")
	fort.queue_free()
	await process_frame
	quit(int(failed))
