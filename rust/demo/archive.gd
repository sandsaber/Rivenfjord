extends RefCounted
## Region files own the voxel payloads. The sidecar keeps the player, cabin
## cells, fortress deltas, debris and foliage clearings. Rotate two generations so a partial write
## cannot destroy the last complete sidecar.
var directory: String
var stream := VoxelStreamRegionFiles.new()
var restored: Dictionary = {}
var serial := 0
var cuts: Array = []
var error := ""


func _numbers(values: Variant, n: int, limit: float) -> bool:
	if not values is Array or values.size() != n:
		return false
	for value in values:
		if typeof(value) not in [TYPE_INT, TYPE_FLOAT] or not is_finite(value) or absf(value)>limit:
			return false
	return true


func _valid(state: Variant, seed_value: int) -> bool:
	if not state is Dictionary or (state.get("format") != 1 and state.get("format") != 2) or state.get("seed") != seed_value:
		return false
	if state.format == 2:
		var encoded = state.get("district")
		if not encoded is String or encoded.length() > 64 * 1024 * 1024 \
				or encoded.sha256_text() != state.get("district_hash"):
			return false
		var district = JSON.parse_string(encoded)
		if not district is Dictionary or district.get("version") != 1 \
				or not district.get("objects") is Dictionary or not district.get("bodies") is Array:
			return false
		state["fortress"] = district
		state.erase("district")
		state.erase("district_hash")
	else:
		state["fortress"] = {}
	if not _numbers([state.get("serial")],1,1e15) or state.serial < 1:
		return false
	if not _numbers(state.get("pose"),5,8200) or not state.get("muted") is bool:
		return false
	if not state.get("cabin") is Dictionary or not state.cabin.get("cells") is Array:
		return false
	for cell in state.cabin.cells:
		if not _numbers(cell,4,255):
			return false
	if not state.get("cuts") is Array:
		return false
	for row in state.cuts:
		if not _numbers(row,4,8200) or row[3] <= 0 or row[3] > 6:
			return false
	return true


func open(folder: String, seed_value: int) -> void:
	directory = "user://" + folder
	if DirAccess.make_dir_recursive_absolute(directory) != OK:
		error = "Не удалось создать каталог сохранений"
	stream.directory = directory + "/terrain"
	stream.region_size_po2 = 4
	for slot in 2:
		var file := FileAccess.open(directory + "/state%d.json" % slot, FileAccess.READ)
		if not file:
			continue
		var decoder := JSON.new()
		if file.get_length() > 96 * 1024 * 1024 or decoder.parse(file.get_as_text()) != OK or not _valid(decoder.data, seed_value):
			error = "Пропущена повреждённая запись"
			continue
		var candidate: Dictionary = decoder.data
		if int(candidate.get("serial",0)) > serial:
			restored = candidate
			serial = int(candidate.serial)
	for row in restored.get("cuts", []):
		if row is Array and row.size() == 4:
			cuts.append(row)


# Only an immutable snapshot crosses to the worker. The main thread
# advances the generation after waiting for the corresponding task.
var _task := -1
var _result := false


func write_pending() -> bool:
	return _task != -1


func start_commit(state: Dictionary) -> void:
	assert(_task == -1)
	_result = false
	var path := directory + "/state%d.json" % ((serial + 1) % 2)
	_task = WorkerThreadPool.add_task(_write.bind(state, path, serial + 1), false, "Rivenfjord save")


func finish_commit(wait := false) -> int:
	if _task == -1:
		return -1
	if not wait and not WorkerThreadPool.is_task_completed(_task):
		return 0
	var status := WorkerThreadPool.wait_for_task_completion(_task)
	_task = -1
	if status != OK or not _result:
		return -1
	serial += 1
	return 1


func _write(state: Dictionary, path: String, generation: int) -> void:
	_result = _store(state, path, generation)


static func _store(state: Dictionary, path: String, generation: int) -> bool:
	var payload := state.duplicate()
	payload["format"] = 2
	payload["serial"] = generation
	var district := JSON.stringify(state.get("fortress", {}), "", true, true)
	if district.length() > 64 * 1024 * 1024:
		return false
	payload.erase("fortress")
	payload["district"] = district
	payload["district_hash"] = district.sha256_text()
	var file := FileAccess.open(path + ".tmp", FileAccess.WRITE)
	if not file:
		return false
	file.store_string(JSON.stringify(payload, "", true, true))
	file.flush()
	var ok := file.get_error() == OK
	file.close()
	if not ok or DirAccess.rename_absolute(path + ".tmp", path) != OK:
		return false
	return true
