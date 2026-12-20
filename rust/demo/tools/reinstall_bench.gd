extends SceneTree
## Fixed work for the owner thread. Recut the same moving plinth in
## model space so solver timing cannot change the edit count or geometry.
const Body = preload("res://addons/rivenfjord/debris_body.gd")
const Citadel = preload("res://fortress/citadel.gd")
const Metrics = preload("res://tools/coast_bench_metrics.gd")
const CUTS := 24
const BUDGET := 128
const DENSITY := 1600.0
const BIAS := 0.005


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	var generator := VoxelGeneratorFjord.new()
	generator.seed = 731
	var castle := Citadel.new()
	root.add_child(castle)
	castle.setup(generator)
	var mesh: Mesh = castle.get_node("RavenBase").mesh
	var base := RivenVolume.new()
	if not base.prepare(mesh, Vector3.ONE, 0.25, 2, true, false) or not base.rebuild(false, 0, 1, 1, []):
		push_error(base.error_message())
		quit(1)
		return
	var parts := base.take_fragments()
	if parts.size() != 1 or base.solid_count() != 0:
		push_error("Expected a complete plinth release")
		quit(1)
		return
	var body := Body.new()
	root.add_child(body)
	var shapes := {}
	var field: RivenVolume = parts[0]
	body.install(field, field.solid_count(), BUDGET, DENSITY, shapes, false, 1, BIAS)
	body.freeze = false
	body.linear_velocity = Vector3.RIGHT
	var start := body.global_position
	var times := PackedFloat32Array()
	var preparation := PackedFloat32Array()
	var counts := []
	for i in CUTS:
		await physics_frame
		await process_frame
		var cut := Vector3.RIGHT.rotated(Vector3.UP, TAU * (i % 12) / 12) * 3.4
		cut.y = 1.0 if i < 12 else -1.0
		var branch := field.fork_edit()
		if not branch or branch.edit(0, 0, cut, Vector3.ONE * 0.72, Vector3.ZERO, 1, null) <= 0:
			push_error("Missed cut %d" % i)
			quit(1)
			return
		var begin := Time.get_ticks_usec()
		if not branch.stage_publication(false, BUDGET, 1, DENSITY, 0.08) \
				or not branch.rebuild(false, 64, 0, 1, []) or not branch.take_fragments().is_empty():
			push_error("Moving rebuild failed at %d" % i)
			quit(1)
			return
		preparation.append((Time.get_ticks_usec() - begin) * 0.001)
		begin = Time.get_ticks_usec()
		body.install(branch, branch.solid_count(), BUDGET, DENSITY, shapes, false, 1, BIAS)
		times.append((Time.get_ticks_usec() - begin) * 0.001)
		field = branch
		var actual := 0
		for owner in body.get_shape_owners():
			actual += body.shape_owner_get_shape_count(owner)
		var layout := field.mass_boxes(BUDGET, false, 1, DENSITY, minf(0.08, field.actual_pitch() * 0.32))
		if actual != layout.boxes.size() or field.tiles_left() or body.snapshot().delta != Marshalls.raw_to_base64(field.delta()):
			push_error("Geometry or archive mismatch at %d" % i)
			quit(1)
			return
		counts.append([field.solid_count(), actual])
	if body.global_position.distance_squared_to(start) < 0.0001:
		push_error("Body did not move")
		quit(1)
		return
	print("REINSTALL ", JSON.stringify({"cuts": CUTS, "sample_and_shape_counts": counts,
		"prepare_ms": Metrics.quantiles(preparation), "install_ms": Metrics.quantiles(times),
		"backend": root.world_3d.direct_space_state.get_class()}))
	body.free()
	castle.free()
	quit(0)
