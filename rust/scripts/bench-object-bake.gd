extends SceneTree
## Compare the asynchronous CPU path with the same meshes in two builds.
## Run with a fresh process for every trial. This probe does not render.
const SCALES := 12
const OUTPUT := "user://object-bake.json"
var _rows: Array[Dictionary] = []


func _initialize() -> void:
	if DisplayServer.get_name() != "headless":
		quit(2)
		return
	_run.call_deferred()


func _hash(data: PackedByteArray) -> String:
	var ctx := HashingContext.new()
	ctx.start(HashingContext.HASH_SHA256)
	ctx.update(data)
	return ctx.finish().hex_encode()


func _measure(mesh: Mesh, pitch: float) -> bool:
	var triangles := mesh.get_faces().size() / 3
	for i in SCALES:
		var scale := Vector3(.89 + .22 * fmod(i * .61803398875, 1.0), 1.0, 1.0)
		var reference := PackedByteArray()
		for cached in [false, true]:
			var field := RivenVolume.new()
			var start := Time.get_ticks_usec()
			if not field.prepare(mesh, scale, pitch, 0, true, true):
				push_error(field.error_message())
				return false
			var state := field.poll()
			while state == 0 and Time.get_ticks_usec() - start < 30000000:
				OS.delay_usec(100)
				state = field.poll()
			var elapsed := Time.get_ticks_usec() - start
			var stats := field.stats()
			if state != 1 or stats.cache_hit != cached or field.solid_count() < 1:
				push_error("Unexpected completion, occupancy or cache state. " + field.error_message())
				return false
			var data := field.prepared_data()
			if data.is_empty() or (cached and data != reference):
				push_error("Template data did not survive a cache hit")
				return false
			reference = data
			var size: Vector3i = stats.size
			_rows.append({"mesh":mesh.get_class(), "triangles":triangles, "pitch":pitch,
				"scale_index":i, "scale_x":scale.x, "cache_hit":cached, "elapsed_us":elapsed,
				"prepare_us":stats.prepare_us, "samples":size.x*size.y*size.z,
				"solid":field.solid_count(), "sha256":_hash(data)})
	return true


func _run() -> void:
	var model := TorusMesh.new()
	model.inner_radius = 2.1
	model.outer_radius = 4.1
	model.rings = 96
	model.ring_segments = 48
	var tube := CylinderMesh.new()
	tube.rings = 0
	tube.radial_segments = 512
	var box := BoxMesh.new()
	box.size = Vector3.ONE * 2.0
	for case in [[model, .12], [model, .18], [tube, .036], [box, .035], [box, .095]]:
		if not _measure(case[0], case[1]):
			quit(1)
			return
	var file := FileAccess.open(OUTPUT, FileAccess.WRITE)
	if not file:
		quit(1)
		return
	file.store_string(JSON.stringify({"godot":Engine.get_version_info().string,
		"cpu":OS.get_processor_name(), "headless":true, "rows":_rows}, "", true, true))
	file.close()
	print("OBJECT BAKE PASS ", _rows.size(), " preparations ", ProjectSettings.globalize_path(OUTPUT))
	quit()
