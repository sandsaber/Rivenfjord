extends SceneTree
## Paging of the demo's terrain in a headless process under --max-fps 60, with
## a fresh library: COAST_BENCH.md has the command and the numbers to expect.
## One PROBE line each for the arrival, a teleport, a flight and a step back
## the way the flight went: the time to calm, which is an empty pool and no
## new mesh for half a second, the worst
## frame and the frames over 18 and 25 ms, the threads the machine gives the
## process and the count the pool has; and what its updates spent publishing,
## which is reducing their events, building the meshes and the colliders due:
## `publish_usec_max` is the worst update and `publish_usec_sum` the phase,
## `render_ops` the operations they applied, `render_uploads` those among them
## that gave a block its mesh, and `publish_usec_op` all of it per operation
## and `publish_usec_upload` the uploads per upload: the price of a block on
## the main thread. `resident_mesh_bytes` is the capacity the meshes the
## terrain holds reserve once the phase has calmed, and `retained_mesh_bytes`
## the capacity its pool of mesh buffers keeps for reuse, at most 8 MiB.
## `stream_starved_updates` is how many updates since the terrain began gave
## the stream no event while one waited behind the meshes edits asked for, and
## `longest_stream_starved_run` the most that came in a row: zero until edits
## fill the budget, and what tells then that the world is not brought in.
## The phases print them before the first stroke, so a stroke prints them too,
## as they stand once its mesh is shown.
## `blocks_loaded`, `meshes_built`, `load_usec` and `mesh_usec` are what the
## workers did in the phase: the data blocks it loaded and the meshes it built,
## and the time its load tasks and its mesh tasks took on the workers in all,
## in microseconds, which the terrain sums only while its statistics are read.
## The phase lines print them; a stroke line prints none of the four.
## What the threads of the pool did in the phase, in microseconds, the sums
## over its threads: `runner_parked_usec` the time spent waiting for work,
## counted as it grows, so that the wait still open at the end of the phase
## counts up to its last read; `runner_dispatch_usec` the time in the loop of
## a worker outside a task, which is taking one from the queue and accounting
## for its end; and `runner_task_usec` the time inside the tasks of every
## kind. `queue_max` is the most tasks that waited at once in the queue of
## the pool in the phase.
## The publication of each update is told apart in three parts, summed over
## the updates of the phase and at its worst in one of them:
## `publish_collider_usec_sum` and `publish_collider_usec_max` are the shapes
## of collision made and updated, `publish_free_usec_sum` and
## `publish_free_usec_max` the meshes and the buffers dropped of the blocks
## that go, and `publish_array_usec_sum` and `publish_array_usec_max` the
## meshes assembled and uploaded, their surfaces and their `ArrayMesh`. What
## the publication spent on none of the three is the rest of
## `publish_usec_sum`.
## `meshes_uniform` and `loads_uniform` are not counted: the share of mesh
## blocks whose field with its halo is of one sign, and of loaded data blocks
## of one sign. A bypass of such a block would decide before the neighbours
## are gathered, in `MeshBlockTask::run_meshing`, and nothing there has read
## a sample: the gather copies rows whole and the generator fills a block
## whole. The sign of a block is known only by reading its samples again, all
## of them for a uniform one, a second pass over every block that would land
## in `mesh_usec` and `load_usec`. An empty mesh is not the same: the cells of
## a mesher read no sample of the outer halo.
## `--retain-geometry=0` turns `retain_mesh_geometry` of the terrain off:
## the blocks then keep their meshes without their arrays once Godot took
## them, and `resident_mesh_bytes` counts none. `--retain-geometry=1`, and
## the run without it, keep the default. Each line names what it ran with.
## `--threads=N` sets the count, and `--threads=0`, the one
## without it, leaves the automatic count. `--budget=N` is the budget in
## meshes an update may publish and `--budget-msec=N` the one in milliseconds;
## zero is none for either. Without them the probe takes what the demo does,
## eight milliseconds and no budget in meshes. `--profile=low`, `medium`, `high`
## or `auto` is the profile of the demo, `quality.gd`: what it asks of the
## terrain, its viewer and the viewport. `auto` is the one the machine picks
## for itself, and the default; each line names the profile the probe ran with.
## `--plan=inline` has the terrain make the plan of its updates on the thread
## of its owner, with the thread of the planner off: a mode the engine
## supports, and the only thing the flag changes. Without it the planner thread
## is on. Before the phases a `PROBE build=<hash> godot=<version> plan=<plan>
## budget_msec=<n> plan_wait=<n>` line names the build of the library, the
## version of Godot, the plan the terrain ran with, `threaded` or `inline`, the
## budget of an update in milliseconds, eight without `--budget-msec=`, and the
## wait for a plan in microseconds, the `--plan-wait=` below.
## `--plan-wait=<n>` is how long an update of the terrain waits, in
## microseconds, for the plan it has just asked the planner thread for when
## the pool has nothing queued or running: `set_idle_pool_plan_wait_usec` of
## the terrain, set before it enters the tree, so before its first update.
## The plan is then committed, and the loads and the meshes it asks for given
## out, in the same update instead of the next. A busy pool and a plan asked
## for by an earlier update are as without it. Zero, the one without the
## flag, waits never. It changes nothing with `--plan=inline`, the plan being
## made on the main thread then. The price is the main thread's: a moving
## viewer asks for a plan in every update, so in a flight the wait is taken
## nearly every frame and the main thread stands still for the planner, and a
## planner that does not answer within the wait costs the whole of it and
## gains nothing. 4000 is the value measured on K (`IDLE_POOL_PLAN_WAIT_USEC`
## of the core).
## Before the `PROBE` line of each of the four phases and of each step of the
## ladder, after the `PROBE quota` line, the probe prints
## `PROBE planwaits <phase> waits=<n> hits=<n> usec_sum=<n> usec_max=<n>`,
## over the same span as the quota line: `waits` is how many updates stood
## waiting for a plan that way, `hits` how many of them got the plan within
## the wait, `usec_sum` the time they stood waiting in all and `usec_max` the
## longest of them, in microseconds. `<phase>` is as the quota line names it.
## The counts and the sum are the growth of the statistics of the terrain
## from the first frame of the phase; the longest is read from the time the
## sum grew in the frame a wait ended in, which is exact while one update
## ends one wait, as the terrain is built. Without `--plan-wait` the line
## prints zeroes.
## `--quota` takes no value. With it the probe reads the `cpu.stat` of the
## cgroup of the process: the path is that of the line `0::<path>` of
## `/proc/self/cgroup`, under `/sys/fs/cgroup`, found once as the probe begins.
## The two files declare no size, so each is read line by line to its end.
## Before the `PROBE` line of each of the four phases, `arrival`, `teleport`,
## `flight` and `back`, and of each step of the ladder it prints
## `PROBE quota <phase> nr_periods=<n> nr_throttled=<n> throttled_usec=<n>`,
## where each `n` is how much the field grew from the first frame of the phase
## to the frame it calmed on, the one that found the pool empty and no mesh
## come for half a second; for a step of the ladder from the first frame of its
## flight, after its settle. `<phase>` is as the `PROBE` line names a phase,
## and a step of the ladder as its trace does, `sweep<speed>`. Without the
## line, without the file at its path, with a file that could not be read or
## with one that lacks any of the three fields, the line is `PROBE quota
## <phase> unavailable` instead. A file that is not there is not opened at all,
## so the engine prints no error, and the probe prints none of its own and goes
## on: that is not a failure. Without the flag the probe reads none of it.
## With --edit, a line per stroke of the demo's brush, five at rest and five in
## flight: the frames and the milliseconds until one of the 27 mesh blocks
## around the stroke has another mesh than when the stroke was made. A stroke
## the terrain cannot take is counted apart, and so is one the flight outran:
## `left` when its block is no longer shown at the finest level and no mesh has
## changed. A terrain that does not calm down fails the probe with a
## `PROBE stalled` line, which names what its pool kept running.
## `--sweep=<speeds>` flies a ladder of speeds after the standing phases and,
## with `--edit`, the strokes: a step for each speed as the flag gives it and
## in that order, a number above zero in digits and a point. The viewer is
## put at `SWEEP_START`, the terrain calms down with no line, and the flight
## goes `FLIGHT_FRAMES` frames with the step `STEP * speed` a frame, to a
## `PROBE sweep speed=<s>` line with the fields of `flight` in their order,
## so that its `calm_ms` is the tail after the last frame of the flight.
## Without the flag the probe flies no ladder, and the step of the viewer is
## `STEP`.
## `--trace=<file>` keeps a line to a frame of each phase in a file, and
## prints nothing the more to stdout. The file is opened where the probe
## begins, an older one written over, and closed before the probe quits or is
## ended where it stands. A phase that has a `PROBE` line gives a line to a
## frame: `arrival`, `teleport` and `back` to every frame of the phase, and
## `flight` to every tenth frame from the tenth. A step of the ladder,
## `sweep<speed>` with the speed as its line writes it, gives every tenth
## frame from the tenth up to `FLIGHT_FRAMES`, the last frame of its flight,
## and from there every frame to the one the step calmed on, that one
## included: the tail of the step, frame by frame. A phase without a line
## gives none: the settles of `--edit`, their flight too, and the settle a
## step of the ladder begins with. The line is `TRACE <phase>` and
## then, in this order and each a whole number, `f`, `dt_us`, `main_us`,
## `physics_us`, `pending`, `loaded`, `meshed`, `task_us`, `parked_us`,
## `dispatch_us`, `publish_us`, `collider_us`, `array_us` and `queue_max`,
## each as `name=<n>`.
## `f` is the number of the frame from the start of the phase, from 1, and
## `dt_us` the time from the frame of the phase before it, traced or not, `0`
## in the first. `main_us` and `physics_us` are what
## `Performance.get_monitor` gives for `Performance.TIME_PROCESS` and
## `Performance.TIME_PHYSICS_PROCESS` as the frame is traced, in
## microseconds. Godot 4.8 sets the two about once a second, each to the
## longest frame and the longest physics step of the second before, and keeps
## them `0` until its first second is over: they are not the time of the
## frame before. `pending` is `VoxelEngine.get_pending_count()`, the tasks
## the terrains have waiting or running. `loaded`, `meshed`, `task_us`,
## `parked_us` and `dispatch_us` are `blocks_loaded`, `meshes_built`,
## `runner_task_usec`, `runner_parked_usec` and `runner_dispatch_usec` of the
## statistics as the frame reads them: what the terrain counted from its
## beginning, and not the share of the phase the `PROBE` lines print.
## `publish_us`, `collider_us` and `array_us` are what the last update spent
## on its publication and on the colliders and the meshes of it:
## `time_process_update_responses`, `publish_collider_usec` and
## `publish_array_usec`. `queue_max` is the most tasks that waited at once in
## the queue of the pool since that update began. A terrain turns the timers
## of its updates on by the first read of its statistics, so the first frame
## of the `arrival` gives zeroes for the times of an update.
const Quality := preload("res://quality.gd")
const HOME := Vector3(11, 24, 20)
const FAR := Vector3(1024, 8, 1024)
const STEP := Vector3(0, 0, -4)
## The step back: four chunks of the finest level, less than the flight went.
const BACK := Vector3(0, 0, 64)
## Where every step of the ladder starts, at rest.
const SWEEP_START := HOME + Vector3(0, 0, 8000)
const FLIGHT_FRAMES := 300
const QUIET_USEC := 500_000
const SETTLE_USEC := 60_000_000
const WATCH_SEC := 200
const STROKES := 5
const STROKE_FIRST := 62
const STROKE_EVERY := 45
const RADIUS := 3.0
const CENTER := 13
## The fields of the `cpu.stat` of the cgroup which the quota line prints.
const QUOTA_FIELDS := ["nr_periods", "nr_throttled", "throttled_usec"]


