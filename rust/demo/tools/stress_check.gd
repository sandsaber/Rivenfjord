extends SceneTree
## An asymmetric cut must stand under axial compression alone and fail
## under the eccentric load. Exercise a repair and a save before release.
const District = preload("res://fortress/district.gd")
const EXERCISE := ["RavenBase", "BeaconBase"]
var district := District.new()
var failed := false


func _initialize() -> void:
	_run.call_deferred()


func _check(condition: bool, message: String) -> void:
	if not condition:
		failed = true
		push_error(message)


func _settle() -> void:
	while district.is_busy():
		await process_frame
		OS.delay_msec(1)


func _notch(id: String) -> void:
	var actor := district.actor(id)
	var bounds := actor.source_mesh.get_aabb()
	var half := bounds.size * .5
	var at := bounds.get_center()
	at.y = bounds.end.y - 2.625
	at.z -= half.z * (.88 if id == "RavenBase" else .67)
	half.y = .875
	_check(actor.stroke(0, actor.to_global(at), half, 1), "Partial cut rejected")


func _run() -> void:
	create_timer(60).timeout.connect(func(): quit(2))
	for arg in OS.get_cmdline_user_args():
		if arg.begins_with("--workers="):
			VoxelEngine.set_thread_count(arg.get_slice("=", 1).to_int())
	var generator := VoxelGeneratorFjord.new()
	generator.seed = 731
	root.add_child(district)
	district.setup(generator, {})
	await _settle()
	var pristine := district.snapshot()
	for tick in 90:
		await physics_frame
	_check(district.debris.active_count() == 0 and not district.is_busy(), "Failure at rest")
	var invalid := pristine.duplicate(true)
	invalid.fracture_version = 2
	_check(not district.restore(invalid), "Accepted an unknown fracture version")
	invalid = pristine.duplicate(true)
	invalid.fracture_seed = 1.5
	_check(not district.restore(invalid), "Accepted a fractional seed")
	_notch("RavenBase")
	while not district.stats().overloaded:
		await process_frame
		OS.delay_msec(1)
	var first: Dictionary = district._ratios["RavenBase"]
	_check(first.compression < 1 and first.ratio > 1 and first.moment_nm > 0, "Missing eccentric demand")
	var actor := district.actor("RavenBase")
	_check(actor.stroke(2, actor.global_position, Vector3.ONE * 16.0), "Repair rejected")
	await _settle()
	_check(actor.volume.matches_source() and not district.stats().crushed and not district.debris.active_count(),
		"Repair left a pending fault")
	var seed: int = actor.pattern_seed
	var saved: Dictionary = JSON.parse_string(JSON.stringify(district.snapshot()))
	_check(district.restore(saved), "Snapshot refused")
	await _settle()
	_check(district.actor("RavenBase").pattern_seed == seed, "Seed changed on restore")
	# Competing loads mature in physical time, independently of worker order.
	for id in EXERCISE:
		_notch(id)
	var order := []
	var surviving := {}
	while district.is_busy():
		await process_frame
		OS.delay_msec(1)
		var status := district.stats()
		if surviving.is_empty() and status.overloaded == EXERCISE.size() and not status.crushed:
			for id in EXERCISE:
				surviving[id] = district.actor(id).solid_count()
		if status.crushed > order.size():
			order.append(status.last_failure.source)
	_check(order == EXERCISE, "Unexpected failure order " + str(order))
	var records := {}
	for id in EXERCISE:
		var parent := district.actor(id)
		var total := parent.solid_count()
		var volumes := []
		for member in district.debris.members():
			if member.source_id == id:
				total += member.volume.solid_count()
				volumes.append(member.volume.delta().hex_encode().hash())
		_check(total == surviving.get(id, -1) and total < parent.initial_solid_count and not volumes.is_empty(),
			"Sample ledger mismatch for " + id)
		records[id] = [total, volumes]
	_check(not district.stats().failed and district.stats().handoff.max_skew == 0, "Invalid handoff")
	if not failed:
		print("STRESS PASS ", order, " ", records)
	quit(int(failed))
