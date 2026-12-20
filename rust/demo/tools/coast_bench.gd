extends Node
## Opt-in workloads for the live demo. A headless invocation can exercise the
## workload but always fails the rendering checks and cannot produce a pass.
## A frame cap (--fps-cap=N) measures latency at the rate of a display; the
## frame rate itself then says nothing about the machine.

const Metrics = preload("res://tools/coast_bench_metrics.gd")
const Archive = preload("res://archive.gd")
const Actor = preload("res://addons/rivenfjord/fracture.gd")
const SCENARIOS := ["explore", "stream", "voxelize", "edit", "collapse", "debris", "debris5", "save", "endurance"]
const FIXED_HITS := 5
const SUPPORTS := ["RavenBase", "BeaconBase", "SaltBase", "CrownBase", "WatchBase",
	"NorthFoot0", "NorthFoot1", "Pier1", "Pier2", "EastFoot0"]
const WALL := Vector3(-51.75, 31.25, -66)
const LOOKOUT := Vector3(-52, 31.5, -76)
const MODEL := Vector3(-56, 46, -70)
const TOUR := [
	[Vector3(11, 24, 20), Vector3(2, 12, -30)],
	[Vector3(7, 9, -23), Vector3(-45, 28, -57)],
	[Vector3(-26, 13, -72), Vector3(-44, 32, -60)],
	[Vector3(-42, 44, -96), Vector3(-60, 29, -59)],
	[Vector3(-84, 36, -77), Vector3(-74, 26, -60)],
	[Vector3(-94, 30, -60), Vector3(-66, 31, -60)],
	[Vector3(-61, 30, -60), Vector3(-56, 30, -52)],
	[Vector3(-53, 61, -58), Vector3(-50, 23, -38)],
	[Vector3(18, 78, -74), Vector3(-25, 16, -12)],
]
const REPAIR := 2

var world
var _meter := Metrics.new()
var _scenario := "explore"
var _mode := 0
var _seconds := 30.0
var _warmup := 2.0
var _cap := 0
var _cap_text := ""
## The VSync mode the viewport settled on after the request of the run.
var _vsync := DisplayServer.VSYNC_DISABLED
var _log_report := false
var _boot_ms := 0.0
var _ready_us := 0
var _done := false
var _phase := ""
var _error := ""
var _distance := 0.0
var _previous_eye := Vector3.ZERO
var _next_action := 0.0
var _log := {"cuts": 0, "repairs": 0, "models": 0, "cache_hits": 0, "cache_misses": 0,
	"support_cuts": 0, "waves": 0, "peak_collapsed": 0, "peak_bodies": 0, "peak_moving": 0,
	"debris_hits": 0, "loads": 0, "saves": 0}
var _timings := {}
var _request_us := 0
var _changed_us := 0
var _sent_frame := 0
## The update after the publication was observed: the cut is on screen.
var _seen := false
var _op := 0
var _pending
var _model: TorusMesh
var _mount: Node3D
var _stage := "idle"
var _last_count := 0
var _serial := 0
var _stage_us := 0
var _wave_start := -1.0
var _released_at := -1.0
var _last_release_at := -1.0
var _activated := 0
var _moved := false
var _edit_member: Object
var _member_start := 0
var _motion_frames := PackedFloat32Array()
const OBSERVE_SECONDS := 3.0
var _support := 0
var _busy_since := -1.0
var _busy_total := 0.0
var _scan_at := 0.0
var _lap_start := {}


