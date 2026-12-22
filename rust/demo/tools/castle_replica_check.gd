extends SceneTree
## Exercise stale, corrupt and incomplete messages without starting a renderer.
const Replica = preload("res://tools/castle_replica.gd")
const ROTATION = [0, 0, 0, 1]
var failed := false


func _check(value: bool, label: String) -> void:
	if not value:
		printerr("REPLICA FAIL ", label)
		failed = true


func _submit(replica, epoch: int, tick: int, generation: int, corrupt := false, twice := false) -> bool:
	var state := {"key":{"id":1, "generation":generation}, "tick":tick, "position":[0, tick, 0], "rotation":ROTATION}
	var states := [state]
	if twice:
		states.append(state)
	var bytes := JSON.stringify(states).to_utf8_buffer()
	var crc: int = replica.checksum(bytes)
	var packet := {"type":"frame", "states":states, "hash":"%08x" % (crc ^ int(corrupt)),
		"epoch":epoch, "tick":tick, "peers":2, "damage":0}
	var line := JSON.stringify(packet)
	return replica.accept(JSON.parse_string(line), line)


func _packed(replica, tick: int, base: int, y: float, slot := 0, corrupt := false, empty := false) -> bool:
	var data := PackedByteArray()
	data.resize(Replica.STRIDE)
	data[0] = slot
	data.encode_float(5, y)
	data.encode_float(25, 1.)
	var packet := {"type":"packed", "epoch":8, "tick":tick, "base":base, "peers":2, "damage":0,
		"data":"" if empty else Marshalls.raw_to_base64(data),
		"hash":"%08x" % (replica.checksum(data) ^ int(corrupt))}
	return replica.accept(packet, "")


func _edit_frame(replica, tick: int, revision: int, table: Array, corrupt := false) -> bool:
	var data := PackedByteArray()
	data.resize(Replica.STRIDE * table.size())
	for slot in table.size():
		var at: int = slot * Replica.STRIDE
		data[at] = slot
		data.encode_float(at + 1, 10. * (slot + 1))
		data.encode_float(at + 25, 1.)
	var prefix := PackedByteArray()
	prefix.resize(8)
	prefix.encode_u32(0, revision)
	prefix.encode_u32(4, replica.checksum(JSON.stringify(table).to_utf8_buffer()))
	var packet := {"type":"packed", "epoch":8, "tick":tick, "base":-1, "peers":2, "damage":0,
		"revision":revision, "data":Marshalls.raw_to_base64(data),
		"hash":"%08x" % (replica.checksum(prefix + data) ^ int(corrupt))}
	var line := JSON.stringify(packet).trim_suffix("}") + ',"owners":' + JSON.stringify(table) + "}"
	return replica.accept(JSON.parse_string(line), line)


func _edits() -> void:
	var replica := Replica.new()
	var a := {"id":5, "generation":1, "offset":[2,0,0], "rotation":ROTATION}
	var b := {"id":6, "generation":1, "offset":[0,3,0], "rotation":ROTATION}
	var parent := {"key":{"id":1, "generation":1}, "position":[0,0,0], "rotation":ROTATION, "members":[a,b]}
	var message := {"type":"welcome", "peer":1, "epoch":8, "owners":[parent], "visual_crc":17,
		"codec":"packed2", "revision":0}
	_check(replica.welcome(message,{"5":"Wall","6":"Roof"},17), "editable welcome")
	_check(_edit_frame(replica,0,0,[parent]), "editable initial frame")
	var left := parent.duplicate(true)
	var right := parent.duplicate(true)
	left.key.generation = 2
	left.members = [a.duplicate()]
	left.members[0].generation = 2
	right.key.id = 7
	right.members = [b.duplicate()]
	right.members[0].generation = 2
	_check(not _edit_frame(replica,3,1,[left]), "missing member")
	_check(not _edit_frame(replica,3,1,[parent,right]), "duplicate member")
	_check(not _edit_frame(replica,3,1,[left,right],true), "corrupted split")
	_check(not _packed(replica,6,3,6.), "delta from skipped split")
	_check(replica.tick == 0 and replica.owners.size() == 1 and replica.revision == 0, "atomic layout rejection")
	_check(_edit_frame(replica,60,1,[left,right]), "recover changed slots from periodic keyframe")
	_check(not _edit_frame(replica,63,0,[parent]), "stale layout at newer tick")
	_check(not _edit_frame(replica,63,1,[right,left]), "slot swap without revision")
	_check(replica.frames.size() == 1 and replica.owners[1].generation == 2, "discard stale interpolation")
	var nodes := {"Wall":Node3D.new(), "Roof":Node3D.new()}
	for node in nodes.values():
		root.add_child(node)
	replica.present(nodes, 0)
	_check(nodes.Wall.global_position == Vector3(12,0,0) and nodes.Roof.global_position == Vector3(20,3,0), "independent poses at lagging clock")
	for node in nodes.values():
		node.free()