class Stroke:
	var phase := ""
	var index := 0
	var mode := ""
	var outside := 0
	var editable := false
	var paths: Array[NodePath] = []
	var nodes: Array = []
	var meshes: Array = []
	var start := 0
	var block := Vector3i.ZERO
	var frame := 0
	var frames := -1
	var msec := -1.0
	var left := false


var terrain: VoxelLodTerrain
var viewer: VoxelViewer
var tool: VoxelToolLodTerrain
var budget := 0
var budget_msec := 8
var threads := 0
var choice := "auto"
var profile := ""
var edits := false
var retaining := true
# The plan of the updates of the terrain, as the build line names it: `threaded` without --plan=inline, `inline` with it.
var plan := "threaded"
# How long an update waits for the plan it has just asked the planner thread for when the pool is empty, in microseconds, as the build line names it: 0 without --plan-wait=.
var plan_wait := 0
# Whether the quota of the cgroup is read with --quota, and the cpu.stat it is read from: empty when there is none.
var quota := false
var quota_path := ""
# The file of the trace, open while --trace= is given.
var trace: FileAccess
var trace_path := ""
# The speeds of --sweep=, as the flag gives them.
var ladder := PackedStringArray()
# What the step of the viewer is multiplied by: a step of the ladder sets it, and it is 1 outside.
var speed := 1.0
var failed := false
var stalled := false
var built := 0
var held := 0
var outside := 0
var strokes: Array[Stroke] = []


