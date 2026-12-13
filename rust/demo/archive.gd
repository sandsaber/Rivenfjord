extends RefCounted
## Region files own the voxel payloads. The sidecar keeps the player, cabin
## cells and foliage clearings. Rotate two generations so a partial write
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
	if not state is Dictionary or state.get("format") != 1 or state.get("seed") != seed_value:
		return false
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
		if decoder.parse(file.get_as_text()) != OK or not _valid(decoder.data, seed_value):
			error = "Пропущена повреждённая запись"
			continue
		var candidate: Dictionary = decoder.data
		if int(candidate.get("serial",0)) > serial:
			restored = candidate
			serial = int(candidate.serial)
	for row in restored.get("cuts", []):
		if row is Array and row.size() == 4:
			cuts.append(row)


func commit(state: Dictionary) -> bool:
	state["format"] = 1
	state["serial"] = serial + 1
	var path := directory + "/state%d.json" % ((serial+1)%2)
	var file := FileAccess.open(path + ".tmp", FileAccess.WRITE)
	if not file:
		return false
	file.store_string(JSON.stringify(state))
	file.flush()
	var ok := file.get_error() == OK
	file.close()
	if not ok or DirAccess.rename_absolute(path + ".tmp", path) != OK:
		return false
	serial += 1
	return true
