extends SceneTree
## Linux x86-64, standard precision. Digests came from the dense release
## at 98d6c9b2 in Godot 4.7.2. Each covers 24 commands and all their outputs.
const SIZES := [Vector3(5.75, 4.25, 3.75), Vector3(10, 6, 2.25), Vector3(8.5, 4.75, 5.75)]
const EXPECTED := [
	"7568d2b73681888a86912af72f9d05acef6c362bdd55ac9e0f7c93f52b61b3d0",
	"b62407dedb544f069231d7f6a06e52b05c8eaa6ac6aa06e4d9ee3fb21fc1a99b",
	"3a3f0e8fb062c4fdff662bc3e486d24330fbb16ac099d7f30d80ad12d8f91460",
	"0e2dc750043dbe70b3207431f81eb837ac10b7f4cc974ab7ed0e3dbec908c946",
	"5fb10b9b80eb942f412c8ef2bd52f12812d597db1909209aa9e89a352182647f",
	"5d9b84a842f8189e5c14ecf7defb16cfa4726d05b9b2395b0e31aacea5984e92",
]
var _rng := RandomNumberGenerator.new()
var _stamp := BoxMesh.new()
var _fragments := 0
var _triangles := 0


func _initialize() -> void:
	if DisplayServer.get_name() != "headless":
		quit(2)
		return
	_run.call_deferred()


func _digest(field: RivenVolume) -> String:
	var h := HashingContext.new()
	h.start(HashingContext.HASH_SHA256)
	h.update(field.delta())
	h.update(var_to_bytes([field.stats().size, field.solid_count(), field.mass_boxes(15)]))
	for tile in field.take_tiles(field.tiles_left(), true):
		h.update(var_to_bytes([tile.coord, tile.slots]))
		if tile.mesh:
			var faces: PackedVector3Array = tile.faces
			_triangles += floori(faces.size() / 3.0)
			h.update(faces.to_byte_array())
			for surface in tile.mesh.get_surface_count():
				h.update(var_to_bytes(tile.mesh.surface_get_arrays(surface)))
	for piece in field.take_fragments():
		_fragments += 1
		h.update(_digest(piece).to_utf8_buffer())
	return h.finish().hex_encode()


func _edit(field: RivenVolume, step: int, size: Vector3) -> int:
	var center := Vector3(_rng.randf_range(-0.45, 0.45), _rng.randf_range(-0.44, 0.44),
		_rng.randf_range(-0.37, 0.37)) * size
	var extent := Vector3.ONE * _rng.randf_range(0.13, 0.74)
	var end := center + Vector3(0.1, 0.45, -0.75)
	var shape := step % 4
	var operation: int = [0, 1, 0, 2, 1][step % 5]
	if step >= 20:
		# Three horizontal cuts and one vertical cut leave thin overlapping crops.
		center = Vector3(0, (step - 21) * 0.75, 0)
		shape = 1
		extent = Vector3(0.18, size.y, size.z) if step == 23 else Vector3(size.x, 0.18, size.z)
		operation = 0
	return field.edit(operation, shape, center, extent, end, 1 + step % 6, _stamp if shape == 3 else null)


func _case(mode: int, size: Vector3) -> String:
	var mesh := BoxMesh.new()
	mesh.size = size
	var field := RivenVolume.new()
	if not field.prepare(mesh, Vector3(1, 1, -1), 0.25, 2, false, false) or field.poll() != 1:
		return ""
	if not field.set_mode(mode):
		return ""
	field.invalidate_all()
	var clean := field.fork_edit()
	if not clean:
		return ""
	var log := ""
	for step in 24:
		if step == 20:
			field = clean.fork_edit()
		if step == 15 and not field.set_mode(1 - mode):
			return ""
		var previous := field.fork_edit()
		var saved := field.delta()
		var changed := _edit(field, step, size)
		if changed < 0 or not previous or previous.delta() != saved:
			return ""
		if not field.rebuild(false, 4 if step == 23 else -1, 12, 4, []) or field.poll() != 1:
			return ""
		var digest := _digest(field)
		var replay := clean.fork_delta(field.delta())
		if not replay or replay.delta() != field.delta() or replay.solid_count() != field.solid_count():
			return ""
		log += "%d %d %d %s\n" % [step, changed, field.solid_count(), digest]
	return log.sha256_text()


func _run() -> void:
	_rng.seed = 310453
	for mode in 2:
		for i in SIZES.size():
			var digest := _case(mode, SIZES[i])
			if digest != EXPECTED[mode * SIZES.size() + i]:
				push_error("Replay mismatch for mode %d, size %s. Got %s" % [mode, SIZES[i], digest])
				quit(1)
				return
	if _fragments != 36 or _triangles != 485316:
		push_error("Unexpected fragment or triangle count")
		quit(1)
		return
	print("VOLUME REPLAY PASS 144 commands, ", _fragments, " fragments, ", _triangles, " triangles")
	quit()
