extends "res://mine/shift.gd"
## Fixed rail run through Deep Shift. Motion requests are in metres per 60 Hz tick.
const Walk = preload("res://tools/harbour_walk.gd")
const MODES := ["empty","pose","walk","cart","ghost","gate","lamp","collapse","shadow"]
const END := 600
const SPEED := 2.4
const START := 15.9
const GAP := 1.85
const GATE_Z := 23.55
var mode := "collapse"
var tick := 0
var cart: AnimatableBody3D
var gate: AnimatableBody3D
var drum: Node3D
var cables: Node3D
var lamp: SpotLight3D
var stride: ShaderMaterial
var wheels: Array[Node3D] = []
var contact := 0
var edit_us := 0
var stream_us := 0
var motion_us := 0


func _ready() -> void:
	mode = "lamp" if "--intact" in OS.get_cmdline_user_args() else "collapse"
	if not depart():
		push_error("Could not open the haul road")
		get_tree().quit(1)
	status = Label.new()
	status.position = Vector2(20,18)
	add_child(status)


func _input(event: InputEvent) -> void:
	if event is InputEventKey and event.pressed and not event.echo:
		match event.keycode:
			KEY_R: get_tree().reload_current_scene()
			KEY_SPACE:
				if tick<350:
					mode = "lamp" if mode=="collapse" else "collapse"
			KEY_ESCAPE: get_tree().quit()


func _physics_process(_dt: float) -> void:
	if tick<END and not advance_route():
		push_error("Haul route failed at tick %d" % tick)
		set_physics_process(false)
	status.text = "DEEP SHIFT   /   %s   ·   %d m   ·   %d pages\nSpace   toggle collapse before the cut      R   restart" % [
		mode.to_upper(),cart.position.z,pages.size()]


func _dress(id: int, parent: Node3D) -> void:
	super._dress(id,parent)
	if id%2:
		return
	# A walking board over the sleepers follows the lifetime of the rail page.
	var host: Works = parent.get_child(1)
	var board := StaticBody3D.new()
	board.collision_layer = 32
	board.position = Vector3(3.2,.144,(id*8+8)*STEP)
	host.add_child(board)
	var art := Art.new()
	for i in 3:
		art.box(Vector3((i-1)*.29,0,0),Vector3(.28,.04,6.4),Works.WOOD.lightened(.06*i))
	host._batch(art,board)
	var shape := CollisionShape3D.new()
	var box := BoxShape3D.new()
	box.size = Vector3(.87,.04,6.4)
	shape.shape = box
	board.add_child(shape)


func _miner() -> void:
	player = CharacterBody3D.new()
	player.collision_mask = 2|4|8|16|32
	player.position = Vector3(3.2,.165,START-GAP)
	var shape := CollisionShape3D.new()
	var capsule := CapsuleShape3D.new()
	capsule.height = 2.
	capsule.radius = .32
	shape.shape = capsule
	shape.position.y = 1.
	player.add_child(shape)
	add_child(player)
	var walk := Walk.new()
	stride = walk.material
	stride.shader = Walk.WALK
	stride.set_shader_parameter("walking",mode!="pose")
	var mesh := MultiMesh.new()
	mesh.transform_format = MultiMesh.TRANSFORM_3D
	mesh.use_custom_data = true
	mesh.mesh = walk._model(0,true)
	walk.free()
	mesh.instance_count = 1
	mesh.set_instance_transform(0,Transform3D.IDENTITY)
	mesh.set_instance_custom_data(0,Color(1,0,0,1))
	var model := MultiMeshInstance3D.new()
	model.multimesh = mesh
	player.add_child(model)
	if mode in ["lamp","collapse","shadow"]:
		lamp = SpotLight3D.new()
		lamp.light_color = Color("ffe6af")
		lamp.light_energy = 5.
		lamp.spot_range = 9.
		lamp.shadow_enabled = mode=="shadow"
		lamp.spot_angle = 33.
		player.add_child(lamp)


func _wagon(host: Works) -> void:
	cart = host._cart(Transform3D(Basis.IDENTITY,Vector3(3.2,-.045,START)),true)
	cart.collision_layer = 16
	cart.collision_mask = 2|4|8
	# Include the projecting buffers in the sweep.
	var shape: CollisionShape3D = cart.get_child(1)
	shape.shape.size = Vector3(1.64,1.65,2.4)
	shape.position.y = 1.15
	for side in [-1,1]:
		for z in [-.64,.64]:
			var hub := Art.new()
			hub.box(Vector3.ZERO,Vector3(.03,.32,.034),Works.BRASS)
			var node := host._batch(hub,cart)
			node.position = Vector3(side*.73,.52,z)
			wheels.append(node)