func begin(scene, elapsed: float) -> void:
	world = scene
	_boot_ms = elapsed
	var card := ""
	for arg: String in world.args:
		if arg.begins_with("--scenario="):
			_scenario = arg.trim_prefix("--scenario=")
		elif arg.begins_with("--seconds="):
			_seconds = arg.trim_prefix("--seconds=").to_float()
		elif arg.begins_with("--warmup="):
			_warmup = arg.trim_prefix("--warmup=").to_float()
		elif arg.begins_with("--fps-cap="):
			_cap_text = arg.trim_prefix("--fps-cap=")
		elif arg.begins_with("--gpu-card="):
			card = arg.trim_prefix("--gpu-card=")
		elif arg.begins_with("--mode="):
			_mode = ["smooth", "blocky"].find(arg.trim_prefix("--mode="))
		elif arg == "--log-report":
			_log_report = true
	# A cap written any other way than as a whole number is not no cap.
	var cap_valid: bool = _cap_text.is_empty() \
			or (_cap_text.is_valid_int() and int(_cap_text) >= 0 and int(_cap_text) <= 1000)
	if _scenario not in SCENARIOS or _mode < 0 or not is_finite(_seconds) or not is_finite(_warmup) \
			or _seconds < 3 or _seconds > 7200 or _warmup < 1 or _warmup > 60 or not cap_valid:
		_abort("Invalid scenario, mode, duration (3..7200), warm-up (1..60) or frame cap (0..1000)")
		return
	_cap = 0 if _cap_text.is_empty() else int(_cap_text)
	if world.demo_mode != "--coast-bench" or not world.archive.directory.begins_with("user://test-") \
			or world.archive.serial != 0:
		_abort("Expected an isolated empty test save")
		return
	Engine.max_fps = _cap
	# A platform may refuse: what the viewport settles on is read when it has drawn.
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED)
	_meter.configure(get_viewport(), card)
	_meter.calibrate(world)
	if _scenario == "voxelize":
		_model = TorusMesh.new()
		_model.inner_radius = 2.1
		_model.outer_radius = 4.1
		_model.rings = 96
		_model.ring_segments = 48
		var metal := StandardMaterial3D.new()
		metal.albedo_color = Color("cf793c")
		metal.metallic = .47
		metal.roughness = .36
		_model.material = metal
		_log.model_triangles = _model.get_faces().size() / 3.0
	_move(0.0)
	_ready_us = Time.get_ticks_usec() + roundi(_warmup * 1000000)
	print("COAST BEGIN ", _scenario, " mode=", _mode, " duration=", _seconds, " warmup=", _warmup,
			" cap=", _cap if _cap else "none")


func _abort(reason: String) -> void:
	_done = true
	push_error("COAST FAIL " + reason)
	world.stop(1)


func _fail(reason: String) -> void:
	if _error.is_empty():
		_error = reason


func _move(t: float) -> void:
	var eye := LOOKOUT
	var focus := WALL
	_phase = _scenario
	if _scenario == "explore":
		var u := t / 4.0
		var i := floori(u) % TOUR.size()
		var a: Array = TOUR[i]
		var b: Array = TOUR[(i + 1) % TOUR.size()]
		eye = a[0].lerp(b[0], u - floorf(u))
		focus = a[1].lerp(b[1], u - floorf(u))
	elif _scenario == "stream":
		var angle := t * .12
		eye = Vector3(sin(angle) * 1000, 106 + sin(3 * angle) * 14, (cos(angle) - 1) * 1000)
		focus = eye + Vector3(60 * cos(angle), -52, -60 * sin(angle))
	elif _scenario == "endurance":
		# Begin each 30 s loop at the wall. Climb and return along the
		# same 320 m radius circuit, crossing the fortress streaming boundary.
		var local := fmod(t, 30.0)
		_phase = "edit" if local < 6 else "stream"
		if local >= 6:
			var u := (local - 6) / 24
			var angle := u * TAU
			eye += Vector3(-320 * sin(angle), 92 * sin(PI * u), 320 * (cos(angle) - 1))
			var heading := Vector3(-48 * cos(angle), -50, -48 * sin(angle))
			focus = eye + (WALL - LOOKOUT).lerp(heading, smoothstep(0, .08, minf(u, 1 - u)))
	elif _scenario in ["collapse", "debris", "debris5"]:
		eye = Vector3(-49, 37, -96)
		focus = Vector3(-64, 29, -56)
	elif _scenario == "voxelize":
		eye = MODEL + Vector3(0, 2, -11)
		focus = MODEL
	if not _previous_eye.is_zero_approx():
		_distance += eye.distance_to(_previous_eye)
	_previous_eye = eye
	world.explorer.place(eye, focus)


