extends RefCounted
## Wall intervals and the two viewport timers are collected every frame.
## Engine counters and Linux device files are sampled twice a second. A
## sample also says what divides RSS: what Godot's allocator accounts, the
## bytes the meter keeps for itself (part of the former) and the threads.

const INTERVAL := 500000
## Sampler rows built and freed once to learn what one keeps.
const ROWS_MEASURED := 128

var frames := PackedFloat32Array()
var gpu := PackedFloat32Array()
var cpu := PackedFloat32Array()
var samples := []
var begin_us := 0
var _viewport: RID
var _first_draw := 0
var _last_us := 0
var _sample_us := 0
var _sample_index := 0
var _previous_cpu := PackedInt64Array()
var _host_cpus := 0
var _gpu_file := ""
var _software := false
var _slow := 0
var _phase := ""
var _phases := []
var _phase_start := 0
var _initial_terrain := {}
var _initial_workers := {}
var _row_bytes := 0

# From the first physics_frame to process_frame. Includes script callbacks,
# simulation and waits in that window. Render timers can overlap this interval.
class PhysicsFrames:
	var _start := -1
	var _steps := 0
	var _elapsed := 0
	var by_steps := {}
	var over_50 := {}

	func _physics() -> void:
		tick(Time.get_ticks_usec())

	func _process() -> void:
		end_ticks(Time.get_ticks_usec())

	func tick(now: int) -> void:
		if _start < 0:
			_start = now
		_steps += 1

	func end_ticks(now: int) -> void:
		if _start >= 0:
			_elapsed += now - _start
			_start = -1

	func _add(bucket: Dictionary, frame_us: int) -> void:
		if bucket.is_empty():
			bucket.merge({"frames": 0, "steps": 0, "frame_us": 0, "physics_window_us": 0,
				"max_frame_us": 0, "max_physics_window_us": 0})
		bucket.frames += 1
		bucket.steps += _steps
		bucket.frame_us += frame_us
		bucket.physics_window_us += _elapsed
		bucket.max_frame_us = maxi(bucket.max_frame_us, frame_us)
		bucket.max_physics_window_us = maxi(bucket.max_physics_window_us, _elapsed)

	func record(frame_us: int) -> void:
		if not by_steps.has(_steps):
			by_steps[_steps] = {}
		_add(by_steps[_steps], frame_us)
		if frame_us > 50000:
			_add(over_50, frame_us)
		_steps = 0
		_elapsed = 0


var _physics_frames := PhysicsFrames.new()


func configure(view: Viewport, card: String) -> void:
	_viewport = view.get_viewport_rid()
	RenderingServer.viewport_set_measure_render_time(_viewport, true)
	# /proc/stat includes the entire host even if this process has CPU affinity.
	var proc := FileAccess.open("/proc/stat", FileAccess.READ)
	if proc:
		proc.get_line()
		while proc.get_line().begins_with("cpu"):
			_host_cpus += 1
	_software = RenderingServer.get_video_adapter_type() == RenderingDevice.DEVICE_TYPE_CPU
	if _software:
		return
	var drm := DirAccess.open("/sys/class/drm")
	if not drm:
		return
	var candidates := []
	for device in drm.get_directories():
		if not device.begins_with("card") or not device.substr(4).is_valid_int():
			continue
		var path := "/sys/class/drm/%s/device/gpu_busy_percent" % device
		if (card.is_empty() or card == device) and FileAccess.file_exists(path):
			candidates.append(path)
	# Reading an arbitrary adapter would misattribute another GPU's load.
	if candidates.size() == 1:
		_gpu_file = candidates[0]


func calibrate(world) -> void:
	# The sampler's own rows are the meter's storage as well. What one keeps
	# is measured in Godot's accounting before the trial's clock starts: in
	# the trial, what the paging threads allocate blurs such a difference.
	var rows := []
	var before := OS.get_static_memory_usage()
	for i in ROWS_MEASURED:
		rows.append(_row(world, 0, "edit"))
	_row_bytes = (OS.get_static_memory_usage() - before) / ROWS_MEASURED