func _winch(host: Works) -> void:
	gate = AnimatableBody3D.new()
	gate.sync_to_physics = false
	gate.position = Vector3(3.2,0,GATE_Z)
	gate.collision_layer = 0 if mode=="ghost" else 8
	gate.collision_mask = 0
	host.add_child(gate)
	var shape := CollisionShape3D.new()
	var box := BoxShape3D.new()
	box.size = Vector3(2.6,1.5,.20)
	shape.shape = box
	shape.position.y = 1.05
	gate.add_child(shape)
	var bars := Art.new()
	for i in 9:
		bars.box(Vector3((i-4)*.3,1.05,0),Vector3(.075,1.5,.12),Works.STEEL)
	for y in [.4,1.69]:
		bars.box(Vector3(0,y,0),Vector3(2.6,.19,.2),Works.RUST)
		for j in 7:
			bars.box(Vector3((j-3)*.355,y,-.106),Vector3(.12,.21,.022),Works.BRASS,Basis(Vector3.BACK,-.44))
	host._batch(bars,gate)
	var frame := Art.new()
	var shaft := Art.new()
	var lines := Art.new()
	host._ring(shaft,Vector3.ZERO,Vector3.RIGHT,.15,3.,Works.IRON)
	for side in [-1,1]:
		lines.box(Vector3(side*1.14,-.5,-.1),Vector3(.046,1.,.046),Works.STEEL)
		frame.box(Vector3(side*1.41,2.28,0),Vector3(.22,4.56,.31),Works.END_GRAIN)
		host._ring(shaft,Vector3(side*1.14,0,0),Vector3.RIGHT,.32,.21,Works.RUST)
		for i in 6:
			shaft.box(Vector3(side*1.14,0,0),Vector3(.23,.71,.043),Works.BRASS,Basis(Vector3.RIGHT,i*PI/6))
	host._batch(frame,host).position = gate.position
	drum = host._batch(shaft,host)
	drum.position = gate.position+Vector3.UP*4.48
	cables = host._batch(lines,host)
	cables.position = drum.position
	cables.scale.y = 2.8


func depart() -> bool:
	setup()
	if not _sync(39,false) or mine.dig(Vector3i(5,1,31),Vector3i(11,9,33))!=96 or not _publish():
		return false
	if mode!="empty":
		_miner()
	if mode not in ["empty","pose","walk"]:
		var host := Works.new()
		host.paint.vertex_color_use_as_albedo = true
		host.paint.vertex_color_is_srgb = true
		host.rng.seed = 73
		add_child(host)
		host.add_child(host.pool)
		_wagon(host)
		if mode!="cart":
			_winch(host)
	_view(START)
	return true


func _drive() -> void:
	contact = 0
	if gate:
		gate.position.y = 2.45*smoothstep(212.,274.,tick)
		drum.rotation.x = gate.position.y/.32
		cables.scale.y = 2.8-gate.position.y
	var target := 33.9
	if cart:
		var hit := cart.move_and_collide(Vector3.BACK*clampf(target-cart.position.z,0.,SPEED/60.))
		if hit:
			var body := hit.get_collider()
			contact = 8 if body==gate else (4 if body==roofs.get(1) else -1)
		for hub in wheels:
			hub.rotation.x = (cart.position.z-START)/.235
		target = cart.position.z
	if player:
		player.velocity = Vector3(0,-1.,clampf((target-GAP-player.position.z)*60.,0.,SPEED))
		player.move_and_slide()
		var cycle := (player.position.z-START+GAP)/1.2
		stride.set_shader_parameter("seconds",cycle)
		if lamp:
			var yaw := .18*sin(cycle*1.6)
			lamp.rotation = Vector3(.055,PI-yaw,0)
			lamp.position = Vector3(-.34*sin(yaw),1.885-.022*cos(2.*TAU*cycle),.34*cos(yaw))


func _view(z: float) -> void:
	var side := 1.02*cos(tick*.012)
	# Pass below the lifted gate before looking over the cart at the next span.
	var approach := smoothstep(306.,382.,tick)
	var rise := smoothstep(384.,415.,tick)
	camera.position = Vector3(3.2+side,2.29-.18*approach+1.1*rise,minf(25.55,z-5.3+1.68*approach))
	camera.look_at(Vector3(3.2-side*.32,1.47,minf(31.,z+.55)))


func advance_route() -> bool:
	tick += 1
	# Keep the observer independent of contact, including after the roof falls.
	var travel := tick-clampi(tick-158,0,97)
	var z := minf(32.4,START+travel*SPEED/60.)
	var start := Time.get_ticks_usec()
	if not _sync(floori(z/STEP),false):
		return false
	stream_us = Time.get_ticks_usec()-start
	edit_us = 0
	if mode=="collapse" and tick in [350,388]:
		start = Time.get_ticks_usec()
		var x := 3 if tick==350 else 11
		if mine.dig(Vector3i(x,1,79),Vector3i(x+2,9,81))!=32 or not _publish():
			return false
		edit_us = Time.get_ticks_usec()-start
	if tick%2==0:
		if not _step():
			return false
		_display()
	start = Time.get_ticks_usec()
	_drive()
	motion_us = Time.get_ticks_usec()-start
	_view(z)
	return true