func _initialize() -> void:
	_run.call_deferred()


# Not a path to quit: the shutdown of a terrain whose pool never empties
# waits for that pool, so the process is ended where it stands.
func _watchdog() -> void:
	push_error("stream_probe: not finished in %d seconds" % WATCH_SEC)
	_close_trace()
	OS.kill(OS.get_process_id())


func _arguments() -> bool:
	for arg: String in OS.get_cmdline_user_args():
		var value := arg.get_slice("=", 1)
		if arg == "--edit":
			edits = true
		elif arg.begins_with("--budget=") and value.is_valid_int() and int(value) >= 0:
			budget = int(value)
		elif arg.begins_with("--budget-msec=") and value.is_valid_int() and int(value) >= 0:
			budget_msec = int(value)
		elif arg.begins_with("--threads=") and value.is_valid_int() and int(value) in range(0, 129):
			threads = int(value)
		elif arg.begins_with(Quality.ARGUMENT) and Quality.is_choice(arg.trim_prefix(Quality.ARGUMENT)):
			choice = arg.trim_prefix(Quality.ARGUMENT)
		elif arg.begins_with("--retain-geometry=") and value in ["0", "1"]:
			retaining = value == "1"
		elif arg == "--plan=inline":
			plan = "inline"
		elif arg.begins_with("--plan-wait=") and value.is_valid_int() and int(value) >= 0:
			plan_wait = int(value)
		elif arg == "--quota":
			quota = true
		# The path is the rest of the argument, with any `=` in it.
		elif arg.begins_with("--trace=") and arg.length() > len("--trace="):
			trace_path = arg.trim_prefix("--trace=")
		elif arg.begins_with("--sweep="):
			var speeds := arg.trim_prefix("--sweep=").split(",")
			for step in speeds:
				if not _is_speed(step):
					push_error("stream_probe: '%s' in --sweep= is not a number above zero, in digits and a point" % step)
					return false
			ladder = speeds
		else:
			push_error("stream_probe: %s is not --budget=N, --budget-msec=N, --threads=N, --profile=P, --retain-geometry=0|1, --plan=inline, --quota, --plan-wait=USEC, --edit, --trace=FILE or --sweep=S,S" % arg)
			return false
	if Engine.max_fps != 60:
		push_error("stream_probe: start under --max-fps 60, Engine.max_fps is %d" % Engine.max_fps)
		return false
	print("PROBE build=%s godot=%s plan=%s budget_msec=%d plan_wait=%d" % [VoxelEngine.get_version_git_hash().left(8), Engine.get_version_info().string, plan, budget_msec, plan_wait])
	return true