func _flood() -> void:
	var replica := Replica.new()
	var table := []
	var data := PackedByteArray()
	data.resize(Replica.STRIDE * 2)
	for slot in 2:
		var part := {"id":127+slot, "generation":1, "offset":[0,0,0], "rotation":ROTATION}
		table.append({"key":{"id":slot+1, "generation":1}, "position":[0,0,0], "rotation":ROTATION, "members":[part]})
		data[slot * Replica.STRIDE] = slot
		data.encode_float(slot * Replica.STRIDE + 25, 1.)
	var welcome := {"type":"welcome", "peer":1, "epoch":8, "owners":table, "visual_crc":17,
		"codec":"packed3", "revision":1}
	_check(replica.welcome(welcome,{"127":"EastFoot0","128":"EastWall0"},17), "flood join")
	var prefix := PackedByteArray()
	prefix.resize(8)
	prefix.encode_u32(0, 1)
	prefix.encode_u32(4, replica.checksum(JSON.stringify(table).to_utf8_buffer()))
	var water := PackedByteArray()
	water.resize(Replica.CELLAR_HEADER + Replica.PANE_BYTES)
	water[Replica.CELLAR_HEADER] = 1
	water.encode_u32(24, replica.checksum(water.slice(Replica.CELLAR_HEADER)))
	water.encode_u32(0, 3)
	water.encode_u32(4, 2)
	water.encode_u32(8, Replica.TOTAL_ML-1000)
	water.encode_u32(12, 1000)
	water.encode_u32(16, 500)
	water.encode_u32(20, 560000)
	var packet := {"type":"packed", "epoch":8, "tick":3, "base":-1, "peers":2, "damage":0,
		"revision":1, "data":Marshalls.raw_to_base64(data), "cellar":Marshalls.raw_to_base64(water),
		"hash":"%08x" % replica.checksum(prefix + water + data)}
	var line := JSON.stringify(packet).trim_suffix("}") + ',"owners":' + JSON.stringify(table) + "}"
	_check(replica.accept(JSON.parse_string(line), line), "wet keyframe")
	water.encode_u32(0, 6)
	water.encode_u32(8, Replica.TOTAL_ML-2500)
	water.encode_u32(12, 2500)
	packet.tick = 6
	packet.base = 3
	packet.data = ""
	packet.hash = "%08x" % replica.checksum(prefix + water + data)
	var damaged := water.slice(0, Replica.CELLAR_HEADER)
	damaged.encode_u32(8, Replica.TOTAL_ML-2501)
	damaged.encode_u32(12, 2501)
	packet.cellar = Marshalls.raw_to_base64(damaged)
	_check(not replica.accept(packet, ""), "balanced water corruption")
	_check(replica.tick == 3 and replica.cellar.decode_u32(12) == 1000, "atomic water rejection")
	packet.cellar = Marshalls.raw_to_base64(water.slice(0, Replica.CELLAR_HEADER))
	_check(replica.accept(packet, "") and replica.cellar == water, "reuse intact pane mask")


func _breaches() -> void:
	var replica := Replica.new()
	replica.multi = true
	var table := {1:{"parts":[["EastWall0"],["EastFoot0"]]}}
	var water := PackedByteArray()
	water.resize(36+Replica.PANE_BYTES)
	water[36] = 1
	water.encode_u32(0, 3)
	water.encode_u32(8, Replica.TOTAL_ML-1000)
	water.encode_u32(12, 1000)
	water.encode_u32(20, 560000)
	water.encode_u32(24, replica.checksum(water.slice(36)))
	water.encode_u32(28, 2)
	var packet := {"tick":3, "cellar":Marshalls.raw_to_base64(water)}
	_check(replica._water(packet,true,table) == water, "upper hit without wall split")
	replica.cellar = water.duplicate()
	replica.tick = 3
	packet.tick = 6
	water.encode_u32(0, 6)
	water.encode_u32(32, 5)
	packet.cellar = Marshalls.raw_to_base64(water.slice(0,36))
	_check(replica._water(packet,false,table).is_empty(), "new hole in a delta")
	packet.cellar = Marshalls.raw_to_base64(water)
	_check(replica._water(packet,true,table).is_empty(), "middle hit with stale mask")
	water[40] = 1
	water.encode_u32(24, replica.checksum(water.slice(36)))
	packet.cellar = Marshalls.raw_to_base64(water)
	_check(replica._water(packet,true,table) == water, "independent middle hit")
	water.encode_u32(28, 0)
	packet.cellar = Marshalls.raw_to_base64(water)
	_check(replica._water(packet,true,table).is_empty(), "lost upper hit")