func advance(_delta: float) -> void:
	if _done:
		return
	var now := Time.get_ticks_usec()
	if now < _ready_us:
		return
	if not _meter.begin_us:
		# The viewport has drawn by now, so the VSync it settled on is the one
		# the measurement runs with.
		_vsync = DisplayServer.window_get_vsync_mode()
		_meter.begin(world, now)
	else:
		_meter.frame(world, now, _phase)
	var t := (now - _meter.begin_us) * .000001
	var draining := t >= _seconds
	if _scenario == "endurance":
		_check_lap(floori(t / 30.0))
	if not draining:
		_move(t)
	if _request_us:
		_check_stroke(now)
	if not _error.is_empty():
		_finish()
		return
	match _scenario:
		"edit", "endurance":
			if not draining and _phase == "edit" and not _request_us and t >= _next_action:
				_edit(_log.cuts > _log.repairs)
				_next_action = t + .05
		"voxelize":
			if not draining and not _request_us:
				_voxelize()
		"collapse", "debris", "debris5":
			_collapse(t, draining)
		"save":
			_save(t, draining)
	if draining:
		var settled: bool = not _request_us and _stage == "idle" and not world.ticket
		if settled and not world.fortress.is_busy():
			_finish()
			return
		_phase = "drain"
		if t > _seconds + 30:
			_fail("Timed out draining " + _stage)
			_finish()


func _check_lap(lap: int) -> void:
	if _lap_start.get("index", -1) == lap:
		return
	var terrain: Dictionary = world.terrain.get_statistics()
	if not _lap_start.is_empty():
		# Totals from a successful first flight must not hide a frozen viewer.
		if lap != _lap_start.index + 1 or terrain.blocks_loaded <= _lap_start.loads \
				or terrain.blocks_unloaded <= _lap_start.unloads or terrain.meshes_built <= _lap_start.meshes:
			_fail("Terrain paging stalled on endurance circuit %d" % lap)
		if _log.cuts <= _lap_start.cuts or _log.repairs <= _lap_start.repairs:
			_fail("Missing edit or repair on endurance circuit %d" % lap)
	_log.completed_circuits = lap
	_lap_start = {"index":lap, "loads":terrain.blocks_loaded, "unloads":terrain.blocks_unloaded,
		"meshes":terrain.meshes_built, "cuts":_log.cuts, "repairs":_log.repairs}


func _observe(name_key: String, microseconds: int) -> void:
	if not _timings.has(name_key):
		_timings[name_key] = PackedFloat32Array()
	_timings[name_key].append(microseconds * .001)


func _edit(repair: bool) -> void:
	var actor = world.fortress.actor("NorthWall1")
	if not is_instance_valid(actor):
		if _scenario != "endurance":
			_fail("No NorthWall1 after warm-up")
		return
	if not actor.is_busy():
		_stroke(actor, REPAIR if repair else 0, WALL, 1.68)


func _stroke(actor, op: int, center: Vector3, radius: float) -> void:
	if actor.mode != _mode and not actor.switch_mode(_mode):
		_fail("Could not switch mesher")
		return
	_op = op
	_pending = actor
	_request_us = Time.get_ticks_usec()
	_changed_us = 0
	_sent_frame = 0
	_seen = false
	actor.changed.connect(_published, CONNECT_ONE_SHOT)
	if not actor.failed.is_connected(_fail):
		actor.failed.connect(_fail)
	if not actor.stroke(op, center, Vector3.ONE * radius):
		_fail("Brush rejected")


func _published() -> void:
	if DisplayServer.get_name() != "headless":
		RenderingServer.frame_post_draw.connect(_drawn.bind(_request_us), CONNECT_ONE_SHOT)
	_changed_us = Time.get_ticks_usec()
	_sent_frame = Engine.get_process_frames()


