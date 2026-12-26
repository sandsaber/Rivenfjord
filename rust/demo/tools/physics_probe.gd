extends "res://tools/castle_motion_check.gd"
## The physics of the destruction for the stand: the path from the stroke to
## rest, by frames, and the CPU of the process by threads. The probe extends
## the scene `castle_motion_check.gd`, so that what it gathers is the scene's
## own code — its controls, a fresh terrain, the real district, the viewer at
## its `EYE` under the medium profile, its stroke of the supports and its
## checks, which alone decide `pass`. The lines of the scene are silenced
## here (`_line`); a run that fails prints its checks to stderr, and a run
## that passes prints `PROBE` lines only. From the root of the repository:
##   godot --headless --max-fps 60 --path rust/demo --script tools/physics_probe.gd -- --pool=N --trace=FILE
## The stand writes the demo's `override.cfg` for a run, and deletes it after:
## `[threading] worker_pool/max_threads=<n>` is Godot's pool, and
## `[physics] 3d/run_on_separate_thread=true` the thread of the physics. The
## probe reads the second to know whether there is a pump to find.
## The flags are refused as `stream_probe.gd` refuses its: what is not
## `--pool=N` with N from 1 to 4 or `--trace=FILE` ends the run with an
## error, and so do a display server that is not headless and a start without
## `--max-fps 60`. `--pool=N` goes through `VoxelEngine.set_thread_count`
## before anything is made: a terrain takes the count of the engine as its
## pool is made, and the pool of objects at its first job. Without the flag
## the pools take the automatic count, and the first line says `pool=0`.
## `PROBE phys build=<hash> godot=<version> pool=<n> scenario=<name>`: the
## build of the library, the version of Godot, the count the flag gave, and
## the scenario — `six`, the scene's default: its six supports in one stroke.
## `PROBE cut first_motion_ms=<n.n> to_idle_ms=<n.n> frames=<n> over18=<n>
## over25=<n> over50=<n> worst_ms=<n.n> bodies=<n> pass=<0|1>`.
## The stroke is the call of the scene's `_cut_supports`; time is
## `Time.get_ticks_usec()`, and a frame is from `process_frame` to
## `process_frame`. `first_motion_ms` is from the stroke to the first motion
## of any body: the tick in which the scene's own record of a body gets its
## `first_motion`, its first step over 1e-5 m, read as the scene's `_sample`
## ends. `to_idle_ms` is from the first motion to rest. Rest is the first of
## REST_TICKS physics ticks in each of which every body the scene tracks is
## asleep or under the scene's test of a motionless body — a speed and an
## angular speed both below 0.001 — and the district is not busy, so nothing
## more is on its way; rest is known REST_TICKS ticks after it began, and the
## time is the beginning. Twenty seconds after the first motion without rest
## is a timeout: the run fails, `to_idle_ms` is what passed, and the frames
## are counted to it. The observation of the scene — its `_observation`
## ticks without a release and without the district busy — closes inside the
## measurement and never ends it: the bodies can go on moving after it.
## `frames`, `over18`, `over25`, `over50` and
## `worst_ms` are of the frames from the stroke to rest — or to the timeout
## —, each by its whole interval, the frame of the stroke and the frame of
## rest among them: how many frames, how many over 18, 25 and 50 ms, and the
## longest. The frames carry the scene's own sampler: `_sample` runs on the
## main thread every tick for the checks that decide `pass`.
## `bodies` is how many bodies the scene tracked. `pass` is 1 when the
## scene's own checks — its `_errors` — are empty and the probe failed none
## of its own.
## `PROBE cpu cut main=<ms> pool=<ms> jobs=<ms> pump=<ms> other=<ms>` is the
## CPU by groups of threads from the stroke to the first motion, and `PROBE
## cpu collapse …` from the first motion to rest: the growth of `utime +
## stime` of `/proc/self/task/<tid>/stat` between the two bounds, in
## milliseconds, at the tenth of the clock tick of /proc (USER_HZ, taken as
## 100 and not read). The tids are listed by `DirAccess`; the files are read
## with `FileAccess` — whole by `get_file_as_string` where that gives them,
## and line by line where it gives nothing, as the files of /proc declare no
## size. The groups, by the name a thread has in the process: `main` is the
## thread of the process itself, the tid that is the pid; `pool` is every
## thread the port made — `RivenBake-<i>`, `RivenGrid` and `RivenTile`, the
## names beginning with `voxel-`, `deck-lane` and `mine-page` — and the
## workers of the task runner, which it names none of, so that each carries
## the name of the main thread; a thread so named that was there before the
## first reading is not the port's, for Godot has threads without names
## too. `jobs` is a thread named `WorkerThread <i>`,
## the pool of Godot, where the step of Jolt runs; `pump` is the thread that
## runs the pump of the physics server; `other` is the rest. The pump is a
## task of the pool of Godot, described `Physics server 3D pump task` in the
## source of Godot, on a thread named as every thread of the pool: its name
## does not tell it. With `physics/3d/run_on_separate_thread` on, the probe
## finds it before the stroke: the simulation is turned off for PUMP_TICKS
## ticks and on again, and the pump is the thread of the pool switched out
## most in that window, the main thread waking it at every tick while nothing
## else wakes a thread of the pool; one thread only, and clearly, or there is
## none found and its CPU stays in `jobs`. Without the setting there is no
## pump. A thread that left between two readings gives nothing for that
## window. The files are read at the bounds only; the frame of the first
## motion and the frame of rest each carry one reading.
## `PROBE thread tid=<n> comm=<name> cpu_ms=<n.n>`: a thread that was there
## at the end, with its name in the process — a name can hold a space,
## `WorkerThread 0` — and its CPU from the first reading that saw it to the
## end of the run.
## `--trace=<file>` keeps the frames in a file, written as the run ends:
## `TRACE cut f=<n> dt_us=<n> window_us=<n> awake=<n> moving=<n>`, a line to
## every frame from the stroke to the first motion and to every fifth frame
## from there to rest, the frame of rest among them. `f` is the number of the
## frame from the stroke, from 1; `dt_us` its interval; `window_us` its
## physics window, from the first `physics_frame` of the frame to its
## `process_frame`, as `coast_bench_metrics.gd` counts
## `physics_window_us`; `awake` the bodies tracked and not asleep in the last
## tick of the frame; `moving` those of them over the scene's test. After the
## frames the file says of each thread its group as the run ended (`TRACE
## thread …`), and what the readings of /proc took (`TRACE proc …`): how
## many, the longest and the sum, in microseconds.
const Metrics := preload("res://tools/coast_bench_metrics.gd")
## The scenario: the scene's default mode.
const SCENARIO := "six"
## Physics ticks for which every body must be at rest and the district idle before rest is confirmed; the time of rest is the first of them.
const REST_TICKS := 30
## The timeout of rest, from the first motion.
const IDLE_TIMEOUT_USEC := 20_000_000
## Ticks of the window that tells the pump of the physics server from the other threads of the pool of Godot.
const PUMP_TICKS := 120
## Clock ticks a second in the files of /proc, the USER_HZ of Linux; taken, not read.
const CLK_TCK := 100.0
## The scene's test that a body is motionless, `castle_motion_check.gd:279`.
const REST_SPEED := 0.001
## The frames over 18, 25 and 50 ms.
const LONG_USEC := [18000, 25000, 50000]
const GROUPS := ["main", "pool", "jobs", "pump", "other"]
## The names the port gives the threads it makes: `workers.rs`, `source.rs` and `mesh.rs` through `parallel.rs`, `planner.rs`, `full_load.rs`, `mesh_sdf.rs`, `deck_dispatch.rs` and `mine.rs`.
const PORT_NAMES := ["RivenBake", "RivenGrid", "RivenTile", "voxel-", "deck-lane", "mine-page"]
const TASK := "/proc/self/task/"