# Whether `text` is a speed of the ladder: a number above zero, finite and
# written in digits and one point at most, so that the line of its step names
# it as the flag gives it.
func _is_speed(text: String) -> bool:
	if not text.is_valid_float() or text.contains("e") or text.contains("E") or text.contains("+") or text.contains("-"):
		return false
	var number := float(text)
	return is_finite(number) and number > 0.0


func _run() -> void:
	create_timer(WATCH_SEC).timeout.connect(_watchdog)
	if not _arguments():
		quit(1)
		return
	# The cgroup of the process is found once; a phase without a reading says so.
	if quota:
		quota_path = _quota_path()
	if not trace_path.is_empty():
		trace = FileAccess.open(trace_path, FileAccess.WRITE)
		if trace == null:
			push_error("stream_probe: cannot open %s for the trace: %s" % [trace_path, error_string(FileAccess.get_open_error())])
			quit(1)
			return
	terrain = VoxelLodTerrain.new()
	viewer = VoxelViewer.new()
	var field := VoxelGeneratorFjord.new()
	field.seed = 731
	var stream := VoxelStreamRegionFiles.new()
	stream.directory = "user://test-%s/terrain" % OS.get_process_id()
	stream.region_size_po2 = 4
	VoxelEngine.set_thread_count(threads)
	# The profile comes from the machine, as in the demo, unless one is asked for.
	profile = Quality.resolve(choice)
	terrain.voxel_bounds = AABB(Vector3(-8192, -256, -8192), Vector3(16384, 512, 16384))
	terrain.set_generator(field)
	terrain.set_stream(stream)
	Quality.apply(profile, terrain, viewer, root)
	terrain.set_threaded_update_enabled(plan == "threaded")
	# Before the terrain enters the tree, so before its first update.
	terrain.set_idle_pool_plan_wait_usec(plan_wait)
	terrain.set_collision_update_delay(0)
	terrain.set_mesh_upload_budget(budget)
	terrain.set_mesh_upload_time_budget_usec(budget_msec * 1000)
	terrain.set_retain_mesh_geometry(retaining)
	viewer.position = HOME
	terrain.add_child(viewer)
	root.add_child(terrain)
	_report("arrival", await _settle(false, false, "arrival"))
	viewer.position = FAR
	_report("teleport", await _settle(false, false, "teleport"))
	_report("flight", await _settle(true, false, "flight"))
	# Back the way it came: the blocks the flight passed stay a while around
	# the viewer, and a terrain that kept no geometry of their meshes builds
	# them again as they are asked for again.
	viewer.position += BACK
	_report("back", await _settle(false, false, "back"))
	if edits:
		tool = terrain.get_voxel_tool()
		tool.channel = VoxelBuffer.CHANNEL_SDF
		# A stroke at rest is made with an empty pool, and the pool empties again before the next.
		for index in STROKES:
			await _settle()
			_stroke("rest", index)
			await _settle()
		await _settle(true, true)
	tool = null
	# The ladder: every step starts from a calm terrain at one point, and flies from there.
	for step in ladder:
		viewer.position = SWEEP_START
		await _settle()
		speed = float(step)
		# The step of the ladder has its tail traced, from the last frame of its flight.
		_report("sweep speed=%s" % step, await _settle(true, false, "sweep" + step, true))
		speed = 1.0
	if stalled:
		# Such a terrain cannot be shut down either.
		_close_trace()
		OS.kill(OS.get_process_id())
	_close_trace()
	terrain.queue_free()
	await process_frame
	quit(1 if failed else 0)