func _drawn(request: int) -> void:
	if not _done and request > 0:
		_observe("edit_to_first_draw", Time.get_ticks_usec() - request)


func _check_stroke(now: int) -> void:
	if now - _request_us > 15000000 or not is_instance_valid(_pending):
		_fail("Stroke did not reach a visible mesh and collider")
		return
	if not _changed_us or Engine.get_process_frames() <= _sent_frame:
		return
	var actor = _pending
	if not _seen:
		# The first update after the publication: the cut is on screen. A
		# stroke shows its tiles before their colliders are built, so this
		# does not wait for the actor to be at rest.
		_seen = true
		_observe("edit_to_next_frame", now - _request_us)
		if _scenario == "voxelize":
			# A prepared model is what a game has at load; keep its latency apart.
			var prepared: bool = actor.stats().cache_hit
			_observe("cached_next_frame" if prepared else "uncached_next_frame", now - _request_us)
	if actor.is_busy():
		# The colliders a stroke deferred are still being built.
		return
	# The actor is at rest: the cut has its mesh and its collider.
	_observe("edit_to_collider", now - _request_us)
	var count: int = actor.solid_count()
	if count <= 0 or (_op == 0 and count >= actor.initial_solid_count) \
			or (_op == REPAIR and count != actor.initial_solid_count):
		_fail("Unexpected solid count after publication: %d / %d" % [count, actor.initial_solid_count])
		return
	_last_count = count
	var stats: Dictionary = actor.stats()
	for key in ["field", "last_tile", "collision"]:
		var stamp: int = stats.get(key + "_at_us", 0)
		if stamp >= _request_us:
			_observe("edit_to_" + key, stamp - _request_us)
	_observe("edit_to_publish", _changed_us - _request_us)
	_observe("mesh_dispatch_wait", stats.mesh_wait_us)
	_observe("mesh_execution", stats.mesh_us - stats.mesh_wait_us)
	for key in ["mesh", "apply", "collider", "effects"]:
		_observe(key, stats[key + "_us"])
	if _scenario == "voxelize":
		_log.models += 1
		_observe("prepare_dispatch_wait", stats.prepare_wait_us)
		_observe("prepare_execution", stats.prepare_us - stats.prepare_wait_us)
		if stats.cache_hit:
			_log.cache_hits += 1
			_observe("cached_prepare", stats.prepare_us)
		else:
			_log.cache_misses += 1
			_observe("uncached_prepare", stats.prepare_us)
	if _op == REPAIR:
		_log.repairs += 1
	else:
		_log.cuts += 1
	_pending = null
	_request_us = 0


func _voxelize() -> void:
	if _mount:
		_mount.queue_free()
	_mount = Node3D.new()
	add_child(_mount)
	var source := MeshInstance3D.new()
	source.mesh = _model
	source.position = MODEL
	source.rotation.x = PI * .5
	# Each pair shares identical geometry and scale. The following pair starts
	# a distinct bake, so the template cache cannot turn this into a hit-only run.
	source.scale.x = .89 + .22 * fmod(floorf(_log.models * .5) * .61803398875, 1.0)
	_mount.add_child(source)
	var actor := Actor.new()
	actor.pitch = .12
	actor.material_id = 5
	actor.mode = _mode
	actor.support_faces = -1
	_mount.add_child(actor)
	if not actor.setup(source):
		_fail("Could not attach the runtime model")
		return
	_stroke(actor, 0, source.to_global(Vector3(3.1, 0, 0)), 1.35)


