extends Node3D
## Two presses use the same force ramp. Jolt takes over after the voxel split.
const Works = preload("res://mine/works.gd")
const Art = preload("res://tools/town_art.gd")
const CASES := [["dry",0,false,0],["wet",0,true,0],["cross",1,false,0],["damaged",0,false,30]]
const KEYS := ["mine:pine","mine:oak"]
const STEPS := 198
const Y := 1.77
var works := Works.new()
var camera := Camera3D.new()
var socket := StreamPeerTCP.new()
var beams: Array[RivenTimberBeam] = []
var report := {"trial":"timber","rows":[],"failed":false}
var gauges: Array[MeshInstance3D] = []


func _ready() -> void:
	_start.call_deferred()


func _room() -> void:
	add_child(works)
	works.pool.free()
	add_child(camera)
	camera.current = true
	camera.fov = 43.
	var sky := WorldEnvironment.new()
	var env := Environment.new()
	env.background_mode = Environment.BG_COLOR
	env.background_color = Color("10192a")
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.ambient_light_color = Color("bfd2ff")
	env.ambient_light_energy = .41
	env.tonemap_mode = Environment.TONE_MAPPER_FILMIC
	sky.environment = env
	add_child(sky)
	works.rng.seed = 596
	works.paint.vertex_color_use_as_albedo = true
	works.paint.vertex_color_is_srgb = true
	works.gem.shader = preload("res://mine/geode.gdshader")
	works.flame.emission_enabled = true
	works.flame.emission = Color("ff9c31")
	works.flame.emission_energy_multiplier = 5.
	works.flame.albedo_color = Color("f6c87d")
	var a := Art.new()
	for i in 28:
		a.box(Vector3((i-13.5)*.49,-.13,0),Vector3(.485,.26,9),Color("504045").lightened(.025*(i%3)))
	works._solid(Transform3D(Basis.IDENTITY,Vector3(0,-.25,0)),Vector3(15,.5,10))
	for i in 60:
		var p := Vector3((i%15-7)*1.09,(floori(i/15.)+.4)*1.35,-3.15+sin(i)*.31)
		a.box(p,Vector3(1.45,1.9,1.6),Color("414358").lightened(.025*(i%4)),Basis(Vector3.BACK,.2*cos(i)))
	for x in [-5.3,0.,5.3]:
		a.box(Vector3(x,2.4,-1.7),Vector3(.35,5.,.35),Works.WOOD)
		works._lantern(self,Vector3(x,2.54,-1.32),4.5)
	for side in [-1,1]:
		works._geode(Vector3(side*3.4,0.,-1.6),1.32,Works.ICE)
		works._light(self,Vector3(side*3.4,1.35,-1.2),Color("45cfed"),3.5,4.)
		works._light(self,Vector3(side*2.6,3.2,2.4),Color("ffd1a0"),5.5,4.)
		var x: float = side*2.49
		for edge in [-1,1]:
			var foot := Vector3(x+edge*1.91,0.,0.)
			a.box(foot+Vector3.UP*.74,Vector3(.29,1.48,.6),Works.WOOD)
			a.box(foot+Vector3.UP*1.55,Vector3(.32,.19,.63),Works.STEEL)
			works._solid(Transform3D(Basis.IDENTITY,foot+Vector3.UP*.8225),Vector3(.29,1.645,.6))
			a.box(foot+Vector3.UP*.15,Vector3(.42,.3,.76),Works.IRON)
			a.box(foot+Vector3(0,2.15,-.57),Vector3(.24,4.3,.24),Works.IRON)
			for j in 8:
				a.box(foot+Vector3(0,.42+j*.12,.308),Vector3(.14 if j%2 else .075,.014,.025),Works.BRASS)
			a.spar(foot+Vector3(0,3.17,-.57),foot+Vector3(-edge*.81,4.,-.57),.16,Works.WOOD)
		a.box(Vector3(x,4.02,-.26),Vector3(4.44,.36,1.06),Works.TAR)
		a.box(Vector3(x,2.92,0),Vector3(.235,1.88,.21),Works.STEEL)
		a.box(Vector3(x,2.036,0),Vector3(.68,.28,.66),Works.IRON)
		a.box(Vector3(x,2.10,0),Vector3(.70,.06,.68),Works.BRASS)
		a.box(Vector3(x,3.49,0),Vector3(.64,.74,.56),Works.IRON)
		for j in 5:
			a.box(Vector3(x,3.17+j*.147,0),Vector3(.69,.06,.62),Works.BRASS)
		works._sign("PINE" if side<0 else "OAK",Vector3(x,4.02,.29),Vector3.BACK,.0038)
		var bar := Art.new()
		bar.box(Vector3(.5,0,0),Vector3(1.,.092,.036),Color.WHITE)
		var mat := StandardMaterial3D.new()
		mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
		var gauge := works._batch(bar,self,mat)
		gauge.position = Vector3(x-1.86,3.75,.31)
		gauges.append(gauge)
	works._batch(a)