## Bytes the meter keeps: the timing arrays and the sampler rows so far.
func storage_bytes() -> int:
	return (frames.size() + gpu.size() + cpu.size()) * 4 + samples.size() * _row_bytes


func begin(world, now: int) -> void:
	begin_us = now
	_last_us = now
	world.get_tree().physics_frame.connect(_physics_frames._physics)
	world.get_tree().process_frame.connect(_physics_frames._process)
	_first_draw = Engine.get_frames_drawn()
	_initial_terrain = world.terrain.get_statistics()
	_initial_workers = RivenVolume.worker_stats()
	_sample(world, now, "start")


func frame(world, now: int, phase: String) -> void:
	var elapsed := (now - _last_us) * .001
	_physics_frames.record(now - _last_us)
	_last_us = now
	if _phase != phase:
		_end_phase()
		_phase = phase
	frames.append(elapsed)
	_slow += int(elapsed > 1000.0 / 60.0)
	var gpu_ms := RenderingServer.viewport_get_measured_render_time_gpu(_viewport)
	var cpu_ms := RenderingServer.viewport_get_measured_render_time_cpu(_viewport)
	if gpu_ms > 0:
		gpu.append(gpu_ms)
	if cpu_ms > 0:
		cpu.append(cpu_ms)
	if now - _sample_us >= INTERVAL:
		_sample(world, now, phase)


func _end_phase() -> void:
	if _phase_start < frames.size():
		_phases.append({"phase": _phase, "first_frame": _phase_start, "frames": frames.size() - _phase_start})
	_phase_start = frames.size()


static func _line(path: String) -> String:
	if path.is_empty():
		return ""
	var file := FileAccess.open(path, FileAccess.READ)
	return file.get_line() if file else ""


func _cpu_load(row: Dictionary) -> void:
	# The first eight kernel counts exclude duplicate guest times.
	var total := _line("/proc/stat").split(" ", false)
	var process := _line("/proc/self/stat")
	if total.size() < 9 or not process.contains(") "):
		return
	var fields := process.substr(process.rfind(") ") + 2).split(" ", false)
	if fields.size() < 13:
		return
	var ticks := 0
	for i in range(1, 9):
		ticks += total[i].to_int()
	var idle := total[4].to_int() + total[5].to_int()
	var used := fields[11].to_int() + fields[12].to_int()
	if not _previous_cpu.is_empty():
		var elapsed := ticks - _previous_cpu[0]
		if elapsed > 0:
			row.cpu_pct = 100.0 * (1.0 - float(idle - _previous_cpu[1]) / elapsed)
			if _host_cpus:
				row.process_core_pct = 100.0 * _host_cpus * (used - _previous_cpu[2]) / elapsed
	_previous_cpu = PackedInt64Array([ticks, idle, used])


func _row(world, now: int, phase: String) -> Dictionary:
	var view: Viewport = world.get_viewport()
	var engine: Dictionary = VoxelEngine.get_stats()
	var terrain: Dictionary = world.terrain.get_statistics()
	return {
		"s": (now - begin_us) * .000001, "phase": phase,
		"video_bytes": RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_VIDEO_MEM_USED),
		"draw_calls": RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_TOTAL_DRAW_CALLS_IN_FRAME),
		"draw_objects": RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_TOTAL_OBJECTS_IN_FRAME),
		"visible_primitives": view.get_render_info(Viewport.RENDER_INFO_TYPE_VISIBLE, Viewport.RENDER_INFO_PRIMITIVES_IN_FRAME),
		"shadow_primitives": view.get_render_info(Viewport.RENDER_INFO_TYPE_SHADOW, Viewport.RENDER_INFO_PRIMITIVES_IN_FRAME),
		"objects": int(Performance.get_monitor(Performance.OBJECT_COUNT)),
		"orphans": int(Performance.get_monitor(Performance.OBJECT_ORPHAN_NODE_COUNT)),
		"physics_active": int(Performance.get_monitor(Performance.PHYSICS_3D_ACTIVE_OBJECTS)),
		"physics_pairs": int(Performance.get_monitor(Performance.PHYSICS_3D_COLLISION_PAIRS)),
		"resident_blocks": world.terrain.debug_get_data_block_count(),
		"mesh_blocks": world.terrain.get_mesh_block_count(),
		"loads": terrain.blocks_loaded, "unloads": terrain.blocks_unloaded,
		"meshes": terrain.meshes_built, "tasks": engine.thread_pools.general.tasks,
		"workers": engine.thread_pools.general.active_threads,
		"destruction": RivenVolume.worker_stats(),
		"fortress": world.fortress.stats()
	}