var _probe_pool := 0
var _probe_trace_path := ""
var _probe_trace: FileAccess
var _probe_physics_frames = Metrics.PhysicsFrames.new()
# The time of the last process frame and of the one before it.
var _probe_frame_prev := 0
var _probe_frame_before := 0
var _probe_measuring := false
var _probe_stroke_usec := 0
var _probe_motion_usec := -1
var _probe_motion_frame := 0
var _probe_rest_usec := -1
var _probe_rest_run := 0
var _probe_candidate_usec := 0
var _probe_candidate_cpu := {}
var _probe_candidate_frame := false
var _probe_candidate_at := 0
var _probe_idle := false
var _probe_awake := 0
var _probe_moving := 0
var _probe_window_usec := 0
var _probe_frames := PackedInt64Array()
var _probe_windows := PackedInt64Array()
var _probe_awakes := PackedInt32Array()
var _probe_movings := PackedInt32Array()
# The readings of /proc: at the start, the stroke, the first motion, rest and the end.
var _probe_start_cpu := {}
var _probe_cut_cpu := {}
var _probe_motion_cpu := {}
var _probe_rest_cpu := {}
var _probe_end_cpu := {}
var _probe_main_comm := ""
var _probe_pump_tid := -1
# Whether `get_file_as_string` gives a file of /proc whole.
var _probe_whole := true
var _probe_read_max_usec := 0
var _probe_read_sum_usec := 0
var _probe_reads := 0


