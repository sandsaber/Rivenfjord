extends Node3D
## Each live take integrates Jolt at 60 Hz. The separate schedule comparison
## omits moving timber so both schedules see exactly the same inputs.
const Stage = preload("res://tools/wet_deck_stage.gd")
const Art = preload("res://tools/town_art.gd")
const MODES := ["pinned","pine","oak"]
const STEPS := 540
var no_samples := PackedFloat32Array()
var source := RivenVolume.new()
var pack := ""
var socket := StreamPeerTCP.new()
var report := {"failed":false,"live":[],"controls":[],"groups":[]}
var stage := Stage.new()
var pieces: Array[RigidBody3D] = []
var mound: Array[CollisionShape3D] = []
var paint := StandardMaterial3D.new()
var samples := PackedFloat32Array()


func _ready() -> void:
	_start.call_deferred()


func _new(oak: bool, wet: bool, support: int, pinned: bool, active: bool) -> RivenWetDeck:
	var d := RivenWetDeck.new()
	if not d.configure(source,pack,"mine:oak" if oak else "mine:pine",wet,support,pinned,active):
		report.failed = true
	return d


func _controls() -> void:
	for oak in [false,true]:
		for wet in [false,true]:
			for support in 3:
				var d := _new(oak,wet,support,true,true)
				var row := PackedInt64Array()
				for i in 200:
					row = d.step(no_samples)
					if row.size()!=27:
						report.failed = true
						return
				report.controls.append([oak,wet,support,row[1],row[3],row[4],row[5],row[10]+row[11]])
				await get_tree().process_frame
	var a := _new(false,true,0,false,false)
	var b := _new(false,true,0,false,true)
	for i in STEPS:
		var r := a.step(no_samples)
		var q := b.step(no_samples)
		if r.size()!=27 or q.size()!=27 or not a.same_state(b):
			report.failed = true
			return
		if i==131 and not b.capture():
			report.failed = true
		if i%45==0:
			await get_tree().process_frame
	if not b.restore():
		report.failed = true
		return
	for i in range(132,STEPS):
		b.step(no_samples)
	report.replay = a.same_state(b)
	if not report.replay:
		report.failed = true


func _solver(arm: int) -> Array:
	var start := Time.get_ticks_usec()
	var d := _new(false,true,0,arm==0,arm!=1)
	var setup := Time.get_ticks_usec()-start
	start = Time.get_ticks_usec()
	var visits := 0
	var regroup := 0
	var volume := 0
	var last := PackedInt64Array()
	for i in STEPS:
		last = d.step(no_samples)
		if last.size()!=27:
			report.failed = true
			return []
		visits += last[13]
		regroup += last[23]
		volume += last[21]
	return [setup,Time.get_ticks_usec()-start,visits,regroup,volume,last[2],last[15],last[18],last[25],last[26]]


func _timings(mode: int) -> void:
	await _controls()
	if report.failed:
		return
	var orders := [[0,1,2],[0,2,1],[1,0,2],[1,2,0],[2,0,1],[2,1,0]]
	orders.append_array(orders.duplicate())
	var random := RandomNumberGenerator.new()
	random.seed = 4407
	for i in range(11,0,-1):
		var j := random.randi_range(0,i)
		var swap: Array = orders[i]
		orders[i] = orders[j]
		orders[j] = swap
	for arm in 3:
		_solver(arm)
		await get_tree().process_frame
	for i in range(4*mode,4*mode+4):
		var group := [[],[],[]]
		for arm in orders[i]:
			group[arm] = _solver(arm)
			await get_tree().process_frame
		report.groups.append([orders[i],group])


func _box(body: PhysicsBody3D, at: Vector3, size: Vector3) -> CollisionShape3D:
	var c := CollisionShape3D.new()
	var shape := BoxShape3D.new()
	shape.size = size
	c.shape = shape
	c.position = at
	body.add_child(c)
	return c


func _build(oak: bool) -> void:
	add_child(stage)
	stage.setup()
	paint.vertex_color_use_as_albedo = true
	paint.vertex_color_is_srgb = true
	var channel := StaticBody3D.new()
	add_child(channel)
	_box(channel,Vector3(4,-.14,2),Vector3(8,.28,4))
	for z in [-.11,4.11]:
		_box(channel,Vector3(4,.8,z),Vector3(8,1.6,.2))
	for x in [-.11,8.11]:
		_box(channel,Vector3(x,.8,2),Vector3(.2,1.6,4))
	for z in 4:
		for x in 16:
			var c := _box(channel,Vector3((x+.5)*.5,0,z+.5),Vector3(.498,.1,.998))
			c.disabled = true
			mound.append(c)
	for i in 6:
		for j in 2:
			var body := RigidBody3D.new()
			body.freeze = true
			body.position = Vector3(2.875+i*.25,1.875,1.+2*j)
			body.can_sleep = false
			_box(body,Vector3.ZERO,Vector3(.244,.245,1.98))
			var art := Art.new()
			var color := Color("a35330") if oak else Color("de9348")
			art.box(Vector3.ZERO,Vector3(.246,.248,1.991),color.darkened(.05*(i%3)))
			for z in [-.84,.84]:
				art.box(Vector3(0.,.002,z),Vector3(.249,.252,.058),Art.TAR)
				art.box(Vector3(0.,.131,z),Vector3(.048,.014,.043),Art.GOLD)
			var model := MeshInstance3D.new()
			model.mesh = art.finish()
			model.material_override = paint
			body.add_child(model)
			add_child(body)
			pieces.append(body)
	samples.resize(12*8*10)