# Frames until the pool is empty and no mesh has come for QUIET_USEC, the
# viewer flying STEP * speed a frame, STEP outside the ladder, for
# FLIGHT_FRAMES frames when `flying`. A flying phase with `editing` strokes at
# the viewer from frame STROKE_FIRST on, every STROKE_EVERY frames. A phase
# `traced` names gives its frames to the trace. A phase `tailed` gives the
# trace every frame of its tail too, from FLIGHT_FRAMES on.
func _settle(flying := false, editing := false, traced := "", tailed := false) -> Dictionary:
	var now := Time.get_ticks_usec()
	var moving := FLIGHT_FRAMES if flying else 0
	var p := {"start": now, "last": now, "moved": now, "busy": now, "worst": 0, "over18": 0,
		"over25": 0, "probe": 0, "frame": 0, "issued": 0, "editing": editing, "moving": moving,
		"publish": 0, "publish_sum": 0, "ops": 0,
		"uploads": 0, "upload_sum": 0, "loaded": 0, "meshed": 0, "load_usec": 0, "mesh_usec": 0,
		"parked": 0, "dispatch": 0, "runner_task": 0, "queue_max": 0,
		"collider": 0, "collider_max": 0, "free": 0, "free_max": 0, "array": 0, "array_max": 0,
		"trace": traced, "tail": tailed, "quota": {},
		"plan_waits": 0, "plan_hits": 0, "plan_wait_sum": 0, "plan_wait_max": 0,
		"waited": 0, "waited_sum": 0}
	while _tick(p):
		await process_frame
	# What the phase wrote to the trace is on the disk once the phase is over.
	if trace != null:
		trace.flush()
	for stroke in strokes:
		# Not shown, and the pool is empty. Left is one whose block the flight
		# has left behind at a coarser level; the others changed no mesh at all.
		stroke.left = not terrain.debug_get_mesh_block_info(Vector3(stroke.block), 0).get("visual_active", false)
		if not stroke.left:
			push_error("stream_probe: the %s stroke %d changed no mesh" % [stroke.phase, stroke.index + 1])
			failed = true
		_print_stroke(stroke)
	strokes.clear()
	if Time.get_ticks_usec() - p.start >= SETTLE_USEC:
		push_error("stream_probe: the terrain did not calm down in %d seconds" % (SETTLE_USEC / 1000000))
		failed = true
		stalled = true
		# A stall is told by what the pool keeps running.
		var pool: Dictionary = VoxelEngine.get_stats().thread_pools.general
		var running := PackedStringArray()
		for task: String in pool.task_names:
			if not task.is_empty():
				running.append(task)
		running.sort()
		print("PROBE stalled max_fps=%d budget=%d budget_msec=%d threads=%d profile=%s retain=%d pending=%d active=%d running=%s" % [
			Engine.max_fps, budget, budget_msec, threads, profile, int(retaining), pool.tasks, pool.active_threads, ",".join(running)])
	return p