# The lines of the scene go nowhere: the stdout is the probe's.
func _line(_text: String) -> void:
	pass


func _run() -> void:
	Engine.physics_ticks_per_second = HZ
	physics_interpolation = false
	if not _probe_arguments():
		quit(1)
		return
	VoxelEngine.set_thread_count(_probe_pool)
	var supports: Array = SUPPORTS if SCENARIO == "six" else ["RavenBase"]
	process_frame.connect(_probe_process)
	process_frame.connect(_probe_physics_frames._process)
	process_frame.connect(_probe_window_end)
	physics_frame.connect(_probe_physics_frames._physics)
	_probe_start_cpu = _probe_read_stats()
	await _run_controls()
	_setup(false)
	var settled := await _wait_ready()
	if settled:
		await _probe_find_pump()
		# Require each cut to have a real terrain collider under its center, as the scene's `_run` does.
		await physics_frame
		for id in supports:
			var part = district.actor(id)
			if not is_instance_valid(part) or not is_instance_valid(part.source_mesh):
				_check(false, "missing support actor: " + id)
				continue
			var center: Vector3 = part.to_global(part.source_mesh.get_aabb().get_center())
			var ray := PhysicsRayQueryParameters3D.create(Vector3(center.x, 70, center.z),
				Vector3(center.x, -30, center.z), terrain.get_collision_layer())
			var hit := terrain.get_world_3d().direct_space_state.intersect_ray(ray)
			_check(not hit.is_empty(), "no active terrain collision below " + id)
			_cut_terrain[id] = {"position": center, "hit_y": hit.position.y if not hit.is_empty() else null}
		_omit_static_collider()
		for actor in district._actors.values():
			actor.changed.connect(_note_releases)
		district.debris.body_changed.connect(_note_releases)
		district.debris.retired.connect(_retirement)
		district.debris.secondary_hit.connect(func(source: String, target: String, generation: int):
			var hit := {"tick": _tick, "source": source, "target": target, "generation": generation}
			_secondary.append(hit)
			_emit_trace("secondary", hit))
		physics_frame.connect(_sample)
		physics_frame.connect(_probe_tick)
		for i in 30:
			await physics_frame
		# The files of /proc are read before the stroke, so that the reading is not inside the cut.
		_probe_cut_cpu = _probe_read_stats()
		_probe_stroke_usec = Time.get_ticks_usec()
		_probe_measuring = true
		_cut_supports(supports)
		var end := Time.get_ticks_msec() + TIMEOUT_MSEC
		while true:
			var past := Time.get_ticks_msec() >= end
			var window_open := _tick - maxi(_last_busy, _last_release) < _observation
			# The measurement ends by rest or by its timeout; the window of the scene by its ticks, or by the scene's limit when it does not close.
			if not _probe_measuring and (not window_open or past):
				break
			if _probe_measuring and past and _probe_motion_usec < 0:
				break
			await process_frame
			_probe_frame()
			if district.is_busy():
				_last_busy = _tick
		physics_frame.disconnect(_sample)
		physics_frame.disconnect(_probe_tick)
		_check(not district.is_busy() and _tick - maxi(_last_busy, _last_release) >= _observation,
			"collapse did not drain followed by %d observed physics ticks" % _observation)
		if _probe_idle:
			_check(false, "the bodies did not come to rest within %d s of the first motion" % (IDLE_TIMEOUT_USEC / 1000000))
		elif _probe_measuring and _probe_motion_usec >= 0:
			_check(false, "the bodies did not come to rest before the observation ended")
		# What was not measured to an end is measured to here.
		if _probe_measuring:
			_probe_stopped(Time.get_ticks_usec())
	else:
		_check(false, "district and terrain did not become ready")
	_report(supports, SCENARIO, false)
	_probe_end_cpu = _probe_read_stats()
	_probe_print()
	if _probe_trace != null:
		_probe_write_trace()
		_probe_trace.flush()
		_probe_trace.close()
		_probe_trace = null
	for error in _errors:
		printerr("physics_probe failure: ", error)
	if is_instance_valid(district):
		district.queue_free()
	if is_instance_valid(terrain):
		terrain.queue_free()
	await process_frame
	quit(0 if _errors.is_empty() else 1)


