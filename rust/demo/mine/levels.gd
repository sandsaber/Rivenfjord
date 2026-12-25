extends Node3D
## Underflow. The two voxel layers in each slab control both Jolt and flow.
const Art = preload("res://tools/town_art.gd")
const Works = preload("res://mine/works.gd")
const Pick = preload("res://mine/pick.gd")
const SAVE := "user://underflow"
const STEP := .5
const TINT := [Color("56e8ff"),Color("bb93ff"),Color("52ffc9")]
var world := RivenMineLevels.new()
var updates := preload("res://mine/update_policy.gd").new()
var camera := Camera3D.new()
var mesher := VoxelMesherCubes.new()
var slabs: Array[StaticBody3D] = []
var pools: Array[ImageTexture] = []
var materials: Array[ShaderMaterial] = []
var jets := MultiMesh.new()
var fall := ShaderMaterial.new()
var tick := 0
var state := PackedInt64Array()
var manual := false
var player: CharacterBody3D
var pick := Pick.new()
var view := -1
var timer := 0.
var hud: Label
var last_saved := 0
var splashes := MultiMesh.new()
var pending := Vector2(-1,-1)
var failed := false


func _height(level: int) -> float:
	return 5.*(2-level)


func _decorate(level: int) -> Works:
	var host := Works.new()
	add_child(host)
	host.add_child(host.pool)
	host.position.y = _height(level)
	host.rng.seed = 18397+level
	host.paint.vertex_color_use_as_albedo = true
	host.paint.vertex_color_is_srgb = true
	host.gem.shader = preload("res://mine/geode.gdshader")
	host.flame.emission_enabled = true
	host.flame.emission = Color("ffc169")
	host.flame.emission_energy_multiplier = 4.
	var a := Art.new()
	for x in range(-4,36):
		for y in range(-2,9):
			if x>=0 and x<32 and y<8 and y>=0:
				if x in [2,3,4,27,28,29] and y<6:
					continue
			var side := x<0 or x>=32
			var extent := host.rng.randf_range(3.,7.) if side else host.rng.randf_range(.8,1.5)
			var pos := Vector3((x+.5)*STEP,(y+.5)*STEP,extent*.5-.96)
			a.box(pos,Vector3(.51,.515,extent),Color("47465c").lightened(host.rng.randf_range(-.08,.14)))
	for x in [1.75,14.25]:
		for dx in [-.93,.93]:
			a.box(Vector3(x+dx,1.56,.60),Vector3(.25,3.12,.24),Works.WOOD)
		a.box(Vector3(x,3.18,.60),Vector3(2.4,.28,.32),Works.END_GRAIN)
	for x in [.65,5.25,10.75,15.35]:
		a.box(Vector3(x,1.98,2.),Vector3(.22,3.96,.28),Works.WOOD)
		for y in [.2,2.44,3.44]:
			a.box(Vector3(x,y,2.),Vector3(.26,.13,.31),Works.IRON)
		for side in [-1,1]:
			a.spar(Vector3(x,2.63,2.),Vector3(x+side*1.1,3.8,2.),.15,Works.END_GRAIN)
		a.box(Vector3(x,3.8,2.76),Vector3(.27,.29,5.45),Works.WOOD)
	a.box(Vector3(8,3.83,2.),Vector3(16,.33,.32),Works.END_GRAIN)
	for z in [1.,2.22]:
		a.box(Vector3(8,.19,z),Vector3(16,.11,.09),Works.STEEL)
	for j in 22:
		a.box(Vector3(.4+.72*j,.07,1.62),Vector3(.25,.135,1.83),Works.WOOD)
	for x in [2.4,8.,13.6]:
		host._lantern(host,Vector3(x,3.34,2.21),4.3)
	for x in [.58,15.42]:
		var axis := Vector3(1 if x<8 else -1,1.,.1).normalized()
		host._geode(Vector3(x,.66,4.7),1.72,TINT[level],axis)
	host._light(host,Vector3(7.5,2.4,3.4),TINT[level],6.,1.4)
	host._cart(Transform3D(Basis(Vector3.UP,PI/2.),Vector3([11.8,3.3,9.5][level],0,1.62)),true)
	for x in [1.1,14.9]:
		a.box(Vector3(x,2.6,2.37),Vector3(1.3,.57,.12),Works.TAR)
		host._sign("0%d"%(level+1),Vector3(x,2.6,2.45),Vector3.BACK,.007)
	# Retaining walls keep the cutaway open to the viewer.
	for x in [.25,15.75]:
		host._solid(Transform3D(Basis.IDENTITY,Vector3(x,2.,3.)),Vector3(.5,4.,6.))
	for z in [.25,5.75]:
		host._solid(Transform3D(Basis.IDENTITY,Vector3(8.,2.,z)),Vector3(16.,4.,.5))
	host._batch(a)
	return host


