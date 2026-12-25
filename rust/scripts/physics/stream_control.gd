extends SceneTree
## D2 reference. Use the existing Deep Shift bodies and real Jolt sweeps.
class Reference extends "res://tools/shift_lab.gd":
	func _ready() -> void:
		pass


func _initialize() -> void:
	_start.call_deferred()


func _start() -> void:
	var args := OS.get_cmdline_user_args()
	if args.is_empty() or not await _compare(args):
		quit(1)
		return
	print("D2 CONTROL OK")
	quit(0)


func _compare(args: PackedStringArray) -> bool:
	var scene := Reference.new()
	root.add_child(scene)
	scene.setup()
	if args.size()>1:
		var records := scene.Store.read(args[1])
		scene.clock = scene.mine.restore(records)
		if scene.clock!=45:
			return false
	if not scene._sync(32,true):
		return false
	var checks := []
	for tick in range(scene.clock if scene.clock else 1,47):
		if tick>scene.clock:
			var removed := 0
			match tick:
				12,21,30,42: removed = scene._cut(tick)
				29: removed = scene.mine.dig(Vector3i(7,1,31),Vector3i(9,7,32))
				43: removed = scene._cut(42)
				44: removed = scene._cut(215)
				45: removed = scene._cut(240)
				46: removed = scene.mine.dig(Vector3i(5,7,31),Vector3i(11,9,33))
			if removed<0 or not scene._publish() or not scene._step():
				return false
		if tick not in [27,29,30,42,43,44,45,46]:
			continue
		await physics_frame
		await physics_frame
		var results := []
		for location in [32,40]:
			scene._probe(tick,location,location==40,0)
			results.append_array(scene.report.probes.back().slice(2,4))
		var audit := HashingContext.new()
		audit.start(HashingContext.HASH_SHA256)
		for id in [2,4,5]:
			var body: StaticBody3D = scene.pages[id].get_child(0)
			var faces: PackedVector3Array = body.get_child(0).mesh.get_faces()
			if faces.is_empty() or faces!=body.get_child(1).shape.get_faces():
				return false
			audit.update(body.get_meta("cells").get_channel_as_byte_array(scene.COLOR))
			audit.update(faces.to_byte_array())
		checks.append([tick,results,audit.finish().hex_encode(),scene.Store.digest(scene.mine)])
		if tick==27 and scene.Store.save(args[0]+"/seed",0,scene.mine)<=0:
			return false
	var file := FileAccess.open(args[0]+("/restored.json" if args.size()>1 else "/control.json"),FileAccess.WRITE)
	if not file:
		return false
	file.store_string(JSON.stringify(checks))
	scene.free()
	return true