func _probe_arguments() -> bool:
	if DisplayServer.get_name() != "headless":
		push_error("physics_probe: start under --headless, the display server is %s" % DisplayServer.get_name())
		return false
	if Engine.max_fps != 60:
		push_error("physics_probe: start under --max-fps 60, Engine.max_fps is %d" % Engine.max_fps)
		return false
	for arg: String in OS.get_cmdline_user_args():
		var value := arg.get_slice("=", 1)
		if arg.begins_with("--pool=") and value.is_valid_int() and int(value) in range(1, 5):
			_probe_pool = int(value)
		# The path is the rest of the argument, with any `=` in it.
		elif arg.begins_with("--trace=") and arg.length() > len("--trace="):
			_probe_trace_path = arg.trim_prefix("--trace=")
		else:
			push_error("physics_probe: %s is not --pool=N (N from 1 to 4) or --trace=FILE" % arg)
			return false
	if not _probe_trace_path.is_empty():
		_probe_trace = FileAccess.open(_probe_trace_path, FileAccess.WRITE)
		if _probe_trace == null:
			push_error("physics_probe: cannot open %s for the trace: %s" % [_probe_trace_path, error_string(FileAccess.get_open_error())])
			return false
	print("PROBE phys build=%s godot=%s pool=%d scenario=%s" % [
		VoxelEngine.get_version_git_hash().left(8), Engine.get_version_info().string, _probe_pool, SCENARIO])
	return true


# The time of the frame that is over: the interval of a frame is from its process frame to the next.
func _probe_process() -> void:
	var now := Time.get_ticks_usec()
	_probe_frame_before = _probe_frame_prev
	_probe_frame_prev = now


# The physics window of the frame that is over, from the meter, which is then reset: a frame not measured gives the next one nothing of its own.
func _probe_window_end() -> void:
	_probe_window_usec = _probe_physics_frames._elapsed
	_probe_physics_frames.record(_probe_frame_prev - _probe_frame_before)


# A physics tick, after the scene's `_sample` of the same tick.
func _probe_tick() -> void:
	if not _probe_measuring or _probe_rest_usec >= 0:
		return
	var now := Time.get_ticks_usec()
	var awake := 0
	var moving := 0
	for body in district.debris.members():
		if not is_instance_valid(body) or not _live.has(body.get_instance_id()):
			continue
		var host := district.debris.physical_body(body)
		if not is_instance_valid(host) or host.sleeping:
			continue
		awake += 1
		if district.debris.member_velocity(body).length() >= REST_SPEED or host.angular_velocity.length() >= REST_SPEED:
			moving += 1
	_probe_awake = awake
	_probe_moving = moving
	if _probe_motion_usec < 0:
		# The scene has recorded the first motion of a body in this tick.
		for record in _tracks:
			if not record.first_motion.is_empty():
				_probe_motion_usec = now
				_probe_motion_cpu = _probe_read_stats()
				break
		return
	if moving == 0 and not _tracks.is_empty() and not district.is_busy():
		_probe_rest_run += 1
		if _probe_rest_run == 1:
			# The first tick at rest: its time and its reading are the ones, if the rest holds.
			_probe_candidate_usec = now
			_probe_candidate_cpu = _probe_read_stats()
			_probe_candidate_frame = true
		elif _probe_rest_run == REST_TICKS:
			_probe_rest_usec = _probe_candidate_usec
			_probe_rest_cpu = _probe_candidate_cpu
	else:
		_probe_rest_run = 0


# The frame that is over, while the measurement lasts.
func _probe_frame() -> void:
	if not _probe_measuring:
		return
	var interval := _probe_frame_prev - _probe_frame_before
	_probe_frames.append(interval)
	_probe_windows.append(_probe_window_usec)
	_probe_awakes.append(_probe_awake)
	_probe_movings.append(_probe_moving)
	if _probe_motion_usec >= 0 and _probe_motion_frame == 0:
		_probe_motion_frame = _probe_frames.size()
	if _probe_candidate_frame:
		_probe_candidate_at = _probe_frames.size()
		_probe_candidate_frame = false
	if _probe_rest_usec >= 0:
		# The rest held: the frames after the one at rest are dropped, and the measurement ends with that one.
		_probe_frames.resize(_probe_candidate_at)
		_probe_windows.resize(_probe_candidate_at)
		_probe_awakes.resize(_probe_candidate_at)
		_probe_movings.resize(_probe_candidate_at)
		_probe_measuring = false
		return
	# A rest being held is given its ticks before the timeout is called.
	if _probe_motion_usec >= 0 and _probe_rest_run == 0 \
			and Time.get_ticks_usec() - _probe_motion_usec >= IDLE_TIMEOUT_USEC:
		_probe_idle = true
		_probe_stopped(Time.get_ticks_usec())