func _rebuild(level: int) -> bool:
	var cells := VoxelBuffer.new()
	cells.create(34,4,14)
	if not cells.set_channel_from_byte_array(VoxelBuffer.CHANNEL_COLOR,world.slab(level)):
		return false
	var pair := mesher.build_mesh_with_collision(cells)
	if not pair.get("mesh") or not pair.get("shape"):
		return false
	slabs[level].get_child(0).mesh = pair.mesh
	slabs[level].get_child(1).shape = pair.shape
	return true


func _setup() -> bool:
	var bg := WorldEnvironment.new()
	var env := Environment.new()
	env.background_mode = Environment.BG_COLOR
	env.background_color = Color("0d1020")
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.ambient_light_color = Color("acbcfe")
	env.ambient_light_energy = .42
	env.tonemap_mode = Environment.TONE_MAPPER_FILMIC
	bg.environment = env
	add_child(bg)
	var sun := DirectionalLight3D.new()
	sun.rotation_degrees = Vector3(-35,-24,0)
	sun.light_energy = .63
	sun.light_color = Color("d7eaff")
	add_child(sun)
	add_child(camera)
	camera.current = true
	camera.near = .055
	_overview()
	var palette := VoxelColorPalette.new()
	var colors := ["00000000","655777","524965","645979","59495c","807398","af9274","e89849"]
	for i in colors.size():
		palette.set_color(i,Color(colors[i]))
	mesher.set_palette(palette)
	mesher.set_color_mode(VoxelMesherCubes.COLOR_MESHER_PALETTE)
	var finish := ShaderMaterial.new()
	finish.shader = preload("res://tools/journal_wall.gdshader")
	mesher.set_material_by_index(0,finish)
	for level in 3:
		var host := _decorate(level)
		if level==0:
			camera.add_child(pick)
			pick.equip(host)
			pick.hide()
		var body := StaticBody3D.new()
		body.collision_layer = 2<<level
		body.position.y = _height(level)-1.
		add_child(body)
		slabs.append(body)
		var surface := MeshInstance3D.new()
		var shape := CollisionShape3D.new()
		surface.scale = Vector3.ONE*STEP
		shape.scale = surface.scale
		body.add_child(surface)
		body.add_child(shape)
		if not _rebuild(level):
			return false
		var texture := ImageTexture.create_from_image(Image.create_empty(32,12,false,Image.FORMAT_RGBAH))
		var liquid := ShaderMaterial.new()
		liquid.shader = preload("res://mine/level_pool.gdshader")
		liquid.set_shader_parameter("levels",texture)
		liquid.set_shader_parameter("deep",Color("083966"))
		var volume := BoxMesh.new()
		volume.size = Vector3(15,1,3.5)
		volume.subdivide_width = 59
		volume.subdivide_depth = 13
		volume.material = liquid
		var pool := MeshInstance3D.new()
		pool.mesh = volume
		pool.position = Vector3(8,_height(level),3.75)
		pool.extra_cull_margin = 3.
		pool.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		add_child(pool)
		pools.append(texture)
		materials.append(liquid)
	var jet := BoxMesh.new()
	jet.size = Vector3.ONE
	fall.shader = preload("res://mine/level_fall.gdshader")
	jet.material = fall
	jets.transform_format = MultiMesh.TRANSFORM_3D
	jets.mesh = jet
	var spray := MultiMeshInstance3D.new()
	spray.multimesh = jets
	spray.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(spray)
	var foam := BoxMesh.new()
	foam.size = Vector3.ONE
	var white := StandardMaterial3D.new()
	white.albedo_color = Color("cbffff")
	white.emission_enabled = true
	white.emission = Color("88dcff")
	foam.material = white
	splashes.transform_format = MultiMesh.TRANSFORM_3D
	splashes.mesh = foam
	var mist := MultiMeshInstance3D.new()
	mist.multimesh = splashes
	mist.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(mist)
	_display()
	return true


