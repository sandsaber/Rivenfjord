extends SceneTree
## Verify asynchronous worker and pending geometry counters in a fresh process.
const Metrics = preload("res://tools/coast_bench_metrics.gd")
const COUNT := 12
var broken := false


func _initialize() -> void:
	_run.call_deferred()


func _check(ok: bool, label: String) -> void:
	if not ok:
		push_error(label)
		broken = true


func _read() -> Dictionary:
	var s := RivenVolume.worker_stats()
	_check(s.submitted == s.completed + s.panicked + s.queued + s.running, "Job accounting mismatch")
	_check(s.produced_mesh_bytes == s.pending_mesh_bytes + s.taken_mesh_bytes
		+ s.discarded_mesh_bytes, "Lost or duplicated mesh payload")
	_check(s.pending_mesh_bytes <= s.peak_pending_mesh_bytes and s.running <= s.threads
		and s.queued <= 32 and s.input_bytes <= 256 * 1024 * 1024, "Exceeded pool bounds")
	return s


func _wait(fields: Array) -> void:
	while true:
		var done := true
		for field in fields:
			var status: int = field.poll()
			if status < 0:
				_check(false, field.error_message())
				return
			done = done and status == 1
		_read()
		if done:
			return
		await process_frame


func _take(field: RivenVolume) -> int:
	var bytes := 0
	while field.tiles_left():
		for tile in field.take_tiles(3):
			var mesh: ArrayMesh = tile.mesh
			if mesh:
				for i in mesh.get_surface_count():
					var uv2 := mesh.surface_get_format(i) & Mesh.ARRAY_FORMAT_TEX_UV2
					bytes += mesh.surface_get_array_len(i) * (72 if uv2 else 64)
	return bytes


func _drop_result(field: RivenVolume) -> void:
	var local := field.fork_edit()
	local.invalidate_all()
	_check(local.rebuild(false, -1, 0, 0, []), "Synchronous rebuild failed")
	_check(local.stats().mesh_wait_us == 0 and _read().pending_mesh_bytes > 0, "Synchronous accounting")


func _check_physics_windows() -> void:
	var spans := Metrics.PhysicsFrames.new()
	spans.end_ticks(5000)
	spans.record(5000)
	spans.tick(6000)
	spans.tick(24000)
	spans.end_ticks(31000)
	spans.record(50001)
	spans.tick(70000)
	spans.tick(80000)
	spans.end_ticks(83000)
	spans.record(50000)
	_check(spans.by_steps[0].physics_window_us == 0 and spans.by_steps[0].frames == 1,
		"Zero-tick frame inherited physics work")
	_check(spans.by_steps[2].frames == 2 and spans.by_steps[2].steps == 4
		and spans.by_steps[2].physics_window_us == 38000 and spans.by_steps[2].frame_us == 100001,
		"Catch-up window must include the first tick exactly once")
	_check(spans.over_50.frames == 1 and spans.over_50.physics_window_us == 25000
		and spans.by_steps[2].max_physics_window_us == 25000, "Slow-frame accounting")


func _run() -> void:
	create_timer(30).timeout.connect(func(): quit(2))
	_check_physics_windows()
	var start := _read()
	_check(start.threads == 0 and start.submitted == 0, "A query created workers")
	var box := BoxMesh.new()
	box.size = Vector3(6, 3, 0.75)
	var fields: Array[RivenVolume] = []
	for i in COUNT:
		var field := RivenVolume.new()
		_check(field.prepare(box, Vector3.ONE, 0.125, 1, false, true), "Preparation rejected")
		fields.append(field)
	await _wait(fields)
	var initial := _read()
	_check(initial.completed == COUNT and initial.pending_mesh_bytes == 0, "Preparation counters")
	var begin := Time.get_ticks_usec()
	for field in fields:
		field.invalidate_all()
		_check(field.rebuild_impact(Vector3.BACK, Vector3.FORWARD, 0.9, 4, true, -1, 0, 4, []),
			"Impact submission rejected")
	await _wait(fields)
	var full := _read()
	_check(full.running == 0 and full.queued == 0 and full.input_bytes == 0
		and full.pending_mesh_bytes > 0 and full.completed == COUNT * 2, "Unreleased input budget")
	var bytes := 0
	for field in fields:
		var stats := field.stats()
		_check(stats.mesh_wait_us <= stats.mesh_us and stats.prepare_wait_us <= stats.prepare_us,
			"Wait exceeds total")
		var before := _read()
		var parts := field.take_fragments()
		_check(parts.size() == 4 and _read().pending_mesh_bytes == before.pending_mesh_bytes,
			"Fragment ownership transfer released geometry early")
		bytes += _take(field)
		for part in parts:
			bytes += _take(part)
		_check(_read().pending_mesh_bytes == full.pending_mesh_bytes - bytes, "Partial upload mismatch")
	var drained := _read()
	var window := Metrics.worker_window(initial, drained, (Time.get_ticks_usec() - begin) * 0.000001)
	_check(window.delta.completed == COUNT and window.delta.submitted == COUNT
		and window.delta.taken_mesh_bytes == bytes and bytes > 0 and drained.pending_mesh_bytes == 0
		and window.jobs_per_second > 0 and window.mean_execution_us > 0, "Incorrect measured interval")
	_drop_result(fields[0])
	var end := _read()
	_check(end.completed == drained.completed and end.pending_mesh_bytes == 0
		and end.discarded_mesh_bytes > drained.discarded_mesh_bytes, "Abandoned output leaked")
	# poll_wait answers as poll does, after waiting for the job: a negative
	# time waits for none, and a long one is cut at a tenth of a second.
	var waited := RivenVolume.new()
	_check(waited.prepare(box, Vector3.ONE, 0.125, 1, false, true), "Preparation rejected")
	_check(waited.poll_wait(-1) >= 0, "A negative wait did not answer like poll")
	var began := Time.get_ticks_usec()
	var state := 0
	while state == 0 and Time.get_ticks_usec() - began < 200000:
		state = waited.poll_wait(100000)
	_check(state == 1 and waited.is_ready(), "A wait did not end in a ready field")
	_check(Time.get_ticks_usec() - began <= 110000, "A wait lasted past a tenth of a second")
	_check(waited.poll_wait(1000) == 1 and waited.poll() == 1, "poll_wait after completion does not answer like poll")
	if not broken:
		print("WORKERS PASS ", JSON.stringify(window))
	quit(int(broken))
