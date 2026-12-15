extends SceneTree
## Compare the final serialized bake with the ordinary CPU template. Use
## --require-gpu after -- to treat missing hardware as a failed check.
const Baker = preload("res://addons/rivenfjord/fracture_compute.gd")
const Probe = preload("res://tools/compute_probe.gd")
var _source := MeshInstance3D.new()
var _baker := Baker.new()
var _report := {"cases": [], "status": "failed"}


func _initialize() -> void:
	_run.call_deferred()


func _finish(reason := "") -> void:
	_baker.close()
	_source.free()
	if reason.is_empty():
		_report.status = "pass"
	else:
		_report.reason = reason
	print("COMPUTE_CHECK ", JSON.stringify(_report, "", true, true))
	quit(0 if reason.is_empty() else 1)


func _compare(cpu: PackedByteArray, actual: PackedByteArray, points: int, row: Dictionary) -> String:
	var reference := Probe.unpack_reference(cpu, points)
	var output := Probe.unpack_reference(actual, points)
	if reference.is_empty() or output.is_empty() or reference.slice(0, 31) != output.slice(0, 31):
		return "Template layout or source fingerprint mismatch"
	var max_difference := 0
	for i in points:
		var offset := 31 + 2 * i
		var a := reference.decode_s16(offset)
		var b := output.decode_s16(offset)
		if (a < 0) != (b < 0):
			return "Wrong sign at sample %d" % i
		max_difference = maxi(max_difference, absi(a-b))
	row.max_quanta = maxi(row.max_quanta, max_difference)
	return "" if max_difference <= 1 else "Distance error exceeds one quantum"


func _case(label: String, models: Array, scale: Vector3, pitch: float) -> String:
	var row := {"model": label, "cpu_template_us": [], "bakes": [], "max_quanta": 0}
	_report.cases.append(row)
	_source.scale = scale
	var first := PackedByteArray()
	for i in models.size() + 1:
		_source.mesh = models[i % models.size()]
		var cpu := PackedByteArray()
		if i < models.size():
			var native = ClassDB.instantiate("RivenVolume")
			var start := Time.get_ticks_usec()
			if not native.prepare(_source.mesh, scale, pitch, 0, false, false) or native.poll() != 1:
				return "CPU reference failed. " + native.error_message()
			cpu = native.prepared_data()
			row.cpu_template_us.append(Time.get_ticks_usec() - start)
			if native.stats().cache_hit:
				return "Unexpected CPU template cache hit"
			var size: Vector3i = native.stats().size
			row.points = size.x * size.y * size.z
			if i == 0:
				first = cpu
		else:
			cpu = first
		var result := _baker.bake_resource(_source, pitch, 0, false)
		var timing := _baker.stats()
		row.bakes.append(timing)
		if not result or timing.backend != ("gpu" if _report.hardware else "cpu"):
			return "Unexpected bake backend. " + timing.reason
		var error := _compare(cpu, result.data, row.points, row)
		if not error.is_empty():
			return error
		var loaded = ClassDB.instantiate("RivenVolume")
		if not loaded.load_prepared(_source.mesh, scale, result.data) or loaded.poll() != 1:
			return "Could not reload template. " + loaded.error_message()
	return ""


func _run() -> void:
	if not ClassDB.class_exists("RivenVolume"):
		_finish("RivenVolume unavailable")
		return
	root.add_child(_source)
	_report.hardware = _baker.available()
	if not _report.hardware and OS.get_cmdline_user_args().has("--require-gpu"):
		_finish("Hardware rendering device required")
		return
	var meshes := Probe.torus_models()
	for pitch in Probe.PITCHES:
		var error := _case("torus", meshes, Probe.SCALE, pitch)
		if not error.is_empty():
			_finish(error)
			return
	var cylinder := CylinderMesh.new()
	cylinder.radial_segments = 24
	cylinder.rings = 2
	var problem := _case("reflected cylinder", [cylinder], Vector3(-1.25, 1, 0.75), 0.11)
	if problem.is_empty():
		problem = _case("box", [BoxMesh.new()], Vector3.ONE, 0.125)
	if not problem.is_empty():
		_finish(problem)
		return
	# A valid object outside the compute limit still takes the CPU path.
	var large := BoxMesh.new()
	large.size = Vector3(4, 3, 1)
	_source.mesh = large
	var fallback := _baker.bake_resource(_source, 0.05, 0, false)
	_report.fallback = _baker.stats()
	if not fallback or _report.fallback.backend != "cpu" or _report.fallback.reason.is_empty():
		_finish("Missing CPU fallback")
		return
	# An open sheet bakes to the solid behind its drawn side, on either path.
	_source.mesh = PlaneMesh.new()
	var sheet := _case("open sheet", [_source.mesh], Vector3.ONE, 0.1)
	if not sheet.is_empty():
		_finish(sheet)
		return
	_finish()