# The measurement ends here without a rest: a first motion that never came, and the rest, are taken as this moment.
func _probe_stopped(now: int) -> void:
	if _probe_motion_usec < 0:
		_probe_motion_usec = now
		_probe_motion_cpu = _probe_read_stats()
	_probe_rest_usec = now
	_probe_rest_cpu = _probe_read_stats()
	_probe_measuring = false


# The thread of the pump of the physics server, with the server on a thread of its own; none without the setting.
func _probe_find_pump() -> void:
	if not bool(ProjectSettings.get_setting_with_override("physics/3d/run_on_separate_thread")):
		return
	var before := _probe_switches()
	PhysicsServer3D.set_active(false)
	for i in PUMP_TICKS:
		await physics_frame
	PhysicsServer3D.set_active(true)
	var after := _probe_switches()
	var best := 0
	var second := 0
	for tid in after:
		if not before.has(tid) or after[tid][1] < 0 or before[tid][1] < 0:
			continue
		var growth: int = after[tid][1] - before[tid][1]
		if growth > best:
			second = best
			best = growth
			_probe_pump_tid = tid
		elif growth > second:
			second = growth
	# One thread of the pool, switched out through at least half the ticks of the window, and four times any other; or none.
	if best < PUMP_TICKS / 2 or best < 4 * (second + 1):
		_probe_pump_tid = -1


func _probe_group(tid: int, comm: String) -> String:
	if tid == OS.get_process_id():
		return "main"
	if tid == _probe_pump_tid:
		return "pump"
	if comm.begins_with("WorkerThread"):
		return "jobs"
	for prefix in PORT_NAMES:
		if comm.begins_with(prefix):
			return "pool"
	# The workers of the task runner are made without a name, and a thread without one has the name of the thread that made it. They are made as a terrain is, after the first reading: a thread so named that was there before is not the port's.
	return "pool" if comm == _probe_main_comm and not _probe_start_cpu.has(tid) else "other"


# The CPU time of every thread: tid → [name, utime + stime of its `stat`, in clock ticks]. A thread that left before its file was read is not among them.
func _probe_read_stats() -> Dictionary:
	var start := Time.get_ticks_usec()
	var stats := {}
	for entry in DirAccess.get_directories_at(TASK):
		if not entry.is_valid_int():
			continue
		var text := _probe_read(TASK + entry + "/stat")
		if text.is_empty():
			continue
		var begin := text.find("(")
		var finish := text.rfind(") ")
		if begin < 0 or finish < begin:
			continue
		var fields := text.substr(finish + 2).split(" ", false)
		if fields.size() < 13 or not fields[11].is_valid_int() or not fields[12].is_valid_int():
			continue
		var tid := int(entry)
		var comm := text.substr(begin + 1, finish - begin - 1)
		if tid == OS.get_process_id():
			_probe_main_comm = comm
		stats[tid] = [comm, int(fields[11]) + int(fields[12])]
	_probe_reads += 1
	var spent := Time.get_ticks_usec() - start
	_probe_read_max_usec = maxi(_probe_read_max_usec, spent)
	_probe_read_sum_usec += spent
	return stats


# The voluntary switches of context of the threads of the pool of Godot since each began: tid → [name, switches], -1 for one that could not be read.
func _probe_switches() -> Dictionary:
	var switches := {}
	var stats := _probe_read_stats()
	for tid in stats:
		if not stats[tid][0].begins_with("WorkerThread"):
			continue
		var count := -1
		for line in _probe_read(TASK + str(tid) + "/status").split("\n", false):
			if line.begins_with("voluntary_ctxt_switches:"):
				var value := line.get_slice(":", 1).strip_edges()
				count = int(value) if value.is_valid_int() else -1
		switches[tid] = [stats[tid][0], count]
	return switches