func _sample(world, now: int, phase: String) -> void:
	var row := _row(world, now, phase)
	# What Godot accounts and what the meter keeps for itself, both as bytes;
	# the thread count comes with the status file below.
	row.static_bytes = OS.get_static_memory_usage()
	row.meter_bytes = storage_bytes()
	if now > _sample_us and frames.size() > _sample_index:
		row.fps = (frames.size() - _sample_index) * 1000000.0 / (now - _sample_us)
	_sample_index = frames.size()
	_sample_us = now
	_cpu_load(row)
	var busy := _line(_gpu_file)
	if busy.is_valid_int():
		row.gpu_pct = busy.to_int()
	var proc := FileAccess.open("/proc/self/status", FileAccess.READ)
	if proc:
		while not proc.eof_reached():
			var line := proc.get_line()
			if line.begins_with("VmRSS:"):
				row.rss_bytes = line.get_slice(":", 1).to_int() * 1024
			elif line.begins_with("VmHWM:"):
				row.peak_rss_bytes = line.get_slice(":", 1).to_int() * 1024
			elif line.begins_with("VmSwap:"):
				row.swap_bytes = line.get_slice(":", 1).to_int() * 1024
			elif line.begins_with("RssAnon:"):
				row.rss_anon_bytes = line.get_slice(":", 1).to_int() * 1024
			elif line.begins_with("RssFile:"):
				row.rss_file_bytes = line.get_slice(":", 1).to_int() * 1024
			elif line.begins_with("RssShmem:"):
				row.rss_shmem_bytes = line.get_slice(":", 1).to_int() * 1024
			elif line.begins_with("Threads:"):
				row.threads = line.get_slice(":", 1).strip_edges().to_int()
				break
	samples.append(row)


static func quantiles(values: PackedFloat32Array) -> Array:
	if values.is_empty():
		return []
	var ordered := values.duplicate()
	ordered.sort()
	var result := []
	for p: float in [.5, .95, .99, .999, 1.0]:
		result.append(snappedf(ordered[ceili(p * ordered.size()) - 1], .0001))
	return result


static func _low(ordered: PackedFloat32Array, share: float) -> float:
	var n := ceili(share * ordered.size())
	var total := 0.0
	for i in n:
		total += ordered[-1 - i]
	return n * 1000.0 / maxf(.001, total)


func _rolling() -> int:
	# Count complete frame intervals in the second before each presentation.
	# Also inspect the instant before a presentation after a long gap.
	var count := frames.size()
	var lowest := count
	var left := 0
	var elapsed := 0.0
	var window := 0.0
	for i in count:
		elapsed += frames[i]
		window += frames[i]
		while left < i and window - frames[left] > 1000:
			window -= frames[left]
			left += 1
		if elapsed > 1000:
			lowest = mini(lowest, i - left)
	return lowest if elapsed >= 1000 else -1


# Cumulative counters include startup. Subtract the opening readings for
# throughput, but keep both snapshots for open jobs and lifetime peaks.
static func worker_window(before: Dictionary, after: Dictionary, seconds: float) -> Dictionary:
	var counts := {}
	for key in ["submitted", "completed", "panicked", "delivery_panics", "rejected_bytes",
			"rejected_full", "queue_wait_us", "execution_us", "produced_mesh_bytes",
			"taken_mesh_bytes", "discarded_mesh_bytes"]:
		counts[key] = after[key] - before[key]
	var finished: int = counts.completed + counts.panicked
	return {"start": before, "end": after, "delta": counts,
		"jobs_per_second": counts.completed / seconds if seconds > 0 else null,
		"mesh_bytes_per_second": counts.taken_mesh_bytes / seconds if seconds > 0 else null,
		"mean_queue_wait_us": float(counts.queue_wait_us) / finished if finished else null,
		"mean_execution_us": float(counts.execution_us) / finished if finished else null}


