extends RefCounted
## One immutable map per ownership revision. Packed records address
## hosts in server order. Every record is slot, 13 little-endian floats
## (position, xyzw, linear and angular velocity) and a sleep flag.
## Keep visual interpolation separate from the accepted server state.
const STRIDE := 54
const CELLAR_HEADER := 28
const PANE_BYTES := 476
const TOTAL_ML := 81600000
const DRIFT_HEADER := 40 + 6*28
var chain := false
var sections := false
var support_trial := false
var repeat_cuts := false
var rooms := false
var impact := false
var town_kinds := PackedInt32Array()
var ruins := {}
var drift := false
var multi := false
var flood_mode := false
var cellar := PackedByteArray()
var packed := false
var editable := false
var revision := -1
var _sources := {}
var _layout_prefix := PackedByteArray()
var _slots := []
var _city := PackedByteArray()
var _baseline := PackedByteArray()
var epoch := -1
var peer := -1
var tick := -1
var peers := 0
var damage := 0
var received := 0
var owners := {}
var poses := {}
var frames := []
var _crc := PackedInt64Array()


func _init() -> void:
	for i in 256:
		var v := i
		for bit in 8:
			v = (v >> 1) ^ (0x82f63b78 if v & 1 else 0)
		_crc.append(v)


func checksum(bytes: PackedByteArray) -> int:
	var value := 0xffffffff
	for byte in bytes:
		value = _crc[(value ^ byte) & 255] ^ (value >> 8)
	return value ^ 0xffffffff


func _pose(data: Dictionary, field: String) -> Variant:
	var p = data.get(field)
	var q = data.get("rotation")
	if not p is Array or p.size() != 3 or not q is Array or q.size() != 4:
		return null
	var position := Vector3(p[0], p[1], p[2])
	var rotation := Quaternion(q[0], q[1], q[2], q[3])
	if not position.is_finite() or not rotation.is_finite() or absf(rotation.length_squared() - 1.) > .001:
		return null
	return Transform3D(Basis(rotation.normalized()), position)


func _layout(table: Array, sources: Dictionary) -> Dictionary:
	var next := {}
	var initial := {}
	var seen := {}
	for host in table:
		var key: Dictionary = host.key
		var id := int(key.id)
		var pose = _pose(host, "position")
		if next.has(id) or key.generation < 1 or pose == null or host.members.is_empty():
			return {}
		var parts := []
		for part in host.members:
			var source = sources.get(str(int(part.id)))
			var offset = _pose(part, "offset")
			if source == null or seen.has(source) or part.generation < 1 or offset == null:
				return {}
			seen[source] = true
			parts.append([source, offset, int(part.id), int(part.generation)])
		initial[id] = pose
		next[id] = {"generation":int(key.generation), "parts":parts}
	if next.is_empty() or next.size() > 256 or seen.size() != sources.size():
		return {}
	return {"owners":next, "poses":initial}


func welcome(message: Dictionary, sources: Dictionary, crc: int) -> bool:
	if epoch != -1 or message.get("visual_crc") != crc or not message.get("owners") is Array:
		return false
	var layout := _layout(message.owners, sources)
	if layout.is_empty():
		return false
	rooms = message.get("codec") == "packed12"
	repeat_cuts = message.get("codec") == "packed11"
	support_trial = repeat_cuts or message.get("codec") == "packed10"
	sections = rooms or support_trial or message.get("codec") == "packed9"
	chain = sections or message.get("codec") == "packed7"
	impact = chain or message.get("codec") == "packed6"
	drift = impact or message.get("codec") == "packed5"
	multi = drift or message.get("codec") == "packed4"
	flood_mode = multi or message.get("codec") == "packed3"
	editable = flood_mode or message.get("codec") == "packed2"
	if editable:
		revision = int(message.get("revision", -1))
		if revision < 0:
			return false
		_sources = sources
	epoch = int(message.epoch)
	peer = int(message.peer)
	owners = layout.owners
	_slots = owners.keys()
	packed = editable or message.get("codec") == "packed1"
	poses = layout.poses
	return true