# One frame of a phase, at its start. Returns false once the phase is over.
func _tick(p: Dictionary) -> bool:
	var now := Time.get_ticks_usec()
	# The time from the previous frame of the phase, which the first has none of.
	var interval := 0
	if p.frame > 0:
		interval = now - p.last
		p.worst = maxi(p.worst, interval)
		p.over18 += int(interval > 18000)
		p.over25 += int(interval > 25000)
	p.last = now
	p.frame += 1
	if p.frame <= p.moving:
		viewer.position += STEP * speed
		p.moved = now
	var probe := Time.get_ticks_usec()
	if p.editing and p.frame >= STROKE_FIRST and (p.frame - STROKE_FIRST) % STROKE_EVERY == 0 \
			and p.issued < STROKES:
		p.issued += 1
		_stroke("flight", p.issued - 1)
	for index in range(strokes.size() - 1, -1, -1):
		if _shown(strokes[index]):
			var stroke: Stroke = strokes[index]
			stroke.frames = Engine.get_process_frames() - stroke.frame
			stroke.msec = (now - stroke.start) * .001
			strokes.remove_at(index)
			_print_stroke(stroke)
	# Reading the statistics keeps the timers of the terrain on.
	var statistics: Dictionary = terrain.get_statistics()
	var pending := VoxelEngine.get_pending_count()
	if pending > 0 or _meshes_moved(statistics):
		p.busy = now
	# What the last update spent publishing its meshes and colliders.
	var publish: int = statistics["time_process_update_responses"]
	p.publish = maxi(p.publish, publish)
	p.publish_sum += publish
	p.ops += int(statistics["render_ops"])
	p.uploads += int(statistics["render_uploads"])
	p.upload_sum += int(statistics["time_render_uploads"])
	# What the last update spent of its publication on colliders, on freeing and on meshes: the sum over the updates, and the worst update.
	for part in ["collider", "free", "array"]:
		var spent: int = statistics["publish_%s_usec" % part]
		p[part] += spent
		p["%s_max" % part] = maxi(p["%s_max" % part], spent)
	# The most that waited in the queue of the pool since the update began: the worst update of the phase is kept.
	p.queue_max = maxi(p.queue_max, int(statistics["queue_max"]))
	# What the workers and their threads have done so far when the phase begins: their own share is the difference at the end.
	if p.frame == 1:
		p.loaded = int(statistics["blocks_loaded"])
		p.meshed = int(statistics["meshes_built"])
		p.load_usec = int(statistics["load_task_usec"])
		p.mesh_usec = int(statistics["mesh_task_usec"])
		p.parked = int(statistics["runner_parked_usec"])
		p.dispatch = int(statistics["runner_dispatch_usec"])
		p.runner_task = int(statistics["runner_task_usec"])
	# The plan waits the terrain counted when the phase begins: the planwaits line prints their growth to the end of the phase.
	var plan_waits: int = statistics["plan_wait_count"]
	var plan_wait_sum: int = statistics["plan_wait_usec_sum"]
	if p.frame == 1:
		p.plan_waits = plan_waits
		p.plan_hits = int(statistics["plan_wait_hits"])
		p.plan_wait_sum = plan_wait_sum
	elif plan_waits > p.waited:
		# Waits ended in the update before this frame, and the longest of them took what the time grew by when it was one: an update ends one wait at most.
		p.plan_wait_max = maxi(p.plan_wait_max, (plan_wait_sum - p.waited_sum) / (plan_waits - p.waited))
	p.waited = plan_waits
	p.waited_sum = plan_wait_sum
	p.probe = maxi(p.probe, Time.get_ticks_usec() - probe)
	# What the cgroup has counted when a phase that reports begins, read outside the time of the probe: the quota line prints its growth to the end of the phase.
	if quota and p.frame == 1 and not p.trace.is_empty():
		p.quota = _cpu_stat()
	# The trace takes a line of every frame of a standing phase, and of every tenth frame of a flying one; a step of the ladder, of every frame of its tail from FLIGHT_FRAMES on, the frame it calmed on included.
	if trace != null and not p.trace.is_empty() and (p.moving == 0 or p.frame % 10 == 0 or (p.tail and p.frame >= FLIGHT_FRAMES)):
		_trace(p.trace, p.frame, interval, pending, statistics)
	return now - p.start < SETTLE_USEC and (p.frame <= p.moving or now - p.busy < QUIET_USEC)


# A line to the trace for a frame: what the frame took from the one before, what
# the engine measured, and what the statistics give as the frame read them. The
# counters are the terrain's since its beginning, and the times of the last update.
func _trace(phase: String, frame: int, interval: int, pending: int, statistics: Dictionary) -> void:
	var main_us := roundi(Performance.get_monitor(Performance.TIME_PROCESS) * 1_000_000.0)
	var physics_us := roundi(Performance.get_monitor(Performance.TIME_PHYSICS_PROCESS) * 1_000_000.0)
	if not trace.store_line("TRACE %s f=%d dt_us=%d main_us=%d physics_us=%d pending=%d loaded=%d meshed=%d task_us=%d parked_us=%d dispatch_us=%d publish_us=%d collider_us=%d array_us=%d queue_max=%d" % [
			phase, frame, interval, main_us, physics_us, pending, int(statistics["blocks_loaded"]), int(statistics["meshes_built"]),
			int(statistics["runner_task_usec"]), int(statistics["runner_parked_usec"]), int(statistics["runner_dispatch_usec"]),
			int(statistics["time_process_update_responses"]), int(statistics["publish_collider_usec"]), int(statistics["publish_array_usec"]),
			int(statistics["queue_max"])]):
		# A trace that cannot be written is closed there, and the probe fails.
		push_error("stream_probe: the trace %s could not be written: %s" % [trace_path, error_string(trace.get_error())])
		failed = true
		_close_trace()


# The mesh blocks the terrain holds and the meshes it applied since the last frame.
func _meshes_moved(statistics: Dictionary) -> bool:
	var count := terrain.get_mesh_block_count()
	var made: int = statistics["meshes_built"]
	var moved := count != held or made != built
	held = count
	built = made
	return moved