func finish(world) -> Dictionary:
	world.get_tree().physics_frame.disconnect(_physics_frames._physics)
	world.get_tree().process_frame.disconnect(_physics_frames._process)
	var last_workers := RivenVolume.worker_stats()
	_end_phase()
	# Sort work windows only after sampling stops. Preserve each collapse
	# separately so settling time does not disguise a slow structural update.
	for group in _phases:
		var times := frames.slice(group.first_frame, group.first_frame + group.frames)
		var total := 0.0
		for ms in times:
			total += ms
		group.seconds = total * .001
		group.average_fps = times.size() * 1000.0 / maxf(total, .001)
		group.frame_ms = quantiles(times)
	if _last_us - _sample_us > 50000:
		_sample(world, _last_us, _phase)
	var ordered := frames.duplicate()
	ordered.sort()
	var info := {}
	for key in ["cpu_pct", "process_core_pct", "gpu_pct", "rss_bytes", "video_bytes", "static_bytes",
			"visible_primitives", "shadow_primitives", "draw_calls", "resident_blocks",
			"mesh_blocks", "objects", "orphans", "physics_active", "physics_pairs", "tasks", "threads"]:
		var values := PackedFloat32Array()
		for sample in samples:
			if sample.has(key):
				values.append(sample[key])
		info[key] = quantiles(values)
	var terrain: Dictionary = world.terrain.get_statistics()
	var elapsed := (_last_us - begin_us) * .000001
	return {
		"adapter": RenderingServer.get_video_adapter_name(),
		"software_renderer": _software,
		"viewport": str(world.get_viewport().size), "godot": Engine.get_version_info().string,
		"cpu": OS.get_processor_name(), "logical_cpus": OS.get_processor_count(), "host_cpus": _host_cpus,
		"physics_backend": world.get_world_3d().direct_space_state.get_class(),
		"physics_windows": {"by_steps": _physics_frames.by_steps, "over_50_ms": _physics_frames.over_50},
		"godot_worker_limit": ProjectSettings.get_setting_with_override("threading/worker_pool/max_threads"),
		"gpu_utilization_file": _gpu_file, "vsync_mode": DisplayServer.window_get_vsync_mode(),
		"max_fps": Engine.max_fps, "wall_seconds": elapsed, "frames": frames.size(),
		"meter_bytes": storage_bytes(), "sample_row_bytes": _row_bytes,
		"drawn": Engine.get_frames_drawn() - _first_draw,
		"average_fps": frames.size() / maxf(elapsed, .000001),
		"one_percent_low": _low(ordered, .01), "point_one_percent_low": _low(ordered, .001),
		"lowest_rolling_1s_fps": _rolling(), "over_16_67ms": _slow,
		"frame_ms_p50_p95_p99_p999_max": quantiles(frames),
		"gpu_ms_p50_p95_p99_p999_max": quantiles(gpu), "gpu_samples": gpu.size(),
		"render_cpu_ms_p50_p95_p99_p999_max": quantiles(cpu), "render_cpu_samples": cpu.size(),
		"sample_p50_p95_p99_p999_max": info, "phases": _phases,
		"loads_per_second": (terrain.blocks_loaded - _initial_terrain.blocks_loaded) / maxf(elapsed, .001),
		"meshes_per_second": (terrain.meshes_built - _initial_terrain.meshes_built) / maxf(elapsed, .001),
		"blocks_loaded": terrain.blocks_loaded - _initial_terrain.blocks_loaded,
		"blocks_unloaded": terrain.blocks_unloaded - _initial_terrain.blocks_unloaded,
		"meshes_built": terrain.meshes_built - _initial_terrain.meshes_built,
		"destruction": worker_window(_initial_workers, last_workers, elapsed),
		"stats": terrain, "samples": samples
	}