# A file of /proc as text, empty when it is not there. `get_file_as_string` prints an error for a file that cannot be read, so one that is not there is not opened; `open` prints none.
func _probe_read(path: String) -> String:
	if _probe_whole:
		if not FileAccess.file_exists(path):
			return ""
		var text := FileAccess.get_file_as_string(path)
		if not text.is_empty():
			return text
		# The files of /proc declare no size, and the whole of a file is sized by it: read line by line, as stream_probe.gd does.
		_probe_whole = false
	var file := FileAccess.open(path, FileAccess.READ)
	if file == null:
		return ""
	var lines := PackedStringArray()
	while not file.eof_reached():
		lines.append(file.get_line())
	file.close()
	return "\n".join(lines)


func _probe_cpu_between(before: Dictionary, after: Dictionary) -> Dictionary:
	var sums := {}
	for group in GROUPS:
		sums[group] = 0.0
	for tid in after:
		if before.has(tid):
			sums[_probe_group(tid, after[tid][0])] += maxi(0, after[tid][1] - before[tid][1]) * 1000.0 / CLK_TCK
	return sums


func _probe_print() -> void:
	var stroked := _probe_stroke_usec > 0
	var first_ms := (_probe_motion_usec - _probe_stroke_usec) * .001 if stroked else 0.0
	var idle_ms := (_probe_rest_usec - _probe_motion_usec) * .001 if stroked and _probe_rest_usec >= _probe_motion_usec else 0.0
	var worst := 0
	var over := [0, 0, 0]
	for interval in _probe_frames:
		worst = maxi(worst, interval)
		for i in LONG_USEC.size():
			over[i] += int(interval > LONG_USEC[i])
	print("PROBE cut first_motion_ms=%.1f to_idle_ms=%.1f frames=%d over18=%d over25=%d over50=%d worst_ms=%.1f bodies=%d pass=%d" % [
		first_ms, idle_ms, _probe_frames.size(), over[0], over[1], over[2], worst * .001, _tracks.size(),
		1 if _errors.is_empty() else 0])
	if stroked:
		var cut := _probe_cpu_between(_probe_cut_cpu, _probe_motion_cpu)
		var collapse := _probe_cpu_between(_probe_motion_cpu, _probe_rest_cpu)
		print("PROBE cpu cut main=%.1f pool=%.1f jobs=%.1f pump=%.1f other=%.1f" % [
			cut.main, cut.pool, cut.jobs, cut.pump, cut.other])
		print("PROBE cpu collapse main=%.1f pool=%.1f jobs=%.1f pump=%.1f other=%.1f" % [
			collapse.main, collapse.pool, collapse.jobs, collapse.pump, collapse.other])
	else:
		print("PROBE cpu cut main=0.0 pool=0.0 jobs=0.0 pump=0.0 other=0.0")
		print("PROBE cpu collapse main=0.0 pool=0.0 jobs=0.0 pump=0.0 other=0.0")
	var tids := _probe_end_cpu.keys()
	tids.sort()
	var samples := [_probe_start_cpu, _probe_cut_cpu, _probe_motion_cpu, _probe_rest_cpu, _probe_end_cpu]
	for tid in tids:
		var first: int = _probe_end_cpu[tid][1]
		for sample in samples:
			if sample.has(tid):
				first = sample[tid][1]
				break
		print("PROBE thread tid=%d comm=%s cpu_ms=%.1f" % [tid, _probe_end_cpu[tid][0], (_probe_end_cpu[tid][1] - first) * 1000.0 / CLK_TCK])


func _probe_write_trace() -> void:
	var last := _probe_frames.size()
	for f in last:
		# Every frame to the first motion, one in five from there, and the last.
		if f + 1 > _probe_motion_frame and (f + 1) % 5 != 0 and f + 1 != last:
			continue
		_probe_trace.store_line("TRACE cut f=%d dt_us=%d window_us=%d awake=%d moving=%d" % [
			f + 1, _probe_frames[f], _probe_windows[f], _probe_awakes[f], _probe_movings[f]])
	var tids := _probe_end_cpu.keys()
	tids.sort()
	for tid in tids:
		_probe_trace.store_line("TRACE thread tid=%d comm=%s group=%s" % [tid, _probe_end_cpu[tid][0], _probe_group(tid, _probe_end_cpu[tid][0])])
	_probe_trace.store_line("TRACE proc sweeps=%d read_us_max=%d read_us_sum=%d" % [_probe_reads, _probe_read_max_usec, _probe_read_sum_usec])