# A sphere of the demo's brush at the viewer, dug where the voxel is solid and
# raised where it is air, so that each stroke changes a mesh. A stroke the
# terrain cannot take is counted apart and has no latency.
func _stroke(phase: String, index: int) -> void:
	var stroke := Stroke.new()
	stroke.phase = phase
	stroke.index = index
	stroke.outside = outside
	var cell := Vector3i(viewer.position.floor())
	var center := Vector3(cell)
	var extent := Vector3.ONE * (RADIUS + 2.0)
	stroke.editable = tool.is_area_editable(AABB(center - extent, 2 * extent))
	if not stroke.editable:
		outside += 1
		_print_stroke(stroke)
		return
	var block := Vector3i((center / terrain.mesh_block_size).floor())
	for x in range(-1, 2):
		for y in range(-1, 2):
			for z in range(-1, 2):
				var path := NodePath("mesh_lod0_%d_%d_%d" % [block.x + x, block.y + y, block.z + z])
				var node := terrain.get_node_or_null(path) as MeshInstance3D
				# A block without a mesh is left to the flight, the block of the stroke excepted.
				if node != null and node.mesh == null and Vector3i(x, y, z) != Vector3i.ZERO:
					node = null
				stroke.paths.append(path)
				stroke.nodes.append(node)
				stroke.meshes.append(node.mesh if node else null)
	stroke.block = block
	stroke.mode = "remove" if tool.get_voxel_f(cell) < 0.0 else "add"
	tool.mode = VoxelTool.MODE_REMOVE if stroke.mode == "remove" else VoxelTool.MODE_ADD
	stroke.start = Time.get_ticks_usec()
	stroke.frame = Engine.get_process_frames()
	tool.do_sphere(center, RADIUS)
	strokes.append(stroke)


# Whether one of the 27 blocks has another mesh than at the stroke. A block
# without a mesh at the stroke, or one that left since, is not watched: the
# flight brings its mesh, not the stroke. The block of the stroke itself is,
# its first mesh may be what the stroke made.
func _shown(stroke: Stroke) -> bool:
	for index in 27:
		# Untyped: a typed variable refuses a freed instance with a script error.
		var node = stroke.nodes[index]
		if node != null and not is_instance_valid(node):
			node = null
			stroke.nodes[index] = node
		if node == null:
			if index != CENTER:
				continue
			node = terrain.get_node_or_null(stroke.paths[index])
			stroke.nodes[index] = node
		if node != null and node.mesh != stroke.meshes[index]:
			return true
	return false


func _report(phase: String, p: Dictionary) -> void:
	# The quota line comes before the `PROBE` line, read as the phase has calmed, and the line of the plan waits after it.
	if quota:
		_report_quota(p)
	# The time to calm counts from the arrival, the teleport or the last frame of the flight.
	var calm := maxi(0, p.busy - maxi(p.start, p.moved)) * .001
	# The pool's count is read from the pool: with --threads=0 it is the automatic one.
	var pool: Dictionary = VoxelEngine.get_stats().thread_pools.general
	# A phase without a publication has no price for one.
	var per_op: float = float(p.publish_sum) / p.ops if p.ops > 0 else 0.0
	var per_upload: float = float(p.upload_sum) / p.uploads if p.uploads > 0 else 0.0
	# What the meshes of the calm terrain reserve, and what its pool keeps for reuse.
	var statistics: Dictionary = terrain.get_statistics()
	# What the stream waited since the terrain began, counted at the end of the phase.
	var stream_starved: int = statistics["stream_starved_updates"]
	var stream_starved_run: int = statistics["longest_stream_starved_run"]
	# What the workers loaded, meshed and spent in the phase.
	var loaded: int = int(statistics["blocks_loaded"]) - p.loaded
	var meshed: int = int(statistics["meshes_built"]) - p.meshed
	var load_usec: int = int(statistics["load_task_usec"]) - p.load_usec
	var mesh_usec: int = int(statistics["mesh_task_usec"]) - p.mesh_usec
	# What the threads of the pool spent in the phase, and the most that waited in its queue.
	var parked: int = int(statistics["runner_parked_usec"]) - p.parked
	var dispatch: int = int(statistics["runner_dispatch_usec"]) - p.dispatch
	var runner_task: int = int(statistics["runner_task_usec"]) - p.runner_task
	var queue_max: int = maxi(p.queue_max, int(statistics["queue_max"]))
	_report_plan_waits(p, statistics)
	print("PROBE %s max_fps=%d budget=%d budget_msec=%d threads=%d profile=%s retain=%d hardware_threads=%d pool_threads=%d calm_ms=%.1f worst_ms=%.1f over18=%d over25=%d probe_us=%d publish_usec_max=%d publish_usec_sum=%d render_ops=%d render_uploads=%d publish_usec_op=%.0f publish_usec_upload=%.0f resident_mesh_bytes=%d retained_mesh_bytes=%d stream_starved_updates=%d longest_stream_starved_run=%d blocks_loaded=%d meshes_built=%d load_usec=%d mesh_usec=%d runner_parked_usec=%d runner_dispatch_usec=%d runner_task_usec=%d queue_max=%d publish_collider_usec_sum=%d publish_collider_usec_max=%d publish_free_usec_sum=%d publish_free_usec_max=%d publish_array_usec_sum=%d publish_array_usec_max=%d" % [
		phase, Engine.max_fps, budget, budget_msec, threads, profile, int(retaining), VoxelEngine.get_hardware_threads(), int(pool.thread_count),
		calm, p.worst * .001, p.over18, p.over25, p.probe, p.publish, p.publish_sum, p.ops, p.uploads,
		per_op, per_upload, int(statistics["resident_mesh_bytes"]), int(statistics["retained_mesh_bytes"]),
		stream_starved, stream_starved_run, loaded, meshed, load_usec, mesh_usec,
		parked, dispatch, runner_task, queue_max,
		p.collider, p.collider_max, p.free, p.free_max, p.array, p.array_max])