func _drift() -> void:
	var replica := Replica.new()
	replica.multi = true
	replica.drift = true
	var table := {1:{"parts":[["EastWall0"],["EastFoot0"]]}}
	var water := PackedByteArray()
	water.resize(Replica.DRIFT_HEADER)
	water.encode_u32(8, Replica.TOTAL_ML)
	water.encode_u32(20,560000)
	for at in range(40,water.size(),28):
		water.encode_float(at+4,.56)
		water.encode_float(at+8,1.)
		water.encode_float(at+24,1.)
	var packet := {"tick":0, "cellar":Marshalls.raw_to_base64(water)}
	_check(replica._water(packet,true,table) == water, "dry cargo")
	for offset in [40,44,68,204]:
		var damaged := water.duplicate()
		damaged.encode_float(offset,10.)
		packet.cellar = Marshalls.raw_to_base64(damaged)
		_check(replica._water(packet,true,table).is_empty(), "invalid cargo transform")
	water.encode_u32(36,1)
	packet.cellar = Marshalls.raw_to_base64(water)
	_check(replica._water(packet,true,table).is_empty(), "dry displacement")


func _room_return() -> void:
	var client = preload("res://tools/castle_client.gd").new()
	var camera := Camera3D.new()
	camera.far = 600.
	var exterior := [Node3D.new(), Node3D.new(), Node3D.new(), Node3D.new()]
	client.world = {"explorer":{"camera":camera}, "atmosphere":{"water":exterior[0]},
		"fortress":exterior[1], "flora":exterior[2]}
	client.nodes = {"Wall":exterior[3]}
	client.cutaway = Node3D.new()
	client.cutaway.visible = false
	client.exterior_far = camera.far
	client.replica.tick = 3
	client._room_visibility(true)
	_check(not client.room_only and camera.far == 600., "unchanged reference view")
	client.optimized_room = true
	client._room_visibility(true)
	_check(camera.far == 19. and client.cutaway.visible and exterior.all(func(node): return not node.visible), "hide exterior")
	client._room_visibility(false)
	_check(camera.far == 600. and not client.cutaway.visible and exterior.all(func(node): return node.visible), "restore live exterior")
	for node in exterior:
		node.free()
	camera.free()
	client.cutaway.free()
	client.overlay.free() # The fixture never enters the tree to attach its HUD.
	client.free()


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	_edits()
	_flood()
	_breaches()
	_drift()
	_room_return()
	var replica := Replica.new()
	var member := {"id":5, "generation":1, "offset":[2,0,0], "rotation":ROTATION}
	var owner := {"key":{"id":1, "generation":2}, "position":[0,0,0], "rotation":ROTATION, "members":[member]}
	var message := {"type":"welcome", "peer":1, "epoch":8, "owners":[owner], "visual_crc":17}
	var sources := {"5":"Salt"}
	_check(replica.checksum("123456789".to_utf8_buffer()) == 0xe3069283, "CRC-32C")
	_check(not _submit(replica,8,90,2), "pose before ownership")
	_check(not replica.welcome(message,sources,18), "wrong art")
	_check(not replica.welcome(message,{"5":"Salt", "6":"Gate"},17), "lost owner")
	_check(replica.welcome(message,sources,17), "join")
	_check(not replica.welcome(message,sources,17), "duplicate join")
	_check(_submit(replica,8,422,2), "current late snapshot")
	_check(not _submit(replica,7,423,2), "stale session")
	_check(not _submit(replica,8,423,1), "retired generation")
	_check(not _submit(replica,8,423,2,true), "corruption")
	_check(not _submit(replica,8,423,2,false,true), "duplicate body")
	_check(not _submit(replica,8,422,2), "duplicate tick")
	_check(not _submit(replica,8,421,2), "out of order")
	_check(replica.tick == 422 and replica.poses[1].origin.y == 422, "atomic rejection")
	_check(_submit(replica,8,423,2) and replica.received == 2, "next frame")
	replica = Replica.new()
	message["codec"] = "packed1"
	_check(replica.welcome(message,sources,17), "packed join")
	_check(not _packed(replica,3,0,3.), "missing initial state")
	_check(_packed(replica,60,-1,60.), "keyframe")
	_check(not _packed(replica,60,60,0.), "duplicate packed tick")
	_check(not _packed(replica,63,60,0.,1), "unknown slot")
	_check(not _packed(replica,63,60,0.,0,true), "bad delta checksum")
	_check(_packed(replica,63,60,60.,0,false,true), "empty delta after corruption")
	_check(not _packed(replica,69,66,69.), "lost delta")
	_check(not _packed(replica,120,-1,0.,0,false,true), "incomplete keyframe")
	_check(replica.tick == 63 and replica.poses[1].origin.y == 60., "unchanged baseline")
	_check(_packed(replica,120,-1,120.) and _packed(replica,123,120,123.), "resync")
	_check(replica.poses[1].origin.y == 123. and replica.received == 4, "restored pose")
	print("REPLICA ", "FAIL" if failed else "PASS")
	quit(int(failed))
