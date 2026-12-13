extends SceneTree
## Leave a connected neck on the bridge, repair it, then repeat without repair.
const District = preload("res://fortress/district.gd")
var district := District.new()
var failed := false


func _initialize() -> void:
	_run.call_deferred()


func _check(ok: bool, label: String) -> void:
	if not ok:
		failed = true
		push_error(label)


func _idle() -> void:
	while district.is_busy():
		await process_frame


func _weaken(pier) -> void:
	var box: AABB = pier.source_mesh.get_aabb()
	var extent := box.size * 0.5
	extent.y = 0.22
	for offset in [Vector3(0.32, 0, 0), Vector3(0, 0, 0.32)]:
		_check(pier.stroke(0, pier.to_global(box.get_center() + offset), extent, 1), "Cut rejected")
	while pier.is_busy() or district.stats().queued:
		await process_frame
	await process_frame
	_check(district.stats().overloaded == 1 and not district.debris.active_count(),
		"Expected a connected, overloaded pier before the failure delay")


func _run() -> void:
	create_timer(30).timeout.connect(func(): quit(2))
	var field := VoxelGeneratorFjord.new()
	field.seed = 731
	root.add_child(district)
	district.setup(field, {})
	await _idle()
	var pier := district.actor("Pier1")
	await _weaken(pier)
	_check(pier.stroke(2, pier.global_position, Vector3.ONE * 12), "Repair rejected")
	await _idle()
	_check(pier.solid_count() == pier.initial_solid_count and district.stats().crushed == 0,
		"Repair should cancel the pending failure")
	await _weaken(pier)
	var before := pier.solid_count()
	var tick := Engine.get_physics_frames()
	await _idle()
	var elapsed := Engine.get_physics_frames() - tick
	_check(elapsed > 2 and district.stats().crushed == 1 and pier.solid_count() < before,
		"Overloaded support failed to crumble progressively")
	var samples := pier.solid_count()
	for body in district.debris.get_children():
		if district.debris.owns(body) and body.source_id == "Pier1":
			samples += body.volume.solid_count()
	_check(samples == before, "Crushed support lost material")
	_check(district.actor("Capital1").solid_count() == 0, "Dependent capital stayed attached")
	_check(not district.stats().failed and not district.stats().overloaded, "Load jobs did not settle")
	if not failed:
		print("LOAD PASS ", elapsed, " ticks after weakening, ", samples, " surviving samples")
	quit(int(failed))