func _collapse(t: float, draining: bool) -> void:
	var fixed := _scenario == "debris5"
	var staggered := fixed or _scenario == "debris"
	if _member_start and (not is_instance_valid(_edit_member) or not _edit_member.pending):
		_observe("debris_edit_to_next_frame", Time.get_ticks_usec() - _member_start)
		_member_start = 0
		_edit_member = null
	var fort = world.fortress
	if _stage in ["falling", "settling", "last_wave"] and fort.debris.active_count() > 0:
		if _released_at < 0:
			_released_at = t
			_observe("first_release", roundi((t - _wave_start) * 1000000))
		var activated: int = fort.published_fragments()
		if activated > _activated:
			_activated = activated
			_last_release_at = t
		# Installation and movement are distinct. Compare the same
		# occupied centre in the original and the simulated model pose.
		if not _moved:
			for member in fort.debris.members():
				var source = fort.actor(member.source_id)
				if source and member.to_global(member.center_of_mass).distance_squared_to(
						source.to_global(member.center_of_mass)) > 0.000001:
					_moved = true
					_observe("first_motion", roundi((t - _wave_start) * 1000000))
					break
		if not _meter.frames.is_empty():
			_motion_frames.append(_meter.frames[-1])
	if t >= _scan_at:
		_scan_at = t + .1
		var stats: Dictionary = fort.stats()
		_log.peak_collapsed = maxi(_log.peak_collapsed, stats.collapsed)
		if stats.failed:
			_fail("Structural job failed")
			return
		# A quick handoff can finish between two scans. Exercise a real
		# debris edit even when the first body is observed after drain.
		var attempt: bool = _stage == "falling" or (_stage == "settling" and _log.debris_hits == 0)
		var damage: bool = staggered and attempt and (not draining or _log.debris_hits == 0)
		if fixed:
			# One wave with exactly five accepted, sequential edits. Do
			# not stop issuing the outstanding edits when drain begins.
			damage = _stage in ["falling", "settling"] and _log.debris_hits < FIXED_HITS and not _member_start
		_track_bodies(fort.debris, damage)
	if _stage == "reset":
		_phase = _stage
		if not fort.is_busy():
			_stage = "idle"
		return
	if _stage == "idle":
		if draining or fort.is_busy():
			return
		_wave_start = t
		_released_at = -1.0
		_last_release_at = -1.0
		_activated = 0
		_moved = false
		_support = 0
		_busy_since = -1.0
		_busy_total = 0.0
		_stage = "falling"
	_phase = "impact" if t - _wave_start < 1.0 else "falling"
	while _support < SUPPORTS.size():
		if staggered and t - _wave_start < .14 * _support:
			return
		var id: String = SUPPORTS[_support]
		var actor = fort.actor(id)
		if not is_instance_valid(actor):
			_fail("Failed to cut structural support " + id)
			return
		# A fragment of an earlier cut can have this support rebuilding an
		# impact when its turn comes. A busy actor is the workload: the cut
		# waits for it, but not for more than two seconds in all.
		if actor.is_busy():
			if _busy_since < 0.0:
				_busy_since = t
			else:
				_busy_total += t - _busy_since
				_busy_since = t
				if _busy_total > 2.0:
					_fail("Structural support %s stayed busy" % id)
			return
		_busy_since = -1.0
		if not actor.switch_mode(_mode) or not fort.break_support(id):
			_fail("Failed to cut structural support " + id)
			return
		_busy_total = 0.0
		_log.support_cuts += 1
		_support += 1
	if _stage == "falling" and not fort.is_busy():
		if int(fort.stats().collapsed) < 1 or fort.debris.active_count() < 1:
			_fail("No structural detachment after support cuts")
			return
		_observe("collapse_to_idle", roundi((t - _wave_start) * 1000000))
		_log.waves += 1
		_stage = "settling"
	if _stage == "settling" and not fort.is_busy():
		# A slow publication can already have used up the entire wave.
		# Observe moving bodies on screen even after nominal measurement ends.
		var until := maxf(_wave_start + (5.0 if staggered else 3.0), _last_release_at + OBSERVE_SECONDS)
		if fixed and (_log.debris_hits < FIXED_HITS or _member_start):
			return
		if _released_at >= 0 and t >= until:
			_observe("last_release", roundi((_last_release_at - _wave_start) * 1000000))
			_stage = "idle"
			if not fixed and not draining and _seconds - t > (2.0 if staggered else 1.0):
				_phase = "reset"
				_stage = "reset"
				fort.reset()
			else:
				_stage = "idle" if draining else "last_wave"
		elif _phase != "impact":
			_phase = "settling"
	if _stage == "last_wave":
		_phase = "settling"
		if draining:
			_stage = "idle"