# The lines of a file of /proc or /sys, which declares no size and is read
# line by line to its end. Empty without the file, which is asked for before
# it is opened: the engine is never pointed at a file that is not there, so
# nothing is printed for one.
func _read_lines(path: String) -> PackedStringArray:
	var lines := PackedStringArray()
	if path.is_empty() or not FileAccess.file_exists(path):
		return lines
	var file := FileAccess.open(path, FileAccess.READ)
	if file == null:
		return lines
	while not file.eof_reached():
		lines.append(file.get_line())
	return lines


# The cpu.stat of the cgroup of the process: /proc/self/cgroup names the
# cgroup in its line `0::<path>`, which is a file under /sys/fs/cgroup. Empty
# without such a line. The root of the hierarchy is `/`, where the file is
# the mount's own.
func _quota_path() -> String:
	for line in _read_lines("/proc/self/cgroup"):
		if line.begins_with("0::"):
			return "/sys/fs/cgroup%s/cpu.stat" % line.trim_prefix("0::").strip_edges().trim_suffix("/")
	return ""


# The three quota fields of the cpu.stat of the cgroup, as the group has
# counted them since it began. Empty without the file, without a reading of it
# or without one of the three, which the line then calls unavailable.
func _cpu_stat() -> Dictionary:
	var counted := {}
	for line in _read_lines(quota_path):
		var field := line.get_slice(" ", 0)
		var value := line.get_slice(" ", 1)
		if field in QUOTA_FIELDS and value.is_valid_int():
			counted[field] = int(value)
	if counted.size() < QUOTA_FIELDS.size():
		return {}
	return counted


# The line of the quota before the `PROBE` line of a phase: how much the
# cgroup was throttled from the first frame of the phase to the frame it calmed
# on. The phase is named as its `PROBE` line names it, and a step of the ladder
# as its trace does, `sweep<speed>`. Without a reading at either end the line
# says so, and the probe goes on.
func _report_quota(p: Dictionary) -> void:
	var phase: String = p.trace
	var before: Dictionary = p.quota
	var after := _cpu_stat()
	if before.is_empty() or after.is_empty():
		print("PROBE quota %s unavailable" % phase)
		return
	print("PROBE quota %s nr_periods=%d nr_throttled=%d throttled_usec=%d" % [phase,
		int(after["nr_periods"]) - int(before["nr_periods"]), int(after["nr_throttled"]) - int(before["nr_throttled"]),
		int(after["throttled_usec"]) - int(before["throttled_usec"])])


# The line of the plan waits before the `PROBE` line of a phase, after the
# quota line: how many updates stood waiting for a plan the planner thread
# was asked for on an empty pool from the first frame of the phase to the
# frame it calmed on, how many of them got the plan within the wait, and how
# long they stood waiting, in microseconds, in all and at the longest. The
# phase is named as the quota line names it.
func _report_plan_waits(p: Dictionary, statistics: Dictionary) -> void:
	print("PROBE planwaits %s waits=%d hits=%d usec_sum=%d usec_max=%d" % [p.trace,
		int(statistics["plan_wait_count"]) - p.plan_waits, int(statistics["plan_wait_hits"]) - p.plan_hits,
		int(statistics["plan_wait_usec_sum"]) - p.plan_wait_sum, p.plan_wait_max])


func _print_stroke(stroke: Stroke) -> void:
	# What the stream waited since the terrain began, as the stroke is reported.
	var statistics: Dictionary = terrain.get_statistics()
	print("PROBE edit %s n=%d max_fps=%d budget=%d budget_msec=%d threads=%d profile=%s retain=%d mode=%s editable=%d outside=%d left=%d frames=%d ms=%.1f stream_starved_updates=%d longest_stream_starved_run=%d" % [
		stroke.phase, stroke.index + 1, Engine.max_fps, budget, budget_msec, threads, profile, int(retaining),
		"none" if stroke.mode.is_empty() else stroke.mode, int(stroke.editable), stroke.outside,
		int(stroke.left), stroke.frames, stroke.msec,
		int(statistics["stream_starved_updates"]), int(statistics["longest_stream_starved_run"])])


# The trace file closed, which puts what was written on the disk: before the
# probe quits, and before it is ended where it stands.
func _close_trace() -> void:
	if trace != null:
		trace.close()
		trace = null