func _piece(i: int, side: int, row: Dictionary) -> RigidBody3D:
	var piece := RigidBody3D.new()
	piece.position = Vector3((i*2-1)*2.49+side,Y,0)
	piece.mass = row.mass_kg*.5
	piece.freeze = true
	var shape := CollisionShape3D.new()
	var box := BoxShape3D.new()
	box.size = Vector3(2,.25,.25)
	shape.shape = box
	piece.add_child(shape)
	var art := Art.new()
	var tint := Color("ecad58") if i==0 else Color("ad5930")
	if row.wet:
		tint = tint.darkened(.31)
	art.box(Vector3.ZERO,box.size,tint)
	for j in 12:
		var t := (j+.5)/12.-.5
		var col := tint.darkened(.12+.18*absf(sin(j*2.1)))
		if row.axis==0:
			art.box(Vector3(0,t*.23,.126),Vector3(1.99,.007,.003),col,Basis(Vector3.BACK,.004*sin(j)))
		else:
			art.box(Vector3(t*2.,0,.126),Vector3(.048,.243,.003),col)
	if row.damage>0:
		for j in 4:
			art.box(Vector3(-side*(.98-.042*j),-.055+j*.027,.129),Vector3(.066,.022,.006),Works.TAR,Basis(Vector3.BACK,side*.67))
	if row.finish:
		art.box(Vector3(side*.71,0,.131),Vector3(.12,.25,.008),Color("21ebe0"))
	works._batch(art,piece)
	add_child(piece)
	return piece


func _checkpoint(b: RivenTimberBeam) -> bool:
	var file := FileAccess.create_temp(FileAccess.READ_WRITE,"timber","bin")
	var bytes := b.save_beam()
	if file==null or bytes.is_empty() or not file.store_buffer(bytes):
		return false
	file.flush()
	file.seek(0)
	var before := b.inspect_beam(true)
	return b.begin_beam("mine:pine",2) and b.restore_beam(file.get_buffer(file.get_length())) \
		and b.inspect_beam(true)==before and b.save_beam()==bytes


func _run_case(spec: Array, film: bool, offset: int) -> bool:
	var rows := []
	var pieces := []
	for i in 2:
		var b := beams[i]
		if not b.begin_beam(KEYS[i],spec[1]) or not b.set_condition(0,spec[2],spec[3]):
			return false
		var bare := b.inspect_beam(true)
		if not b.set_condition(1,spec[2],spec[3]):
			return false
		var row := b.inspect_beam(true)
		bare.finish = 1
		if row!=bare or not _checkpoint(b) or row.cells!=PackedInt32Array([128]):
			return false
		row.test = spec[0]
		row.split_n = -1
		row.split_us = 0
		rows.append(row)
		gauges[i].material_override.albedo_color = Color("63ead2")
	for t in STEPS:
		var force_n := clampi(t-18,0,130)*100
		for i in 2:
			var row: Dictionary = rows[i]
			if row.split_n>=0:
				continue
			gauges[i].scale.x = maxf(.001,force_n*3.72/13000.)
			var b := beams[i]
			var begin := Time.get_ticks_usec()
			var split := b.apply_load(force_n,true)
			var cost := Time.get_ticks_usec()-begin
			if split<0:
				return false
			if split==1:
				row.split_us = cost
				row.split_n = force_n
				row.cells = b.inspect_beam(true).cells
				if row.cells!=PackedInt32Array([64,64]) or not _checkpoint(b) or b.apply_load(force_n,true)!=0:
					return false
				gauges[i].material_override.albedo_color = Color("ff8157")
				for j in 2:
					var piece: RigidBody3D = pieces[2*i+j]
					piece.mass = row.mass_kg*row.cells[j]/128.
					piece.freeze = false
					piece.linear_velocity = Vector3((2*j-1)*.52,-.32,0)
		if t==0:
			for i in 2:
				for side in [-1,1]:
					pieces.append(_piece(i,side,rows[i]))
		var u := float(t)/STEPS
		camera.position = Vector3(.56*sin(u*3.14),2.88+u*.44,7.71-.22*sin(u*3.14))
		camera.look_at(Vector3(0,2.03,0))
		await get_tree().physics_frame
		if film and t%3==0:
			await RenderingServer.frame_post_draw
			_send(2*((offset+t)/3),get_viewport().get_texture().get_image().save_jpg_to_buffer(.93))
	for i in 2:
		var row: Dictionary = rows[i]
		row.drop_mm = []
		for j in 2:
			var part: RigidBody3D = pieces[2*i+j]
			row.drop_mm.append(roundi((Y-part.position.y)*1000.))
			part.queue_free()
		report.rows.append(row)
	await get_tree().physics_frame
	return true


func _start() -> void:
	var request := await _request()
	if request.x<0:
		return
	report.platform = OS.get_name()
	report.solver = get_world_3d().direct_space_state.get_class()
	var source := RivenVolume.new()
	var mesh := BoxMesh.new()
	mesh.size = Vector3(4.,.25,.25)
	var pack := FileAccess.get_file_as_string("res://mine/timber.json")
	if not source.prepare(mesh,Vector3.ONE,.125,0,false,false) or source.poll()!=1:
		report.failed = true
	for i in 2:
		var beam := RivenTimberBeam.new()
		if not beam.configure(source,pack):
			report.failed = true
		beams.append(beam)
	_room()
	for k in CASES.size():
		if report.failed or not await _run_case(CASES[k],request.y==1,k*STEPS):
			report.failed = true
			break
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