func accept(message: Dictionary, line: String) -> bool:
	if epoch < 0 or message.get("epoch") != epoch or message.get("tick", -1) <= tick:
		return false
	if packed:
		return _accept_packed(message, line)
	if message.get("type") != "frame":
		return false
	# CRC the original state array. Re-encoding JSON would round floats.
	var start := line.find('"states":[')
	var end := line.rfind("]")
	if start < 0 or end < start or not message.get("states") is Array:
		return false
	var bytes := line.substr(start + 9, end - start - 8).to_utf8_buffer()
	if ("%08x" % checksum(bytes)) != message.get("hash"):
		return false
	var next := {}
	for state in message.states:
		var id := int(state.key.id)
		if not owners.has(id) or next.has(id) or state.key.generation != owners[id].generation or state.tick != message.tick:
			return false
		var pose = _pose(state, "position")
		if pose == null:
			return false
		next[id] = pose
	if next.size() != owners.size():
		return false
	_commit(message, next)
	return true


func _accept_packed(message: Dictionary, line: String) -> bool:
	if message.get("type") != "packed" or not message.get("data") is String:
		return false
	var full: bool = message.get("base") == -1
	if not full and (tick < 0 or message.get("base") != tick):
		return false
	var slots := _slots
	var layout := {}
	var prefix := _layout_prefix
	var version := int(message.get("revision", -1))
	if editable:
		if version < revision or (not full and (version != revision or message.has("owners"))):
			return false
		if full:
			if not message.get("owners") is Array:
				return false
			# Owners are the last field. Check the original bytes, including
			# local transforms, before swapping either poses or the slot map.
			var start := line.find('"owners":[')
			var end := line.rfind("]")
			if start < 0 or end < start:
				return false
			var table := line.substr(start + 9, end - start - 8).to_utf8_buffer()
			prefix = PackedByteArray()
			prefix.resize(8)
			prefix.encode_u32(0, version)
			prefix.encode_u32(4, checksum(table))
			if version == revision and tick >= 0:
				if prefix != _layout_prefix:
					return false
			else:
				layout = _layout(message.owners, _sources)
				if layout.is_empty():
					return false
				slots = layout.owners.keys()
	elif message.has("revision") or message.has("owners"):
		return false
	var text: String = message.data
	var size := STRIDE * slots.size()
	if text.length() > size * 4 / 3 or text.length() % 72 != 0:
		return false
	var data := Marshalls.base64_to_raw(text) if text else PackedByteArray()
	if data.size() * 4 != text.length() * 3 or (full and data.size() != size):
		return false
	# Decode privately. A rejected packet cannot poison the next baseline.
	var raw := data if full else _baseline.duplicate()
	var next := {} if full else poses.duplicate()
	var prior := -1
	for at in range(0, data.size(), STRIDE):
		var slot := int(data[at])
		if slot <= prior or slot >= slots.size() or data[at + STRIDE - 1] > 1:
			return false
		prior = slot
		if not full:
			var dst := slot * STRIDE
			for i in STRIDE:
				raw[dst + i] = data[at + i]
		var p := Vector3(data.decode_float(at+1), data.decode_float(at+5), data.decode_float(at+9))
		var q := Quaternion(data.decode_float(at+13), data.decode_float(at+17),
			data.decode_float(at+21), data.decode_float(at+25))
		if not p.is_finite() or not q.is_finite() or absf(q.length_squared() - 1.) > .001:
			return false
		for i in range(29, 53, 4):
			if not is_finite(data.decode_float(at+i)):
				return false
		next[slots[slot]] = Transform3D(Basis(q.normalized()), p)
	var water := PackedByteArray()
	if flood_mode:
		water = _water(message, full, layout.get("owners", owners))
		if water.is_empty():
			return false
	elif message.has("cellar"):
		return false
	var city := PackedByteArray()
	var lots := {}
	if impact:
		var encoded = message.get("town")
		if not encoded is String or encoded.length() > 70000:
			return false
		city = Marshalls.base64_to_raw(encoded)
		if sections and city.size() >= 7 and city[4]&128:
			if full:
				return false
			city = _expand_town(city, _city)
		if not _town(city,int(message.tick),lots):
			return false
	elif message.has("town"):
		return false
	if ("%08x" % checksum(prefix + water + city + raw if editable else raw)) != message.get("hash"):
		return false
	_city = city
	ruins = lots
	cellar = water
	if not layout.is_empty():
		frames.clear()
		owners = layout.owners
		_slots = slots
		revision = version
		_layout_prefix = prefix
	_baseline = raw
	_commit(message, next)
	return true