func _track_bodies(debris, damage: bool) -> void:
	_log.peak_bodies = maxi(_log.peak_bodies, debris.active_count())
	var moving := 0
	var attempts := 0
	for body in debris.members():
		if debris.physical_body(body).sleeping:
			continue
		if debris.member_velocity(body).length_squared() > .01:
			moving += 1
		if damage and attempts < 6:
			attempts += 1
			var center: Vector3 = body.to_global(body.center_of_mass)
			var contact: Dictionary = world.explorer.cast(center + Vector3.UP * 5, Vector3.DOWN, 10, 8)
			var hit = debris.member_at_contact(contact)
			var started := Time.get_ticks_usec()
			if hit and debris.sculpt(contact, .72, false):
				if _scenario == "debris5":
					_edit_member = hit
					_member_start = started
				_log.debris_hits += 1
				damage = false
	_log.peak_moving = maxi(_log.peak_moving, moving)


func _save(t: float, draining: bool) -> void:
	var fort = world.fortress
	_phase = _stage
	match _stage:
		"idle":
			if not draining and t >= _next_action and not fort.is_busy():
				_edit(false)
				if _request_us:
					_stage = "cut"
		"cut":
			if not _request_us and not world.ticket and not fort.is_busy():
				_serial = world.archive.serial
				_stage_us = Time.get_ticks_usec()
				world.save_world(false)
				_stage = "write"
		"write":
			# world.poll_save() runs before advance on every frame.
			if world.save_failed:
				_fail("Saving failed")
			elif not world.ticket and world.archive.serial > _serial:
				_observe("save", Time.get_ticks_usec() - _stage_us)
				_log.saves += 1
				fort.reset()
				_stage = "clear"
		"clear":
			if not fort.is_busy():
				_stage_us = Time.get_ticks_usec()
				var disk := Archive.new()
				disk.open(world.archive.directory.trim_prefix("user://"), world.SEED)
				if disk.serial != world.archive.serial or not disk.restored.has("fortress") \
						or not fort.restore(disk.restored.fortress):
					_fail("Could not reload committed fortress")
					return
				_stage = "load"
		"load":
			if not fort.is_busy():
				var actor = fort.actor("NorthWall1")
				if not is_instance_valid(actor) or actor.solid_count() != _last_count or actor.mode != _mode:
					_fail("Saved wall did not survive reload")
					return
				_log.loads += 1
				_observe("load", Time.get_ticks_usec() - _stage_us)
				fort.reset()
				_stage = "reset"
		"reset":
			if not fort.is_busy():
				_stage = "idle"
				_next_action = t + .1


