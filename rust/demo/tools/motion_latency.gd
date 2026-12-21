extends SceneTree
## Rendered, wall-clock latency. No movie writer or fixed timestep.
## From rust/ use --path demo --resolution 1920x1080 --max-fps 60
## --script res://tools/motion_latency.gd. Each process uses a fresh save.
const World = preload("res://world.tscn")
const ROOT := "RavenBase"
const LIMIT := 30_000_000
var world
var fort
var started := 0
var released := 0
var frame := 0
var failed := false
var snap := false


func _initialize() -> void:
	_run.call_deferred()


func _place() -> void:
	var target := Vector3(-68, 29, -66)
	var arm := Vector3(-10, 4, -23).rotated(Vector3.UP, frame * .004)
	world.explorer.place(target + arm, target - Vector3.UP * (0. if snap and frame < 0 else 8.))


func _published() -> void:
	released = Time.get_ticks_usec() - started


func _sample() -> Dictionary:
	var phases := {}
	var installed := 0
	var tiles := 0
	for id in fort._pending:
		var actor = fort.actor(id)
		var phase: String = actor.Phase.keys()[actor._phase]
		phases[phase] = phases.get(phase, 0) + 1
		if actor.field_ready():
			tiles += actor.volume.tiles_left()
		var batch = actor.reservation()
		if batch and batch.ready():
			installed += 1
	return {"phases":phases, "tiles":tiles, "installed":installed, "waiting":fort._falling.size(),
		"planned":fort._planned, "ready":fort._groups_ready}


func _movement(visual: bool) -> bool:
	for member in fort.debris.members():
		var source = fort.actor(member.source_id)
		var node: Node3D = member._model if visual and member._model else member
		if node.is_visible_in_tree() and node.to_global(member.center_of_mass).distance_squared_to(
				source.to_global(member.center_of_mass)) > .000001:
			return true
	return false


func _trial(trial: int) -> bool:
	var deadline := Time.get_ticks_usec() + LIMIT
	if trial > 0:
		fort.reset()
	while fort.is_busy() and Time.get_ticks_usec() < deadline:
		await process_frame
	if fort.is_busy() or fort.debris.active_count():
		return false
	# Same run-up and flight in all trials, including the first one.
	var aiming := 0
	var lead_frames := []
	var last := 0
	var pins := 0
	for i in range(-60, 0):
		frame = i
		_place()
		await RenderingServer.frame_post_draw
		var now := Time.get_ticks_usec()
		if last:
			lead_frames.append(now - last)
		last = now
		pins = maxi(pins, fort._collision_viewers.size())
		await process_frame
		if fort.owner_of(world.hit.get("collider")) == fort.actor(ROOT):
			aiming += 1
	lead_frames.sort()
	print("APPROACH ", aiming, " frames aimed, ", lead_frames[-1], " us worst")
	if (snap and aiming > 0) or (not snap and aiming < 10):
		return false
	var actor = fort.actor(ROOT)
	actor.changed.connect(_published, CONNECT_ONE_SHOT)
	var samples := []
	var times := []
	var physical := 0
	var visual := 0
	var flight := 0.
	var eye: Vector3 = world.explorer.camera.global_position
	var previous := last
	released = 0
	frame = 0
	while Time.get_ticks_usec() < deadline:
		_place()
		if not frame:
			started = Time.get_ticks_usec()
			if not fort.break_support(ROOT):
				return false
		await RenderingServer.frame_post_draw
		var now := Time.get_ticks_usec()
		var position: Vector3 = world.explorer.camera.global_position
		var distance := eye.distance_to(position)
		if distance < .01:
			return false
		flight += distance
		eye = position
		times.append(now - previous)
		previous = now
		if not visual or not physical:
			var sample := _sample()
			sample.us = now - started
			samples.append(sample)
			if not physical and _movement(false):
				physical = now - started
			if not visual and _movement(true):
				visual = now - started
		frame += 1
		await process_frame
		if visual and physical and frame >= 60 and not fort.is_busy():
			break
	if not visual or not physical or not released or fort.is_busy():
		return false
	var stats: Dictionary = fort.stats()
	var save: Dictionary = fort.snapshot()
	if save.is_empty() or stats.failed or stats.handoff.max_skew or stats.handoff.rejected or stats.debris.evictions:
		return false
	var ledger := []
	for record in save.bodies:
		ledger.append(record.source_id + "/" + record.delta.sha256_text())
	for id in save.objects:
		ledger.append("parent/" + id + "/" + save.objects[id].delta.sha256_text())
	ledger.sort()
	times.sort()
	print("LATENCY ", JSON.stringify({"trial":trial, "approach_max_us":lead_frames[-1],
		"approach_p95_us":lead_frames[ceili(.95 * lead_frames.size()) - 1], "pins":pins,
		"aimed_frames":aiming, "snap":snap, "release_us":released, "motion_us":physical,
		"draw_us":visual, "trace":samples, "cache_hit":actor.stats().get("cache_hit", false),
		"frames":frame, "flight_m":flight, "p95_us":times[ceili(.95 * times.size()) - 1],
		"max_us":times[-1], "over25":times.filter(func(t): return t > 25000).size(),
		"bodies":save.bodies.size(), "ledger":JSON.stringify(ledger).sha256_text()}))
	return save.bodies.size() == 12 and actor.solid_count() < actor.initial_solid_count \
		and fort.actor("RavenSpire").solid_count() == 0 and actor.stats().cache_hit == (trial > 0)


func _run() -> void:
	if DisplayServer.get_name() == "headless" or Engine.max_fps != 60:
		quit(2)
		return
	snap = OS.get_cmdline_user_args().has("--snap")
	world = World.instantiate()
	world.set_meta("test_controls", true)
	world.args = PackedStringArray(["--profile=high"])
	root.add_child(world)
	world.demo_mode = "probe"
	fort = world.fortress
	var deadline := Time.get_ticks_usec() + LIMIT
	while not world.playing and Time.get_ticks_usec() < deadline:
		await process_frame
	world.hud.menu = false
	world.hud.visible = false
	world.hud.hud_hidden = true
	print("MOTION HOST ", root.size, " ", root.world_3d.direct_space_state.get_class(), " ", VoxelEngine.get_version_git_hash())
	for trial in 4:
		if not world.playing or not await _trial(trial):
			failed = true
			push_error("Motion trial failed: " + str(trial))
			break
	world.stop(int(failed))