# Each glass hit requires a keyframe even if no body changed. Validate
# the whole candidate before committing either water or rigid transforms.
func _water(message: Dictionary, full: bool, table: Dictionary) -> PackedByteArray:
	var invalid := PackedByteArray()
	var text = message.get("cellar")
	var header := DRIFT_HEADER if drift else (36 if multi else CELLAR_HEADER)
	if not text is String or text.length() > 912:
		return invalid
	var bytes := Marshalls.base64_to_raw(text)
	if not full and (bytes.size() != header or cellar.is_empty()):
		return invalid
	if not full and cellar.size() > header:
		bytes.append_array(cellar.slice(header))
	if bytes.size() < header or bytes.decode_u32(0) != message.tick:
		return invalid
	var opened := bytes.decode_u32(4)
	var amount := bytes.decode_u32(12)
	var lift := bytes.decode_u32(20)
	if opened > message.tick or bytes.decode_u32(8)+amount != TOTAL_ML or (not drift and lift < 560000) or lift > 4000000:
		return invalid
	if drift:
		var displaced := bytes.decode_u32(36)
		if displaced > 2600000 or (not amount and displaced):
			return invalid
		for at in range(40,DRIFT_HEADER,28):
			var pos := Vector3(bytes.decode_float(at),bytes.decode_float(at+4),bytes.decode_float(at+8))
			var q := Quaternion(bytes.decode_float(at+12),bytes.decode_float(at+16),bytes.decode_float(at+20),bytes.decode_float(at+24))
			if not pos.is_finite() or absf(pos.x)>4.1 or pos.y<0. or pos.y>4.6 or pos.z<0. or pos.z>3.25:
				return invalid
			if not q.is_finite() or absf(q.length_squared()-1.)>.001 or (at==40 and absi(roundi(pos.y*1e6)-lift)>1):
				return invalid
	if bytes.decode_u32(16) > amount or (not cellar.is_empty() and amount < cellar.decode_u32(12)):
		return invalid
	var breached := false
	var changed := false
	for offset in ([4,28,32] if multi else [4]):
		var hit := bytes.decode_u32(offset)
		var prior := 0 if cellar.is_empty() else cellar.decode_u32(offset)
		if hit > message.tick or (hit != prior and (prior != 0 or not full or hit <= tick)):
			return invalid
		changed = changed or prior != hit
		breached = breached or hit != 0
	if full:
		var wall := -1
		var footing := -1
		for id in table:
			for part in table[id].parts:
				if part[0] == "EastWall0":
					wall = id
				if part[0] == "EastFoot0":
					footing = id
		if wall < 0 or footing < 0 or (wall != footing) != (opened > 0):
			return invalid
	if multi and full and not cellar.is_empty():
		var same_shape := bytes.decode_u32(24) == cellar.decode_u32(24)
		if same_shape == changed:
			return invalid
	if not breached:
		if bytes.size() != header or amount or bytes.decode_u32(16) or bytes.decode_u32(24) or lift != 560000:
			return invalid
	elif bytes.size() != header+PANE_BYTES or not amount or checksum(bytes.slice(header)) != bytes.decode_u32(24):
		return invalid
	return bytes


# Packed6 carries a complete ruin set, including settled panels, for late joins.
static func _expand_town(delta: PackedByteArray, base: PackedByteArray) -> PackedByteArray:
	if base.size() <= 7 or delta.size() < 7 or delta[6] != base[6]:
		return PackedByteArray()
	var blocks := (base.size()-7+27)/28
	var pos := 7+(blocks+7)/8
	if pos > delta.size() or (blocks%8 and delta[pos-1] >> (blocks%8)):
		return PackedByteArray()
	var result := base.duplicate()
	for i in 7:
		result[i] = delta[i]
	result[4] &= 127
	for i in blocks:
		if delta[7+i/8] & (1 << (i%8)):
			var start := 7+i*28
			var size := mini(28,base.size()-start)
			if pos+size > delta.size():
				return PackedByteArray()
			for j in size:
				result[start+j] = delta[pos+j]
			pos += size
	return result if pos == delta.size() else PackedByteArray()


