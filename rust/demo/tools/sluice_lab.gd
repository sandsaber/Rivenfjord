extends "res://tools/wet_deck_lab.gd"
## Prescribe two upstream baffles independently of the collapsing timber.
## The water sees 96 disjoint samples in either traversal order.
const CASES := ["open","held","lift","braced"]
var gates: Node3D
var planks: Array[Node3D] = []


func _height(t: int, mode: int) -> float:
	var down := smoothstep(122.,168.,t)
	if mode==0:
		down = 0.
	elif mode>=2:
		down -= smoothstep(350.,390.,t)
	return 1.15-.975*down


func _gate(t: int, mode: int, reverse: bool) -> PackedFloat32Array:
	if t<=122 or mode==0 or (mode>=2 and t>390):
		return no_samples
	var y := _height(t,mode)
	var v := (y-_height(t-1,mode))*60.
	var packet := PackedFloat32Array()
	packet.resize(960)
	for i in 96:
		var j := (95-i if reverse else i)*10
		var z := i/8
		packet[j] = .625+.25*(i%8)
		packet[j+1] = y
		packet[j+2] = .125+.25*(z if z<6 else z+4)
		packet[j+4] = v
		packet[j+6] = .35
		packet[j+7] = .0625
		packet[j+8] = .25
		packet[j+9] = 45.
	return packet


func _rig(mode: int) -> void:
	add_child(stage)
	stage.setup()
	gates = Node3D.new()
	stage.add_child(gates)
	gates.visible = mode!=0
	var art := Art.new()
	for z in [.75,3.25]:
		for i in 8:
			art.box(Vector3(.625+.25*i,0,z),Vector3(.245,.35,1.49),Color("bc6735").lightened(.025*(i%3)))
		for x in [.68,2.32]:
			art.box(Vector3(x,.174,z),Vector3(.084,.052,1.45),Stage.IRON)
			for offset in [-.54,.54]:
				art.box(Vector3(x,.22,z+offset),Vector3.ONE*.065,Stage.BRASS)
	stage._batch(art).reparent(gates,false)
	for i in 6:
		for j in 2:
			var deck := Art.new()
			deck.box(Vector3.ZERO,Vector3(.244,.245,1.98),Stage.WOOD.lightened(i*.025))
			for z in [-.83,.83]:
				deck.box(Vector3(0,0,z),Vector3(.248,.249,.06),Stage.IRON)
			var plank := stage._batch(deck)
			plank.position = Vector3(2.875+i*.25,1.875,1.+2*j)
			planks.append(plank)


func _display_state(t: int, mode: int, d: RivenWetDeck) -> void:
	gates.position.y = _height(t,mode)
	var open := smoothstep(121.,138.,t)
	for i in planks.size():
		var side := 1. if i%2 else -1.
		planks[i].rotation.x = -side*open*PI*.5
		planks[i].position.y = 1.875-open
		planks[i].position.z = 2.+side*(2.-cos(open*PI*.5))
	stage.show_tick(t-1,d.surface(),d.particles(),mode==3,t>=420)


func _replay(mode: int, film: bool) -> bool:
	var dense := _new(false,true,0,mode==3,false)
	var active := _new(false,true,0,mode==3,true)
	var backward := _new(false,true,0,mode==3,false)
	var restored: RivenWetDeck
	var checkpoints := []
	if film:
		_rig(mode)
	else:
		stage.camera.free()
		stage.free()
	for t in range(1,STEPS+1):
		var input := _gate(t,mode,false)
		var a: PackedInt64Array
		var b: PackedInt64Array
		if t%4<2:
			a = dense.step(input)
			b = active.step(input)
		else:
			b = active.step(input)
			a = dense.step(input)
		var c := backward.step(_gate(t,mode,true))
		if a.size()!=27 or b.size()!=27 or c.size()!=27 or not dense.same_state(active) or not dense.same_state(backward):
			push_error("Schedule or baffle order changed the state on tick %d" % t)
			return false
		if restored:
			if restored.step(input).size()!=27 or not restored.same_state(dense):
				return false
		if mode!=3 and t in [348,419,420]:
			var bytes := dense.save_field()
			restored = _new(false,true,0,false,false)
			if bytes.is_empty() or restored.load_field(bytes)!=t or not restored.same_state(dense):
				push_error("Field recovery failed on tick %d" % t)
				return false
			checkpoints.append([t,bytes.size(),Marshalls.raw_to_base64(bytes).sha256_text()])
		var row := Array(a)
		row.append_array([b[13],b[24]])
		report.live.append(row)
		if film and (t-1)%3==0:
			_display_state(t,mode,dense)
			await RenderingServer.frame_post_draw
			_send(2*((t-1)/3),get_viewport().get_texture().get_image().save_jpg_to_buffer(.94))
		elif not film and t%32==0:
			await get_tree().process_frame
	report.checkpoints = checkpoints
	return not report.failed


func _start() -> void:
	var request := await _request()
	if request.x<0 or request.x>=CASES.size():
		get_tree().quit(2)
		return
	report.trial = CASES[request.x]
	report.platform = OS.get_name()
	var mesh := BoxMesh.new()
	mesh.size = Vector3(4.,.25,.25)
	pack = FileAccess.get_file_as_string("res://mine/timber.json")
	report.failed = not source.prepare(mesh,Vector3.ONE,.125,0,false,false) or source.poll()!=1
	if not report.failed:
		report.failed = not await _replay(request.x,request.y==1)
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	get_tree().quit(int(report.failed))
