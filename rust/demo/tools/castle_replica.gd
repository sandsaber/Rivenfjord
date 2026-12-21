extends RefCounted
## Full snapshots follow one immutable ownership map per connection.
## Keep visual interpolation separate from the accepted server state.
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


func welcome(message: Dictionary, sources: Dictionary, crc: int) -> bool:
	if epoch != -1 or message.get("visual_crc") != crc or not message.get("owners") is Array:
		return false
	var next := {}
	var initial := {}
	var seen := {}
	for host in message.owners:
		var key: Dictionary = host.key
		var id := int(key.id)
		var pose = _pose(host, "position")
		if next.has(id) or key.generation < 1 or pose == null or host.members.is_empty():
			return false
		var parts := []
		for part in host.members:
			var source = sources.get(str(int(part.id)))
			var offset = _pose(part, "offset")
			if source == null or seen.has(source) or part.generation < 1 or offset == null:
				return false
			seen[source] = true
			parts.append([source, offset])
		initial[id] = pose
		next[id] = {"generation":int(key.generation), "parts":parts}
	if next.is_empty() or seen.size() != sources.size():
		return false
	epoch = int(message.epoch)
	peer = int(message.peer)
	owners = next
	poses = initial
	return true


func accept(message: Dictionary, line: String) -> bool:
	if epoch < 0 or message.get("epoch") != epoch or message.get("tick", -1) <= tick:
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
	tick = int(message.tick)
	peers = int(message.peers)
	damage = int(message.damage)
	received += 1
	poses = next
	frames.append([tick, poses])
	if frames.size() > 5:
		frames.pop_front()
	return true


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
