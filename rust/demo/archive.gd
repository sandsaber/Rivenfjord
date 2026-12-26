extends RefCounted
## Region files own the voxel payloads. The sidecar keeps the player, cabin
## cells, fortress deltas, debris and foliage clearings. Rotate two generations so a partial write
## cannot destroy the last complete sidecar. The stream holds saved voxels back until the rename of
## the sidecar commits both, so a killed game opens the voxels and the sidecar of one save.
const MAX_STATE_BYTES := 96 * 1024 * 1024
## The digest of a slot this version could not read. The next generation
## written to that slot replaces it: refusing would fail every later save.
const UNREADABLE := "unreadable"
## The most a pool can be set to hold. What the pool of this castle takes is
## checked when it is restored.
const MAX_BODIES := 1024
const Combustion = preload("res://fortress/combustion.gd")
const Structure = preload("res://fortress/structure.gd")
const BodyState = preload("res://addons/rivenfjord/debris_state.gd")
static var _publish_lock := Mutex.new()

var _hashes: Array[String] = ["", ""]
var directory: String
## Region files stay VXR v3, which earlier builds and the C++ module read.
## `stream.block_checksums = true` writes them as v4 instead, under a sum of
## the header and one per block: damage is then refused instead of loaded, and
## the world needs this build from then on. The owner of the world decides.
var stream := VoxelStreamRegionFiles.new()
var restored: Dictionary = {}
var serial := 0
var cuts: Array = []
var error := ""
## Whether the stream waits for the commits of this archive.
var _staged := false


func _numbers(values: Variant, n: int, limit: float) -> bool:
	if not values is Array or values.size() != n:
		return false
	for value in values:
		if typeof(value) not in [TYPE_INT, TYPE_FLOAT] or not is_finite(value) or absf(value)>limit:
			return false
	return true


func _valid_district(district: Variant) -> bool:
	if not district is Dictionary:
		return false
	if not Structure.valid_pattern(district) or district.get("version") != 1 \
			or Structure.layout_of(district) < 1 \
			or not district.get("objects") is Dictionary or not district.get("bodies") is Array \
			or district.get("generation", 0) not in [0, 1, 2, 3, 4, 0.0, 1.0, 2.0, 3.0, 4.0] \
			or district.bodies.size() > MAX_BODIES:
		return false
	if not Combustion.valid(district.get("fires", {}), district.objects):
		return false
	for id in district.objects:
		var record = district.objects[id]
		if not id is String or not record is Dictionary or not record.get("delta") is String \
				or record.delta.length() < 24 or record.get("mode") not in [0, 1, 0.0, 1.0]:
			return false
		if record.has("baked_scale") and not _numbers(record.baked_scale, 3, 1e30):
			return false
		if RivenVolume.delta_mode(Marshalls.base64_to_raw(record.delta), false) != record.mode:
			return false
	if not BodyState.valid_groups(district.bodies):
		return false
	for body in district.bodies:
		if not district.objects.has(body.source_id) \
				or RivenVolume.delta_mode(Marshalls.base64_to_raw(body.delta), true) < 0:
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
		if not _valid_district(district):
			return false
		state["fortress"] = district
		state.erase("district")
		state.erase("district_hash")
	else:
		state["fortress"] = {}
	if not _numbers([state.get("serial")],1,1e15) or state.serial < 1 or state.serial != int(state.serial):
		return false
	if not _numbers([state.get("blocks", -1)], 1, 1e15):
		return false
	if not _numbers(state.get("pose"),5,8200) or not state.get("muted") is bool:
		return false
	if not state.get("cabin") is Dictionary or not state.cabin.get("cells") is Array:
		return false
	var cabin_layout = state.cabin.get("layout", 1)
	if typeof(cabin_layout) not in [TYPE_INT, TYPE_FLOAT] or cabin_layout not in [1, 2, 1., 2.]:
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
	if _pending:
		error = "Wait for the save to finish"
		return
	restored = {}
	cuts = []
	serial = 0
	error = ""
	_hashes = ["", ""]
	directory = "user://" + folder
	if DirAccess.make_dir_recursive_absolute(directory) != OK:
		error = "Could not create the save folder"
	stream.directory = directory + "/terrain"
	stream.region_size_po2 = 4
	_sweep_staging()
	for slot in 2:
		var path := directory + "/state%d.json" % slot
		var file := FileAccess.open(path, FileAccess.READ)
		if not file:
			if FileAccess.file_exists(path):
				error = "Could not read the save"
				_hashes[slot] = UNREADABLE
			continue
		var decoder := JSON.new()
		if file.get_length() > MAX_STATE_BYTES:
			error = "Skipped an oversized save"
			_hashes[slot] = UNREADABLE
			continue
		var text := file.get_as_text()
		_hashes[slot] = text.sha256_text()
		if decoder.parse(text) != OK or not _valid(decoder.data, seed_value):
			error = "Skipped a damaged save"
			continue
		var candidate: Dictionary = decoder.data
		if int(candidate.serial) % 2 != slot:
			error = "Skipped a damaged save"
			continue
		if int(candidate.get("serial",0)) > serial:
			restored = candidate
			serial = int(candidate.serial)
	# A sidecar that cannot be read may be the newest one. Its voxels stay then.
	var found := stream.open_saves(serial, int(restored.get("blocks", -1)), not error.is_empty())
	_staged = found not in [ERR_CANT_OPEN, ERR_ALREADY_IN_USE]
	if _staged and found != OK and serial > 0:
		error = "The ground is not from this save"
	for row in restored.get("cuts", []):
		if row is Array and row.size() == 4:
			cuts.append(row)


