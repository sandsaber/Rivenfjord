extends SceneTree
## Opt-in experiment only. No shader import or changes to the game renderer.
## Run with a native RivenVolume build. See rust/docs/COMPUTE_PROBE.md.

const RUNS := 5
const SCALE := Vector3(1.0, 1.14, 0.93)
const PITCHES := [0.085, 0.052]
const Baker = preload("res://addons/rivenfjord/fracture_compute.gd")
const MAX_POINTS := Baker.MAX_POINTS
const MAX_TRIANGLES := Baker.MAX_TRIANGLES
const TOLERANCE_CELLS := 1.0 / 256.0 + 0.00005
var _baker := Baker.new()
var _report := {"status": "failed", "cases": [], "godot": Engine.get_version_info().string}


func _initialize() -> void:
	_run.call_deferred()


func _finish(code: int, reason := "") -> void:
	_baker.close()
	if not reason.is_empty():
		_report.reason = reason
	print("COMPUTE_PROBE ", JSON.stringify(_report, "", true, true))
	quit(code)


# Read only the bounded raw LZ4 block in a freshly produced RVT1 record.
# Verification and decompression are outside both sets of timings.
static func unpack_reference(data: PackedByteArray, points: int) -> PackedByteArray:
	var length := 31 + 2 * points
	if points <= 0 or points > MAX_POINTS or data.size() < 16 \
			or data.slice(0,4).get_string_from_ascii() != "RVT1" or data.decode_u32(12) != length:
		return PackedByteArray()
	var raw := PackedByteArray()
	raw.resize(length)
	var src := 16
	var dst := 0
	while src < data.size():
		var token := data[src]
		src += 1
		var literals := token >> 4
		if literals == 15:
			while true:
				if src >= data.size():
					return PackedByteArray()
				var more := data[src]
				src += 1
				literals += more
				if more < 255:
					break
		if src + literals > data.size() or dst + literals > length:
			return PackedByteArray()
		for i in literals:
			raw[dst + i] = data[src + i]
		src += literals
		dst += literals
		if src == data.size():
			break
		if src + 2 > data.size():
			return PackedByteArray()
		var offset := data.decode_u16(src)
		src += 2
		if offset == 0 or offset > dst:
			return PackedByteArray()
		var run := 4 + (token & 15)
		if run == 19:
			while true:
				if src >= data.size():
					return PackedByteArray()
				var more := data[src]
				src += 1
				run += more
				if more < 255:
					break
		if dst + run > length:
			return PackedByteArray()
		for i in run:
			raw[dst + i] = raw[dst + i - offset]
		dst += run
	return raw if dst == length else PackedByteArray()


static func torus_models() -> Array[ArrayMesh]:
	var torus := TorusMesh.new()
	torus.inner_radius = 0.4
	torus.outer_radius = 1.08
	torus.rings = 24
	torus.ring_segments = 12
	var meshes: Array[ArrayMesh] = []
	for i in RUNS:
		var arrays := torus.get_mesh_arrays()
		# Distinct source fingerprint, identical geometry for each cold trial.
		var uv: PackedVector2Array = arrays[Mesh.ARRAY_TEX_UV]
		uv[0] += Vector2(i * 0.125, 0)
		arrays[Mesh.ARRAY_TEX_UV] = uv
		var model := ArrayMesh.new()
		model.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
		meshes.append(model)
	return meshes


func _cpu(meshes: Array[ArrayMesh], pitch: float, row: Dictionary) -> PackedByteArray:
	row.cpu_miss_us = []
	row.cpu_hit_us = []
	var raw := PackedByteArray()
	for model in meshes:
		for cached in [false, true]:
			var field = ClassDB.instantiate("RivenVolume")
			var start := Time.get_ticks_usec()
			var ok: bool = field.prepare(model, SCALE, pitch, 0, false, false) and field.poll() == 1
			var elapsed := Time.get_ticks_usec() - start
			if not ok:
				_report.reason = field.error_message()
				return PackedByteArray()
			var stats: Dictionary = field.stats()
			if stats.cache_hit != cached:
				_report.reason = "Unexpected cache state"
				return PackedByteArray()
			if cached:
				row.cpu_hit_us.append(elapsed)
			else:
				row.cpu_miss_us.append(elapsed)
			var dims: Vector3i = stats.size
			var points := dims.x * dims.y * dims.z
			var block := unpack_reference(field.prepared_data(), points)
			if block.is_empty() or Vector3i(block.decode_u16(8), block.decode_u16(10), block.decode_u16(12)) != dims:
				_report.reason = "Unsupported native template layout"
				return PackedByteArray()
			if raw.is_empty():
				raw = block
				row.grid = [dims.x, dims.y, dims.z]
				row.points = points
				row.solid = field.solid_count()
				row.pitch = raw.decode_float(15)
				var inside := 0
				for i in points:
					inside += int(raw.decode_s16(31 + 2 * i) < 0)
				if inside == 0 or inside == points or inside != row.solid:
					_report.reason = "Invalid CPU reference field"
					return PackedByteArray()
			elif block.slice(8) != raw.slice(8):
				_report.reason = "Source variants changed the reference grid"
				return PackedByteArray()
	return raw


