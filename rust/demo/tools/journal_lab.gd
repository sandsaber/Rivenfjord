extends Node3D
const Wall = preload("res://tools/journal_wall.gd")
const Works = preload("res://mine/works.gd")
const Art = preload("res://tools/town_art.gd")
const STEPS := 600
const ORDERS := ["ABC","BCA","CAB","CBA","ACB","BAC"]
var wall: Wall
var works := Works.new()
var camera := Camera3D.new()
var cart: Node3D
var socket := StreamPeerTCP.new()
var report := {"seed":73191,"groups":[],"checks":[]}
var marker := Node3D.new()


func _ready() -> void:
	if wall==null:
		wall = Wall.new()
	_start.call_deferred()


func _room() -> void:
	add_child(works)
	works.pool.free()
	add_child(wall)
	add_child(camera)
	camera.current = true
	camera.near = .035
	camera.fov = 56.
	var sky := WorldEnvironment.new()
	var env := Environment.new()
	env.background_mode = Environment.BG_COLOR
	env.background_color = Color("10192a")
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.ambient_light_color = Color("adcbff")
	env.ambient_light_energy = .32
	env.tonemap_mode = Environment.TONE_MAPPER_FILMIC
	sky.environment = env
	add_child(sky)
	works.rng.seed = report.seed
	works.paint.vertex_color_use_as_albedo = true
	works.paint.vertex_color_is_srgb = true
	works.gem.shader = preload("res://mine/geode.gdshader")
	works.flame.emission_enabled = true
	works.flame.emission = Color("ff9c31")
	works.flame.emission_energy_multiplier = 5.
	works.flame.albedo_color = Color("f6c87d")
	var a := Art.new()
	a.box(Vector3(0,-.18,0),Vector3(10,.25,18),Color("352c39"))
	for side in [-1,1]:
		for i in 12:
			var p := Vector3((2.64+.11*sin(i))*side,1.3,-4.5+i*.91)
			a.box(p,Vector3(1.,4.,1.4),Color("4b4356").lightened(.05*(i%3)),Basis(Vector3.BACK,.08*sin(i)))
		a.box(Vector3(1.91*side,1.2,0),Vector3(.61,2.4,.51),Works.TAR)
		for z in [-2.9,-.38,1.9,4.2]:
			var x: float = side*(1.68 if z==-.38 else 1.98)
			a.box(Vector3(x,1.42,z),Vector3(.24,2.94,.26),Works.WOOD)
			a.spar(Vector3(x,2.03,z),Vector3(x*.65,2.65,z),.14,Works.END_GRAIN)
			for y in [.21,1.9,2.55]:
				a.box(Vector3(x,y,z),Vector3(.29,.11,.31),Works.IRON)
		a.spar(Vector3(side*.257,.04,-6),Vector3(side*.257,.04,6),.055,Works.STEEL)
		works._lantern(self,Vector3(side*1.41,1.67,-.50),3.7)
	for z in [-2.9,-.38,1.9,4.2]:
		a.box(Vector3(0,2.68,z),Vector3(4.5,.29,.27),Works.WOOD)
	for i in 43:
		a.box(Vector3(0,-.024,-6.+i*.29),Vector3(.86,.066,.12),Works.TRACK)
	a.box(Vector3(0,3.35,0),Vector3(6,1.,16),Works.TAR)
	a.box(Vector3(0,1.55,5.6),Vector3(6.,4.,.46),Color("433954"))
	for i in 96:
		var side := 1. if i%2 else -1.
		var p := Vector3(side*works.rng.randf_range(1.02,1.96),.01,works.rng.randf_range(-3.1,-.38))
		a.box(p,Vector3.ONE*works.rng.randf_range(.04,.19),Color("5f5160"),Basis.from_euler(Vector3(i*.2,i*.87,i*.61)))
	works._batch(a)
	works._sign("HAULAGE   /   04",Vector3(0,2.685,-.535),Vector3.FORWARD,.0025)
	works._geode(Vector3(.46,0.,3.4),1.75,Works.JADE)
	works._geode(Vector3(-.69,0.,2.57),1.14,Works.ICE)
	works._light(self,Vector3(0,1.24,1.16),Color("45f4ec"),4.,5.)
	cart = works._cart(Transform3D.IDENTITY,true)
	cart.scale = Vector3.ONE*.42
	cart.collision_layer = 0
	cart.collision_mask = 0
	add_child(marker)
	var guide := Art.new()
	for x in [-.60,.60]:
		guide.box(Vector3(x,.6,-.21),Vector3(.019,1.2,.015),Color.WHITE)
	guide.box(Vector3(0,1.2,-.21),Vector3(1.2,.019,.015),Color.WHITE)
	var amber := StandardMaterial3D.new()
	amber.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	amber.albedo_color = Color("ffb744")
	works._batch(guide,marker,amber)
	_view(0)