func _overview() -> void:
	camera.fov = 46.
	camera.position = Vector3(9.4,13.4,23.8)
	camera.look_at(Vector3(8,6.65,3.))


func _display() -> void:
	var heights := []
	for level in 3:
		var pixels := world.water_surface(level)
		heights.append(pixels)
		var img := Image.create_from_data(32,12,false,Image.FORMAT_RGBAF,pixels.to_byte_array())
		img.convert(Image.FORMAT_RGBAH)
		pools[level].update(img)
		materials[level].set_shader_parameter("seconds",tick/30.)
	fall.set_shader_parameter("seconds",tick/30.)
	var drops := world.parcels()
	var n := drops.size()/4
	if n>jets.instance_count:
		jets.instance_count = maxi(512,n*2)
	if splashes.instance_count<n:
		splashes.instance_count = maxi(512,n*2)
	var count := 0
	jets.visible_instance_count = n
	for i in n:
		var cell := drops[4*i+1]
		var age := drops[4*i+2]
		var top := _height(drops[4*i])-5.*pow(age/30.,2.)
		var bottom := _height(drops[4*i])-5.*pow((age+1)/30.,2.)
		var radius := clampf(.48*sqrt(drops[4*i+3]/22000.),.045,.50)
		var pos := Vector3((cell%32+.5)*STEP,(top+bottom)*.5,(cell/32+.5)*STEP)
		# A splash appears only where a packet reaches the receiving surface.
		var below := drops[4*i]+1
		var h: float = _height(below)+heights[below][4*cell]
		if top>=h and bottom<h+.015:
			for j in 9:
				if count>=splashes.instance_count:
					break
				var u := fposmod(tick*.076+j*.376+cell*.31,1.)
				var theta := cell*1.6+j*2.39
				var at := Vector3(pos.x,h,pos.z)+Vector3(cos(theta)*u,2.4*u*(1.-u),sin(theta)*u)*radius*1.9
				var size := .038+.075*(1.-u)
				splashes.set_instance_transform(count,Transform3D(Basis.from_scale(Vector3.ONE*size),at))
				count += 1
		jets.set_instance_transform(i,Transform3D(Basis.from_scale(Vector3(radius,top-bottom+.015,radius)),pos))
	splashes.visible_instance_count = count


func _hit(level: int, cell: Vector2i) -> bool:
	var count := world.strike(level,cell,Vector2i(3,2))
	if count>0:
		pick.swing = .26
		return _rebuild(level)
	return count==0


func _step() -> bool:
	state = world.advance(tick, updates.dense_steps)
	tick += 1
	return state.size()==12 and state[0]==tick


func _save(path: String) -> bool:
	var bytes := world.snapshot()
	var out := FileAccess.open(path+".tmp",FileAccess.WRITE)
	if not out or bytes.is_empty():
		return false
	out.store_buffer(bytes)
	out.flush()
	var ok := out.get_error()==OK
	out.close()
	return ok and DirAccess.rename_absolute(path+".tmp",path)==OK


func _load(path: String) -> bool:
	if not FileAccess.file_exists(path):
		return false
	var f := FileAccess.open(path,FileAccess.READ)
	if not f or f.get_length()>1100000:
		return false
	var restored := world.restore(f.get_buffer(f.get_length()))
	if restored<0:
		return false
	tick = restored
	return true


func _ready() -> void:
	if FileAccess.file_exists(SAVE) and not _load(SAVE):
		push_error("Underflow save is unreadable")
		get_tree().quit(1)
		return
	if not _setup():
		get_tree().quit(1)
		return
	manual = true
	player = CharacterBody3D.new()
	hud = Label.new()
	var hud_layer := CanvasLayer.new()
	add_child(hud_layer)
	hud.position = Vector2(18,16)
	hud.add_theme_color_override("font_outline_color",Color("0a1221"))
	hud.add_theme_constant_override("outline_size",6)
	hud_layer.add_child(hud)
	var shape := CollisionShape3D.new()
	var capsule := CapsuleShape3D.new()
	capsule.height = 1.8
	capsule.radius = .34
	shape.shape = capsule
	player.add_child(shape)
	player.collision_mask = 15
	add_child(player)
	player.position = Vector3(6,11.,1.3)