func _check(values: PackedFloat32Array, raw: PackedByteArray, row: Dictionary) -> bool:
	if values.size() != row.points:
		_report.reason = "Truncated compute result"
		return false
	var max_error := 0.0
	var signs := 0
	for i in values.size():
		var d := values[i]
		if not is_finite(d):
			_report.reason = "Non-finite computed distance"
			return false
		var q := raw.decode_s16(31 + 2 * i)
		signs += int((q < 0) != (d < 0.0))
		max_error = maxf(max_error, absf(absf(d) - absf(q / 256.0)))
	row.max_error_cells = maxf(row.get("max_error_cells", 0.0), max_error)
	row.sign_errors = maxi(row.get("sign_errors", 0), signs)
	if signs > 0 or max_error > TOLERANCE_CELLS:
		_report.reason = "GPU field disagrees with RivenVolume"
		return false
	return true


func _gpu(model: ArrayMesh, row: Dictionary, raw: PackedByteArray) -> bool:
	var size := Vector3i(row.grid[0], row.grid[1], row.grid[2])
	var origin := Vector3(raw.decode_float(19), raw.decode_float(23), raw.decode_float(27))
	row.gpu = []
	for i in RUNS + 1:
		var start := Time.get_ticks_usec()
		var faces := Transform3D(Basis.from_scale(SCALE), Vector3.ZERO) * model.get_faces()
		var pack := Time.get_ticks_usec() - start
		var result := _baker.sample(faces, origin, row.pitch, size)
		var timing := _baker.stats()
		if result.is_empty():
			_report.reason = timing.reason
			if timing.reason == "Cannot create local RenderingDevice":
				_report.status = "cpu_only"
			return false
		if i == 0:
			row.buffers_us = timing.buffers_us
			if not _report.has("device"):
				_report.device = timing.device
				_report.device_us = timing.device_us
				_report.pipeline_us = timing.pipeline_us
		row.gpu.append({"pack_upload_us": pack + timing.pack_upload_us,
			"dispatch_sync_us": timing.dispatch_sync_us, "readback_us": timing.readback_us,
			"total_us": pack + timing.gpu_total_us})
		if not _check(result, raw, row):
			return false
	return true


func _run() -> void:
	if not ClassDB.class_exists("RivenVolume"):
		_finish(1, "Missing RivenVolume extension")
		return
	var meshes := torus_models()
	var triangles := floori(meshes[0].get_faces().size() / 3.0)
	if triangles <= 0 or triangles > MAX_TRIANGLES:
		_finish(1, "Unexpected torus size")
		return
	var references: Array[PackedByteArray] = []
	for pitch in PITCHES:
		var row := {"triangles": triangles}
		_report.cases.append(row)
		var raw := _cpu(meshes, pitch, row)
		if raw.is_empty():
			_finish(1)
			return
		references.append(raw)
	var cpu_only := OS.get_cmdline_user_args().has("--cpu-only")
	if cpu_only or not _baker.available():
		_report.status = "cpu_only"
		_finish(0 if cpu_only else 2, "CPU-only request" if cpu_only else "Hardware RenderingDevice unavailable")
		return
	_report.driver = RenderingServer.get_current_rendering_driver_name()
	for i in references.size():
		if not _gpu(meshes[0], _report.cases[i], references[i]):
			_finish(2 if _report.status == "cpu_only" else 1)
			return
	_report.status = "pass"
	_finish(0)