## A crash between writing a record and renaming it into place leaves its
## staging file behind. They all go now, before this process writes one of
## its own: the engine cannot say which process left one, and a second
## process writing the same save is unsupported either way.
func _sweep_staging() -> void:
	for entry in DirAccess.get_files_at(directory):
		if entry.begins_with("state") and ".json.tmp." in entry:
			DirAccess.remove_absolute(directory + "/" + entry)


# One writer per open save. A large district can require several temporary
# strings. Keeping their allocations on one worker avoids distributing a
# separate high-water mark to every thread in Godot's general worker pool.
class Mailbox:
	var ready := Semaphore.new()
	var done := Semaphore.new()
	var state: Dictionary
	var path: String
	var generation: int
	var digest: String
	var stop := false


var _thread: Thread
var _mail: Mailbox
var _pending := false


func write_pending() -> bool:
	return _pending


func start_commit(state: Dictionary) -> bool:
	if _pending or (serial == 0 and not error.is_empty()):
		return false
	var blocks := stream.prepare_save() if _staged else -1
	if _staged and blocks < 0:
		return false
	_pending = true
	if not _thread:
		_mail = Mailbox.new()
		_thread = Thread.new()
		if _thread.start(_consume.bind(_mail)) != OK:
			_thread = null
			_pending = false
			return false
	# The two semaphores hand ownership of the mailbox to the other thread.
	_mail.state = state.duplicate(true)
	_mail.state["blocks"] = blocks
	_mail.path = directory + "/state%d.json" % ((serial + 1) % 2)
	_mail.generation = serial + 1
	_mail.digest = _hashes[_mail.generation % 2]
	_mail.ready.post()
	return true


func finish_commit(wait := false) -> int:
	if not _pending:
		return -1
	if wait:
		_mail.done.wait()
	elif not _mail.done.try_wait():
		return 0
	_pending = false
	if _mail.digest.is_empty():
		return -1
	serial = _mail.generation
	_hashes[serial % 2] = _mail.digest
	if _staged:
		stream.commit_save(serial)
	return 1


func _notification(what: int) -> void:
	if what == NOTIFICATION_PREDELETE and _thread:
		if _pending:
			_mail.done.wait()
		_mail.stop = true
		_mail.ready.post()
		_thread.wait_to_finish()


# A static callback must not hold the archive alive while waiting for work.
static func _consume(mail: Mailbox) -> void:
	while true:
		mail.ready.wait()
		if mail.stop:
			return
		mail.digest = _store(mail.state, mail.path, mail.generation, mail.digest)
		mail.state = {}
		mail.done.post()


static func _store(payload: Dictionary, path: String, generation: int, previous: String) -> String:
	payload["format"] = 2
	payload["serial"] = generation
	var district := JSON.stringify(payload.get("fortress", {}), "", true, true)
	if district.length() > 64 * 1024 * 1024:
		return ""
	payload.erase("fortress")
	payload["district"] = district
	payload["district_hash"] = district.sha256_text()
	var text := JSON.stringify(payload, "", true, true)
	var bytes := text.to_utf8_buffer()
	if bytes.is_empty() or bytes.size() > MAX_STATE_BYTES:
		return ""
	var temporary := path + ".tmp.%d.%d" % [OS.get_process_id(), OS.get_thread_caller_id()]
	if not _write_verified(temporary, bytes):
		DirAccess.remove_absolute(temporary)
		return ""
	# Detect stale handles opened on the same save. Cross-process writers
	# are still unsupported, since terrain and metadata have separate files.
	_publish_lock.lock()
	var unchanged := not FileAccess.file_exists(path) if previous.is_empty() \
			else previous == UNREADABLE or FileAccess.get_sha256(path) == previous
	var published := unchanged and DirAccess.rename_absolute(temporary, path) == OK
	_publish_lock.unlock()
	if not published:
		DirAccess.remove_absolute(temporary)
		return ""
	return text.sha256_text()


static func _write_verified(path: String, bytes: PackedByteArray) -> bool:
	var file := FileAccess.open(path, FileAccess.WRITE)
	if not file:
		return false
	var stored := file.store_buffer(bytes)
	file.flush()
	var ok := stored and file.get_error() == OK
	file.close()
	# Buffered flush can leave a short file even when get_error() returns OK.
	# Check the closed file before replacing a known-good generation.
	if not ok:
		return false
	var check := FileAccess.open(path, FileAccess.READ)
	return check != null and check.get_length() == bytes.size() and check.get_buffer(bytes.size()) == bytes