func _validate(result: Dictionary) -> void:
	var jobs: Dictionary = result.destruction.delta
	if jobs.panicked or jobs.delivery_panics or jobs.rejected_bytes or jobs.rejected_full:
		_fail("The destruction queue reported failed or rejected jobs")
	if _scenario in ["edit", "voxelize", "collapse", "debris", "debris5", "save", "endurance"] \
			and (not jobs.completed or not jobs.taken_mesh_bytes):
		_fail("No asynchronous destruction work or mesh publication")
	match _scenario:
		"explore":
			if _distance < 10 or result.stats.meshes_built <= 0:
				_fail("Exploration did not travel through meshed terrain")
		"stream":
			if _distance < _seconds * 100 or result.blocks_loaded < 1 or result.blocks_unloaded < 1:
				_fail("Insufficient movement or no terrain paging")
		"voxelize":
			if not _log.cache_hits or not _log.cache_misses or _log.model_triangles < 8000:
				_fail("Expected both a new complex bake and a reused model")
		"edit", "endurance":
			if not _log.cuts or not _log.repairs:
				_fail("No complete cut and restoration pair")
			if _scenario == "endurance" and (_distance < 100 or result.blocks_unloaded < 1):
				_fail("Endurance must include both editing and streaming")
		"collapse", "debris", "debris5":
			if _log.waves < 1 or _log.peak_moving < 1 or _log.peak_collapsed < 1 or not _timings.has("first_motion"):
				_fail("Expected a complete wave with moving rigid bodies")
			if _scenario in ["debris", "debris5"] and (_log.peak_bodies < mini(24, world.fortress.debris.max_bodies) \
					or _log.debris_hits < 1):
				_fail("Debris load or secondary impacts missing")
			if _scenario == "debris5" and (_log.waves != 1 or _log.support_cuts != SUPPORTS.size() \
					or _log.debris_hits != FIXED_HITS or _timings.get("debris_edit_to_next_frame", []).size() != FIXED_HITS):
				_fail("Expected one wave and five completed debris edits")
		"save":
			if _log.saves < 2 or _log.loads != _log.saves:
				_fail("Expected multiple complete save and load cycles")
	if world.save_failed or world.fortress.stats().failed:
		_fail("The live demo reported an error")
	# The VSync that was asked for may be refused: what the viewport settled on is
	# what the run has to keep to the end.
	if result.vsync_mode != _vsync or result.max_fps != _cap:
		_fail("Another frame cap or VSync than requested")
	if DisplayServer.get_name() == "headless" or result.frames < 2 or result.drawn < result.frames - 1 \
			or result.gpu_samples < result.frames * .9:
		_fail("A measured GPU viewport and real rendered frames are required")


func _finish() -> void:
	_done = true
	var result := _meter.finish(world)
	_validate(result)
	result.scenario = _scenario
	result.mode = "smooth" if _mode == 0 else "blocky"
	result.requested_seconds = _seconds
	result.warmup_seconds = _warmup
	result.startup_ms = _boot_ms
	result.template_warmup = world.template_warmup
	result.distance_m = _distance
	result.work = _log
	result.fortress = world.fortress.stats()
	result.timings_ms = {}
	if not _motion_frames.is_empty():
		result.timings_ms.active_debris_frame = {"n": _motion_frames.size(),
			"p50_p95_p99_p999_max": Metrics.quantiles(_motion_frames)}
	for key in _timings:
		result.timings_ms[key] = {"n": _timings[key].size(), "p50_p95_p99_p999_max": Metrics.quantiles(_timings[key])}
	result.success = _error.is_empty()
	result.failure = _error
	# What the run asked of the VSync, and what the viewport settled on after that
	# (`vsync_mode` of the meter is what it had at the end): a device may keep the
	# VSync of its display on, as Android does. A report of a display that can
	# switch it off is read against the request; the runners do that.
	result.vsync_requested = DisplayServer.VSYNC_DISABLED
	result.vsync_settled = _vsync
	var prefix := "coast-software" if result.software_renderer else "coast"
	var path := "user://%s-%s.json" % [prefix, _scenario]
	var report := JSON.stringify(result)
	var file := FileAccess.open(path, FileAccess.WRITE)
	if not file:
		_abort("Cannot open " + path)
		return
	file.store_string(report)
	file.flush()
	var written := file.get_error() == OK
	file.close()
	if not written:
		_abort("Cannot write " + path)
		return
	print("COAST REPORT ", ProjectSettings.globalize_path(path))
	if _log_report:
		_report_in_pieces(report)
	print("COAST SOFTWARE " if result.software_renderer else "COAST ", "PASS" if result.success else "FAIL", " ", _scenario, " ", _error,
		" frames=", result.frames, " fps=", snappedf(result.average_fps, .01), " work=", _log)
	world.stop(0 if result.success else 1)


## The report again through the log, for a device whose `user://` the host cannot
## read, in pieces of a length a print carries on Android: a line the engine
## prints there ends at its 1023rd character.
func _report_in_pieces(report: String) -> void:
	var piece := 900
	var count := ceili(report.length() / float(piece))
	for index in count:
		print("COAST JSON %d/%d " % [index + 1, count], report.substr(index * piece, piece))
	print("COAST JSON END ", report.length())