func _view(t: int) -> void:
	marker.visible = t>=144 and t<210
	var x := lerpf(-.82,.33,smoothstep(0.,195.,t))
	var eye := Vector3(x,1.49,-3.78)
	var target := Vector3(0,1.09,0)
	var u := smoothstep(200.,308.,t)-smoothstep(402.,520.,t)
	eye = eye.lerp(Vector3(1.02,1.03,-2.89),u)
	target = target.lerp(Vector3(0,.63,0),u)
	camera.position = eye
	camera.look_at(target)
	cart.position = Vector3(0,-.057,lerpf(-2.44,1.7,smoothstep(292.,447.,t)))


func _check(t: int) -> void:
	var count := wall.check(t)
	var clear := wall.clear_path()
	report.checks.append([t,count,clear])
	if clear!=(t in [3,4]):
		wall.failed = true


func _audit(arm: String,film: bool) -> void:
	wall.reset(arm,true)
	var old := {}
	var delayed := {}
	var checkpoint := FileAccess.create_temp(FileAccess.READ_WRITE,"rd41","bin")
	if not checkpoint:
		wall.failed = true
		return
	var support := 0
	for frame in STEPS:
		match frame:
			0:
				if arm=="C":
					support = wall.logbook.request(1,PackedInt32Array([0,0,0,5]))
			60:
				wall.publish(wall.edit(1))
				if arm=="C" and not wall.logbook.accept(1,support):
					wall.failed = true
			144:
				old = wall.edit(2)
			210:
				if not wall.publish(wall.edit(3)):
					wall.failed = true
				checkpoint.store_buffer(wall.cells.get_channel_as_byte_array(Wall.COLOR))
				checkpoint.flush()
			276:
				report.late = wall.publish(old)
			345:
				if not wall.edit(4).is_empty():
					wall.failed = true
			479:
				delayed = wall.build(4)
			480:
				wall.publish(wall.edit(5))
			540:
				# Hold an extra job with current content across a reload.
				var reload_job := wall.build(5)
				var restored := VoxelBuffer.new()
				restored.create(Wall.SIZE.x,Wall.SIZE.y,Wall.SIZE.z)
				checkpoint.seek(0)
				var saved := checkpoint.get_buffer(checkpoint.get_length())
				report.saved_bytes = saved.size()
				if not restored.set_channel_from_byte_array(Wall.COLOR,saved):
					wall.failed = true
				if RivenEditJournal.apply_untracked(restored,Wall.ORIGIN,4,wall.commands[4])!=0:
					wall.failed = true
				if RivenEditJournal.apply_untracked(restored,Wall.ORIGIN,5,wall.commands[5])!=1:
					wall.failed = true
				wall.cells = restored
				wall.reload_neighbour(6)
				report.reload = wall.publish(reload_job)
				report.repair = wall.publish(delayed)
		const CHECKS := {3:0,63:1,147:2,213:3,279:3,348:4,483:5,543:5}
		if CHECKS.has(frame):
			_check(CHECKS[frame])
		if film:
			_view(frame)
			if frame%3==0:
				await RenderingServer.frame_post_draw
				_send(2*(frame/3),get_viewport().get_texture().get_image().save_jpg_to_buffer(.93))
			await get_tree().process_frame
		elif frame in [0,60,144,210,276,345,480,540]:
			await get_tree().physics_frame
			await get_tree().physics_frame
	checkpoint.close()
	report.events = wall.events
	report.trace = wall.trace
	if wall.logbook:
		var history := wall.logbook.since(0)
		report.regions = Array(history.regions)
		report.changed = history.changes.size()/7
		report.reads = Array(wall.reads)


func _measure(arm: String) -> Array:
	wall.reset(arm,false)
	await get_tree().physics_frame
	var start := Time.get_ticks_usec()
	var last := start
	var cart_start := 0
	var latency := 0
	var busy := 0
	var intervals := []
	for t in range(1,6):
		var begin := Time.get_ticks_usec()
		if t==3:
			cart_start = begin
		var job := wall.edit(t)
		if not job.is_empty() and not wall.publish(job):
			wall.failed = true
		busy += Time.get_ticks_usec()-begin
		await get_tree().physics_frame
		if wall.clear_path()!=(t in [3,4]):
			wall.failed = true
		var end := Time.get_ticks_usec()
		intervals.append(end-last)
		last = end
		if t==3:
			latency = end-cart_start
	# All builds are synchronous in this arm. Drain the last rendered frame.
	await RenderingServer.frame_post_draw
	return [arm,wall.writes_us,wall.rebuild_us,busy,latency,Time.get_ticks_usec()-start,intervals]


func _start() -> void:
	var request := await _request()
	if request.x<0:
		return
	var film := request.y==1
	report.trial = "baseline" if request.x==0 else "journal"
	report.platform = OS.get_name()
	report.solver = get_world_3d().direct_space_state.get_class()
	_room()
	await _audit("A" if request.x==0 else "C",film)
	if not film:
		for arm in "ABC":
			await _measure(arm)
		for i in 6:
			var order: String = ORDERS[i if request.x==0 else 5-i]
			var group := []
			for arm in order:
				group.append(await _measure(arm))
			report.groups.append(group)
	report.failed = wall.failed
	print("JOURNAL ",report.trial," ",report.checks," failed=",wall.failed)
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
