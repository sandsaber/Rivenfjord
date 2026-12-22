extends "res://addons/rivenfjord/debris.gd"
## Ordered moving impacts. The owner supplies simulation ticks and may start
## preparation in any order. Only advance_cut() can publish a queued branch.
const LIMIT := 32
const MAX_BYTES := 32 * 1024 * 1024
var _cuts: Array[Dictionary] = []
var _cursor := 0
var _advancing := false
var _restoring := false


func is_busy() -> bool:
	return _restoring or _advancing or not _cuts.is_empty() or super.is_busy()


func clear() -> void:
	_cuts.clear()
	_cursor = 0
	super.clear()


func _bind_cut(body: Body, command: Dictionary) -> void:
	_cuts.append({"body":body, "lease":body.lease, "volume":body.volume,
		"revision":body.volume.revision(), "host":physical_body(body),
		"command":command, "branch":null})


func _valid_cut(c: Variant) -> bool:
	if not c is Dictionary or not c.get("id") is int or not c.get("due") is int or c.due < 0 \
			or not c.get("point") is Vector3 or not c.point.is_finite() \
			or not c.get("inward") is Vector3 or not c.inward.is_normalized():
		return false
	for key in ["radius", "mass", "speed"]:
		if not c.get(key) is float or not is_finite(c[key]) or c[key] <= 0.:
			return false
	return true


func pending_ids() -> Array:
	return range(_cursor + 1, _cursor + _cuts.size() + 1)


func queue_cut(contact: Dictionary, radius: float, mass_kg: float, speed: float, due: int) -> int:
	var body := member_at_contact(contact)
	if _restoring or not body or body.pending or _cuts.size() >= LIMIT or not contact.get("position") is Vector3 \
			or not contact.get("normal") is Vector3:
		return -1
	var needed := 4
	for item in _cuts:
		if item.body == body:
			return -1
		if not item.branch:
			needed += 4
	if available_count() < needed:
		return -1
	var command := {"id":_cursor + _cuts.size() + 1, "due":due, "radius":radius,
		"mass":mass_kg, "speed":speed, "point":body.to_local(contact.position),
		"inward":body.global_basis.inverse() * -contact.normal}
	if not _valid_cut(command):
		return -1
	_bind_cut(body, command)
	return command.id


func _owned(item: Dictionary) -> bool:
	var body = item.body
	return is_instance_valid(body) and owns(body) and body.lease == item.lease \
		and body.pending == item.branch and body.volume == item.volume \
		and body.volume.revision() == item.revision and physical_body(body) == item.host


func prepare_cut(id: int) -> bool:
	if id <= _cursor or id > _cursor + _cuts.size():
		return false
	var item := _cuts[id - _cursor - 1]
	if not _owned(item) or item.get("rejected",false):
		return false
	if item.branch:
		return true
	var c: Dictionary = item.command
	var body: Body = item.body
	# Keep fragmentation independent of which worker was started first.
	var needed := 4
	for earlier in _cuts:
		if earlier.command.id == id:
			break
		if not earlier.branch:
			needed += 4
	if available_count() < needed:
		return false
	if not _strike_member(body, c.point, c.inward, c.radius, c.mass, c.speed, body.generation):
		# A subthreshold impact can never produce a worker result.
		item.rejected = true
		return false
	item.branch = body.pending
	return true


func _poll_edit(body: Body) -> void:
	for item in _cuts:
		if item.branch == body.pending:
			return
	super._poll_edit(body)


func cut_status(id: int) -> int:
	if id <= _cursor or id > _cursor + _cuts.size():
		return -1
	var item := _cuts[id - _cursor - 1]
	if not _owned(item) or item.get("rejected",false):
		return -1
	return item.branch.poll() if item.branch else 0


func _discard_cut(item: Dictionary) -> void:
	var body = item.body
	if item.branch and is_instance_valid(body) and owns(body) and body.lease == item.lease \
			and body.pending == item.branch:
		_reserved -= body.reserved
		_editing -= 1
		body.pending = null
		body.pending_strike = -1
		body.reserved = 0