func _town(data: PackedByteArray, stamp: int, lots: Dictionary) -> bool:
	if data.size() < 7 or data.decode_u32(0) != stamp or data[4] > 24 or data[5] > mini(8,data[4]):
		return false
	var offset := 7
	var previous := -1
	var active := 0
	for i in data[6]:
		if offset+(9 if sections else 8 if chain else 6) > data.size():
			return false
		var lot := int(data[offset])
		var count := int(data[offset+1])
		var hit := data.decode_u32(offset+2)
		offset += 6
		var source := -1
		var panel := -1
		if chain:
			if data[offset] != 255 or data[offset+1] != 255:
				source = data[offset]
				panel = data[offset+1]
			offset += 2
		if lot <= previous or lot >= town_kinds.size() or hit == 0 or hit > stamp:
			return false
		var room := rooms and source == 254
		if room and panel > 1:
			return false
		var split := sections and source >= 0 and not room
		var bearing := 0
		var retired := false
		var removed := false
		var cut_mask := 0
		if sections:
			retired = bool(data[offset]&128)
			removed = bool(data[offset]&64)
			cut_mask = (data[offset]>>4)&3
			bearing = data[offset]&15
			if cut_mask and (not repeat_cuts or lot < 107 or lot > 117):
				return false
			if ruins.has(lot) and (ruins[lot].cut_mask & cut_mask) != ruins[lot].cut_mask:
				return false
			if removed and (not support_trial or repeat_cuts or lot != 113):
				return false
			if ruins.has(lot) and ruins[lot].removed and not removed:
				return false
			if retired and stamp <= hit+(105 if split else 0):
				return false
			if not room and not support_trial and not retired and ruins.has(lot) and ruins[lot].retired:
				return false
			offset += 1
			if room:
				if bearing == 15 or (ruins.has(lot) and (ruins[lot].bearing & bearing) != bearing):
					return false
			elif split and stamp < hit+105:
				if not bearing in [1,2] or (ruins.has(lot) and ruins[lot].bearing != bearing):
					return false
			elif bearing != 0:
				return false
		var floors := 2+int(town_kinds[lot]%3 == 1)
		var expected := floors*(6 if split else 4)+2
		if room:
			expected = 5 if panel == 1 else floors*4+3
		if count != expected or offset+28*count > data.size():
			return false
		if ruins.has(lot) and (ruins[lot].hit != hit or ruins[lot].source != source or ruins[lot].panel != panel):
			return false
		previous = lot
		active += int(not retired if sections else stamp < hit+210)
		var parts: Array[Transform3D] = []
		for j in count:
			var p := Vector3(data.decode_float(offset),data.decode_float(offset+4),data.decode_float(offset+8))
			var q := Quaternion(data.decode_float(offset+12),data.decode_float(offset+16),
				data.decode_float(offset+20),data.decode_float(offset+24))
			if not p.is_finite() or not q.is_finite() or absf(q.length_squared()-1.) > .001:
				return false
			parts.append(Transform3D(Basis(q.normalized()),p))
			offset += 28
		lots[lot] = {"hit":hit,"parts":parts,"source":source,"panel":panel,"split":split,"bearing":bearing,"retired":retired,"removed":removed,"cut_mask":cut_mask,"room":room}
	var used := {}
	for record in lots.values():
		var origin: int = record.source
		if origin < 0 or record.room:
			continue
		if used.has(origin) or not lots.has(origin) or lots[origin].source != -1:
			return false
		if record.panel >= lots[origin].parts.size()-2 or record.hit <= lots[origin].hit or record.hit-lots[origin].hit > 210:
			return false
		used[origin] = true
	return active == data[5] and offset == data.size() and lots.has_all(ruins.keys())


func _commit(message: Dictionary, next: Dictionary) -> void:
	tick = int(message.tick)
	peers = int(message.peers)
	damage = int(message.damage)
	received += 1
	poses = next
	frames.append([tick, poses, ruins])
	if frames.size() > 5:
		frames.pop_front()


func present(nodes: Dictionary, clock: float) -> void:
	while frames.size() > 1 and frames[1][0] <= clock:
		frames.pop_front()
	var blend := 0.
	if frames.size() >= 2:
		blend = clampf((clock - frames[0][0]) / (frames[1][0] - frames[0][0]), 0., 1.)
	for id in owners:
		var pose: Transform3D = poses[id] if frames.is_empty() else frames[0][1][id]
		if frames.size() >= 2:
			pose = pose.interpolate_with(frames[1][1][id], blend)
		for part in owners[id].parts:
			nodes[part[0]].global_transform = pose * part[1]