func _input(event: InputEvent) -> void:
	if not manual:
		return
	if event is InputEventKey and event.pressed and not event.echo:
		if event.physical_keycode in [KEY_1,KEY_2,KEY_3,KEY_TAB]:
			view = -1 if event.physical_keycode==KEY_TAB else event.physical_keycode-KEY_1
			if view<0:
				Input.mouse_mode = Input.MOUSE_MODE_VISIBLE
				pick.hide()
				_overview()
			else:
				Input.mouse_mode = Input.MOUSE_MODE_CAPTURED
				pick.show()
				player.position = Vector3(6,_height(view)+1.,1.35)
				player.rotation.y = PI
				player.velocity = Vector3.ZERO
				player.reset_physics_interpolation()
				camera.fov = 70.
		if event.physical_keycode==KEY_ESCAPE:
			_close()
		if event.physical_keycode==KEY_F5:
			_checkpoint()
	if event is InputEventMouseMotion and view>=0:
		player.rotation.y -= event.screen_relative.x*.003
		camera.rotation.x = clampf(camera.rotation.x-event.screen_relative.y*.003,-1.45,1.45)
	if event is InputEventMouseButton and event.pressed and event.button_index==MOUSE_BUTTON_LEFT:
		pending = get_viewport().get_visible_rect().size*.5 if view>=0 else event.position
	if event is InputEventScreenTouch and event.pressed:
		pending = event.position


func _checkpoint() -> void:
	if _save(SAVE):
		last_saved = tick
	else:
		push_error("Underflow save failed")


func _close() -> void:
	_checkpoint()
	get_tree().quit()


func _notification(what: int) -> void:
	if manual:
		if what in [NOTIFICATION_WM_CLOSE_REQUEST,NOTIFICATION_WM_GO_BACK_REQUEST]:
			_close()
		elif what==NOTIFICATION_APPLICATION_PAUSED:
			_checkpoint()


func _physics_process(dt: float) -> void:
	if not manual or failed:
		return
	if view>=0:
		var move := Vector3(float(Input.is_physical_key_pressed(KEY_D))-float(Input.is_physical_key_pressed(KEY_A)),
			0,float(Input.is_physical_key_pressed(KEY_S))-float(Input.is_physical_key_pressed(KEY_W)))
		player.velocity = player.basis*move.limit_length()*4.6+Vector3.UP*(player.velocity.y-18.*dt)
		player.move_and_slide()
		camera.position = player.position+Vector3.UP*.66
		camera.rotation.y = player.rotation.y
		pick.pose(dt)
	if pending.x>=0:
		var eye := camera.project_ray_origin(pending)
		var ray := camera.project_ray_normal(pending)
		var q := PhysicsRayQueryParameters3D.create(eye,eye+ray*(7. if view>=0 else 45.),6)
		var hit := get_world_3d().direct_space_state.intersect_ray(q)
		if hit and (hit.normal.y>0.5 or (view<0 and hit.normal.z>0.5)):
			var level := slabs.find(hit.collider)
			# The ray hits a deeper face after the first cut. Anchor the
			# brush to the original floor plane so a repeated tap stays put.
			var point: Vector3 = hit.position
			if ray.y<-.001 and eye.y>_height(level):
				point = eye+ray*((_height(level)-eye.y)/ray.y)
			var c := Vector2i(floori(point.x/STEP)-1,floori(point.z/STEP)-1)
			failed = not _hit(level,c.clamp(Vector2i(1,4),Vector2i(28,9)))
		pending = Vector2(-1,-1)
	timer += dt
	while timer>=1./30.:
		timer -= 1./30.
		if not _step():
			failed = true
			return
		_display()
		if tick-last_saved>=150:
			_checkpoint()
		hud.text = "UNDERFLOW    /    Click or tap twice to breach    1–3   Walk    Tab   Cutaway    F5   Save\nUpper   %.2f m³     Middle   %.2f m³     Lower   %.2f m³     Falling   %.2f m³"%[
			state[1]/1e6,state[2]/1e6,state[3]/1e6,(state[4]+state[5])/1e6]