## A positive receipt identifies a consumed command. Negative means rejected.
## Zero leaves the queue unchanged. A valid impact can miss all solid samples.
func advance_cut(tick: int) -> int:
	if _advancing or _cuts.is_empty() or tick < _cuts[0].command.due:
		return 0
	var item := _cuts[0]
	var status := cut_status(_cursor + 1)
	if status == 0:
		return 0
	_cuts.pop_front()
	_cursor += 1
	var id := _cursor
	if status < 0:
		_discard_cut(item)
		return -id
	_advancing = true
	super._poll_edit(item.body)
	_advancing = false
	return id


## Capture only published bodies. A saved slot refers to this exact record
## array, never a live node ID. Worker output is deliberately disposable.
func checkpoint(tick: int) -> Dictionary:
	if _restoring or tick < 0 or _other_work():
		return {}
	var commands := []
	var running := 0
	for item in _cuts:
		if not _owned(item) or item.get("rejected",false):
			return {}
		running += int(item.branch != null)
		var c: Dictionary = item.command.duplicate()
		c.slot = _active.find(item.body)
		c.source = item.body.source_id
		c.digest = item.body.snapshot().delta.sha256_text()
		commands.append(c)
	if running != _editing or _active.size() + 4*_cuts.size() > max_bodies:
		return {}
	var records := []
	for body in _active:
		records.append(body.snapshot())
	return {"version":1, "tick":tick, "cursor":_cursor, "bodies":records, "commands":commands}


## Load into an empty pool with the same configuration. Reject the entire
## journal before changing ownership if any target or command is invalid.
func resume(state: Dictionary, resolver: Callable) -> bool:
	if is_busy() or active_count() or state.get("version") != 1 or not state.get("tick") is int \
			or state.tick < 0 or not state.get("cursor") is int or state.cursor < 0 \
			or not state.get("bodies") is Array or not state.get("commands") is Array \
			or state.commands.size() > LIMIT or state.cursor > 0x7fffffffffffffff - LIMIT \
			or state.bodies.size() + 4*state.commands.size() > max_bodies or not State.valid_groups(state.bodies):
		return false
	var slots := {}
	for c in state.commands:
		if not _valid_cut(c) or c.id != state.cursor + slots.size() + 1 \
				or not c.get("slot") is int or c.slot < 0 or c.slot >= state.bodies.size() or slots.has(c.slot):
			return false
		var record: Dictionary = state.bodies[c.slot]
		if c.get("source") != record.source_id or c.get("digest") != record.delta.sha256_text():
			return false
		slots[c.slot] = true
	# body_changed handlers must not save before the journal is rebound.
	_restoring = true
	if not _restore_idle(state.bodies, resolver, false):
		_restoring = false
		return false
	_cursor = state.cursor
	for c in state.commands:
		_bind_cut(_active[c.slot], c.duplicate())
	_restoring = false
	return true


## Single writer. Only a verified rename replaces the last committed file.
static func stage_checkpoint(path: String, state: Dictionary) -> bool:
	if state.is_empty():
		return false
	var data := var_to_bytes(state)
	if data.is_empty() or data.size() > MAX_BYTES:
		return false
	var file := FileAccess.open(path + ".part", FileAccess.WRITE)
	if not file:
		return false
	var checksum := Marshalls.raw_to_base64(data).sha256_text().to_ascii_buffer()
	var ok := file.store_buffer(checksum) and file.store_buffer(data)
	file.flush()
	ok = ok and file.get_error() == OK
	file.close()
	return ok and FileAccess.get_file_as_bytes(path + ".part") == checksum + data


static func save_checkpoint(path: String, state: Dictionary) -> bool:
	return stage_checkpoint(path, state) and DirAccess.rename_absolute(path + ".part", path) == OK


static func read_checkpoint(path: String) -> Dictionary:
	var file := FileAccess.open(path, FileAccess.READ)
	if not file or file.get_length() <= 64 or file.get_length() > MAX_BYTES + 64:
		return {}
	var checksum := file.get_buffer(64).get_string_from_ascii()
	var data := file.get_buffer(file.get_length() - 64)
	if checksum != Marshalls.raw_to_base64(data).sha256_text():
		return {}
	var state = bytes_to_var(data)
	return state if state is Dictionary else {}