func _release(mass_g: int) -> void:
	for i in 12:
		var b := pieces[i]
		b.mass = mass_g*.0005
		b.freeze = false
		b.linear_velocity = Vector3((i/2-2.5)*.72,-.3,0)
		b.angular_velocity = Vector3((1. if i%2==0 else -1.)*1.35,0,0)


func _sample() -> void:
	for i in 12:
		var b := pieces[i]
		for j in 8:
			var k := (i*8+j)*10
			var offset := b.global_basis.z*(j-3.5)*.25
			var pos := b.global_position+offset
			var velocity := b.linear_velocity+b.angular_velocity.cross(offset)
			for axis in 3:
				samples[k+axis] = pos[axis]
				samples[k+3+axis] = velocity[axis]
			samples[k+6] = .25
			samples[k+7] = .0625
			samples[k+8] = .25
			samples[k+9] = b.mass/8.


func _push(forces: PackedFloat32Array) -> Vector3:
	var total := Vector3.ZERO
	for i in 12:
		var b := pieces[i]
		for j in 8:
			var k := 3*(8*i+j)
			var f := Vector3(forces[k],forces[k+1],forces[k+2])
			b.apply_force(f,b.global_basis.z*(j-3.5)*.25)
			total += f
	return total


func _bed(heights: PackedFloat32Array) -> void:
	# A coarse rigid contact surface. The solver retains the fine grid.
	for i in mound.size():
		var c := mound[i]
		var total := 0.
		var first := (i/16)*128+(i%16)*2
		for z in 4:
			total += heights[first+32*z]+heights[first+32*z+1]
		var h := total/8.
		if h<.02:
			c.disabled = true
		elif c.disabled or absf(h-c.shape.size.y)>.01:
			c.shape.size.y = h
			c.position.y = h*.5
			c.disabled = false


func _live(mode: int, film: bool) -> void:
	var d := _new(mode==2,true,0,mode==0,true)
	_build(mode==2)
	var released := false
	var grains := d.particles()
	stage.show_tick(0,d.surface(),grains,mode==0,false)
	for i in 4:
		await get_tree().physics_frame
	var last := Time.get_ticks_usec()
	for t in range(1,STEPS+1):
		var begin := Time.get_ticks_usec()
		var force := Vector3.ZERO
		if released:
			_sample()
		var row := d.step(samples if released else no_samples)
		if row.size()!=27:
			report.failed = true
			return
		if released:
			force = _push(d.forces())
		if row[1]==t:
			_release(row[5])
			released = true
		if released and (row[12]+row[14]>0 or t==420):
			grains = d.particles()
			_bed(d.bed())
		stage.show_tick(t-1,d.surface(),grains,mode==0,t>=420)
		var mean := Vector3.ZERO
		for piece in pieces:
			mean += piece.position/12.
		var owner := Time.get_ticks_usec()-begin
		if film and (t-1)%3==0:
			if OS.get_name()=="macOS":
				RenderingServer.force_draw(false,1./60.)
			else:
				await RenderingServer.frame_post_draw
			_send(2*((t-1)/3),get_viewport().get_texture().get_image().save_jpg_to_buffer(.94))
		await get_tree().physics_frame
		var now := Time.get_ticks_usec()
		report.live.append([Array(row),roundi(mean.x*1000),roundi(mean.y*1000),roundi(force.x),roundi(force.y),owner,now-last])
		last = now


func _start() -> void:
	var request := await _request()
	if request.x<0:
		return
	Engine.max_physics_steps_per_frame = 1
	var mode := request.x
	report.trial = MODES[mode]
	report.platform = OS.get_name()
	report.solver = get_world_3d().direct_space_state.get_class()
	var mesh := BoxMesh.new()
	mesh.size = Vector3(4.,.25,.25)
	pack = FileAccess.get_file_as_string("res://mine/timber.json")
	if not source.prepare(mesh,Vector3.ONE,.125,0,false,false) or source.poll()!=1:
		report.failed = true
	if not report.failed and request.y==0:
		await _timings(mode)
	if not report.failed:
		await _live(mode,request.y==1)
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	get_tree().quit(0)


func _send(index: int, data: PackedByteArray) -> void:
	socket.put_32(index)
	socket.put_u32(data.size())
	if socket.put_data(data)!=OK:
		get_tree().quit(2)


func _request() -> Vector2i:
	var port := int(OS.get_environment("RV_GALLERY_PORT")) if OS.has_environment("RV_GALLERY_PORT") else 42910
	if socket.connect_to_host("127.0.0.1",port)!=OK:
		get_tree().quit(2)
		return Vector2i(-1,0)
	var until := Time.get_ticks_msec()+12000
	while socket.get_status()!=StreamPeerTCP.STATUS_CONNECTED or socket.get_available_bytes()<2:
		socket.poll()
		if Time.get_ticks_msec()>until or socket.get_status()==StreamPeerTCP.STATUS_ERROR:
			get_tree().quit(2)
			return Vector2i(-1,0)
		await get_tree().process_frame
	return Vector2i(socket.get_u8(),socket.get_u8())
