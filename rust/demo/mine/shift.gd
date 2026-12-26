extends Node3D
## A deterministic rail cutting. Dense terrain and Jolt shapes follow the
## viewer. The simulation owns the water, broken posts and two roof spans.
const Art = preload("res://tools/town_art.gd")
const Works = preload("res://mine/works.gd")
const Store = preload("res://mine/shift_store.gd")
const STEP := .4
const CUTS := [48,80]
const COLOR := VoxelBuffer.CHANNEL_COLOR
var mine := RivenMineStream.new()
var pages := {}
var roofs := {}
var mesher := VoxelMesherCubes.new()
var finish := ShaderMaterial.new()
var camera := Camera3D.new()
var flow := ShaderMaterial.new()
var water_map: ImageTexture
var resident := 0
var loaded := 0
var evicted := 0
var rebuilt := 0
var failed := false
var clock := 0
var report_flow := false
var last := PackedInt64Array()
var manual := false
var updates := preload("res://mine/update_policy.gd").new()
var prefetch_enabled := updates.prefetch
var early_activation := updates.warm_shapes
const SCENERY_LIMIT := 4
var scenery := {}
var reused := 0
var warmed := 0
var warm_us := 0
var attach_us := 0
var warm_world: World3D
var last_shapes := {}
var shape_hits := 0
var staged := {}
var last_z := -1
var direction := 0
var hits := 0
var rejected := 0
var prepared := 0
var staging_us := 0
var scenery_us := 0
var terrain_us := 0
var player: CharacterBody3D
const Pick = preload("res://mine/pick.gd")
var tool: Pick
var action := false
var status: Label
var delay := 0.
var saved := 0
var aim := Vector2.ZERO


func setup() -> void:
	var palette := VoxelColorPalette.new()
	var swatches := ["00000000","575365","50485c","66536b","796377","595769","756477","d08541","a05a2e"]
	for i in swatches.size():
		palette.set_color(i,Color(swatches[i]))
	mesher.set_palette(palette)
	mesher.set_color_mode(VoxelMesherCubes.COLOR_MESHER_PALETTE)
	finish.shader = preload("res://tools/journal_wall.gdshader")
	mesher.set_material_by_index(0,finish)
	var sky := WorldEnvironment.new()
	var env := Environment.new()
	env.background_mode = Environment.BG_COLOR
	env.background_color = Color("101321")
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.ambient_light_color = Color("a4c4fa")
	env.ambient_light_energy = .41
	env.tonemap_mode = Environment.TONE_MAPPER_FILMIC
	env.fog_enabled = true
	env.fog_mode = Environment.FOG_MODE_DEPTH
	env.fog_depth_begin = 9.
	env.fog_depth_end = 17.
	env.fog_light_color = Color("152036")
	env.fog_light_energy = .42
	sky.environment = env
	add_child(sky)
	var light := DirectionalLight3D.new()
	light.rotation_degrees = Vector3(-58.,-36.,0)
	light.light_color = Color("c6daff")
	light.light_energy = .94
	light.shadow_enabled = true
	light.directional_shadow_mode = DirectionalLight3D.SHADOW_ORTHOGONAL
	light.directional_shadow_max_distance = 18.
	add_child(light)
	add_child(camera)
	camera.fov = 52
	camera.current = true
	camera.near = .055
	camera.far = 20.
	water_map = ImageTexture.create_from_image(Image.create_empty(32,128,false,Image.FORMAT_RGBAH))
	flow.shader = preload("res://mine/drain.gdshader")
	flow.set_shader_parameter("levels",water_map)
	var sheet := PlaneMesh.new()
	sheet.size = Vector2(32.,128.)*STEP
	sheet.subdivide_width = 63
	sheet.subdivide_depth = 255
	sheet.material = flow
	var pool := MeshInstance3D.new()
	pool.mesh = sheet
	pool.position = Vector3(6.4,0,25.6)
	pool.extra_cull_margin = 4.
	pool.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(pool)


func _roof(host: Works, index: int) -> void:
	var roof := AnimatableBody3D.new()
	roof.sync_to_physics = false
	roof.collision_layer = 4
	roof.position = Vector3(3.2,3.2,CUTS[index]*STEP)
	host.add_child(roof)
	var collider := CollisionShape3D.new()
	var box := BoxShape3D.new()
	box.size = Vector3(4.,2.,1.6)
	collider.shape = box
	collider.position.y = 1.
	roof.add_child(collider)
	var art := Art.new()
	for z in [-.58,.58]:
		art.box(Vector3(0,.15,z),Vector3(4.12,.30,.32),Works.WOOD)
		for x in [-1.57,1.57]:
			art.box(Vector3(x,.15,z),Vector3(.22,.33,.36),Works.IRON)
	for i in 8:
		var x := -.5*3.5+i*.5
		art.box(Vector3(x,.34,0),Vector3(.481,.13,1.72),Works.END_GRAIN)
		for k in 2:
			var height := host.rng.randf_range(1.05,1.59)
			var p := Vector3(x,height*.5+.4,k*.77-.39)
			art.box(p,Vector3(.493,height,.755),Color("736173").lightened(host.rng.randf_range(-.13,.14)),
				Basis.from_euler(Vector3(.05,.08,host.rng.randf_range(-.075,.075))))
	host._batch(art,roof)
	host.set_meta("span",roof)


func _dress(id: int, parent: Node3D) -> void:
	var right := id%2==1
	var band := id/2
	if right and (band<2 or band>5):
		return
	var z := (band*16+8)*STEP
	var x := 9.6 if right else 3.2
	var host := Works.new()
	parent.add_child(host)
	host.add_child(host.pool)
	host.rng.seed = 3800+id
	host.paint.vertex_color_use_as_albedo = true
	host.paint.vertex_color_is_srgb = true
	host.gem.shader = preload("res://mine/geode.gdshader")
	host.flame.emission_enabled = true
	host.flame.emission = Color("ff9c31")
	host.flame.emission_energy_multiplier = 5.
	var a := Art.new()
	for dx in [-.61,.61]:
		a.box(Vector3(x+dx,.18,z),Vector3(.092,.12,6.4),Works.STEEL)
	for j in 8:
		a.box(Vector3(x,.067,z-2.8+j*.8),Vector3(1.92,.133,.25),Works.WOOD.lightened(.035*(j%3)))
	for at in [-1,1]:
		var edge: float = x+at*1.83
		a.box(Vector3(edge,1.97,z),Vector3(.20,3.94,.26),Works.WOOD)
		a.spar(Vector3(edge,2.77,z),Vector3(x+at*.93,3.86,z),.14,Works.END_GRAIN)
		for y in [.31,2.68,3.5]:
			a.box(Vector3(edge,y,z),Vector3(.235,.15,.29),Works.IRON)
	a.box(Vector3(x,3.99,z),Vector3(4.36,.3,.34),Works.WOOD)
	host._batch(a)
	host._lantern(host,Vector3(x+1.40,3.08,z+.13),5.6)
	var hue: Color = [Works.ICE,Works.VIOLET,Works.JADE][id%3]
	host._geode(Vector3(x-2.,1.25,z-1.6),1.38,hue,Vector3(.6,.9,.18).normalized())
	host._light(host,Vector3(x-1.35,1.9,z-1.43),hue,4.6,2.2)
	if id in [5,10,12]:
		host._cart(Transform3D(Basis.IDENTITY,Vector3(x,0,z+1.23)),true)
	for i in 2:
		if id==CUTS[i]/8:
			_roof(host,i)


func _rebuild(id: int) -> bool:
	var node: Node3D = pages[id]
	var body: StaticBody3D = node.get_child(0)
	var bytes := mine.page(id)
	if bytes.size()!=5832:
		return false
	var cells := VoxelBuffer.new()
	cells.create(18,18,18)
	if not cells.set_channel_from_byte_array(COLOR,bytes):
		return false
	# Check the halo before building a collider. An immediate reversal
	# can reuse the cooked shape without constructing a replacement.
	var pair: Dictionary
	if last_shapes.has(id) and last_shapes[id].bytes==bytes:
		pair = {"mesh":mesher.build_mesh(cells,[],{}), "shape":last_shapes[id].shape}
		shape_hits += 1
	else:
		pair = mesher.build_mesh_with_collision(cells)
	if not pair.get("mesh") or not pair.get("shape"):
		return false
	body.set_meta("cells",cells)
	body.get_child(0).mesh = pair.mesh
	body.get_child(1).shape = pair.shape
	rebuilt += 1
	return true


func _chunk(id: int) -> Node3D:
	var node := Node3D.new()
	var body := StaticBody3D.new()
	body.collision_layer = 2
	body.position = Vector3((id%2)*16,-1,(id/2)*16)*STEP
	node.add_child(body)
	var surface := MeshInstance3D.new()
	var shape := CollisionShape3D.new()
	surface.scale = Vector3.ONE*STEP
	shape.scale = surface.scale
	body.add_child(surface)
	body.add_child(shape)
	var start := Time.get_ticks_usec()
	if scenery.has(id):
		node.add_child(scenery[id])
		scenery.erase(id)
		reused += 1
	else:
		_dress(id,node)
	scenery_us += Time.get_ticks_usec()-start
	return node


func _retire(id: int, node: Node3D) -> void:
	# A fixed gallery seed determines the rails, static carts and lamps.
	# Discard terrain and any moving span even on an immediate reversal.
	if early_activation and node.get_child_count()>1:
		var host := node.get_child(1)
		if not host.has_meta("span"):
			node.remove_child(host)
			if scenery.size()>=SCENERY_LIMIT:
				var oldest: int = scenery.keys()[0]
				scenery[oldest].free()
				scenery.erase(oldest)
			scenery[id] = host
	node.free()


func _exit_tree() -> void:
	for cache in [staged,scenery]:
		for node in cache.values():
			node.free()
		cache.clear()
	warm_world = null
	last_shapes.clear()


func _warm(body: StaticBody3D) -> void:
	var start := Time.get_ticks_usec()
	if not warm_world:
		warm_world = World3D.new()
	# Trigger the first Jolt shape build outside the player's physics space.
	PhysicsServer3D.body_set_space(body.get_rid(),warm_world.space)
	PhysicsServer3D.body_set_space(body.get_rid(),RID())
	body.set_meta("warmed",true)
	warmed += 1
	warm_us += Time.get_ticks_usec()-start


func _ahead(z: int) -> void:
	if last_z>=0 and z!=last_z:
		direction = signi(z-last_z)
	last_z = z
	var band := z/16+2*direction
	var target := 2*band if direction!=0 and band>=0 and band<8 else -2
	for id in staged.keys():
		if id!=target and id!=target+1:
			_retire(id,staged[id])
			staged.erase(id)
	# Install at most one detached page per step. Only the Rust worker
	# touches its snapshot. The scene and its resources stay on this thread.
	var start := Time.get_ticks_usec()
	var result := mine.poll_page()
	terrain_us += Time.get_ticks_usec()-start
	if not result.is_empty() and result.id in [target,target+1]:
		var node := _chunk(result.id)
		var body := node.get_child(0)
		body.set_meta("cells",result.cells)
		body.get_child(0).mesh = result.mesh
		body.get_child(0).material_override = finish
		body.get_child(1).shape = result.shape
		node.set_meta("ticket",result.ticket)
		staged[result.id] = node
		prepared += 1
	elif early_activation:
		# Use a different step for cooking and for building decorations.
		for node in staged.values():
			var body: StaticBody3D = node.get_child(0)
			if not body.has_meta("warmed"):
				_warm(body)
				break
	if target>=0:
		for id in [target,target+1]:
			if not staged.has(id):
				mine.prefetch(id,mesher)
				break


func _activate(node: Node3D) -> void:
	add_child(node)


func _sync(z: int, full: bool) -> bool:
	z = clampi(z,0,127)
	var mask := mine.focus(z,full)
	if mask.size()!=3:
		return false
	resident = mask[2]
	var outgoing := {}
	for id in 16:
		if mask[0]&(1<<id):
			for i in 2:
				if id==CUTS[i]/8:
					roofs.erase(i)
			if early_activation and outgoing.size()<2:
				var body: StaticBody3D = pages[id].get_child(0)
				outgoing[id] = {"shape":body.get_child(1).shape,
					"bytes":body.get_meta("cells").get_channel_as_byte_array(COLOR)}
			_retire(id,pages[id])
			pages.erase(id)
			evicted += 1
		if mask[1]&(1<<id):
			var node: Node3D = staged.get(id)
			if node:
				staged.erase(id)
				if mine.claim_page(id,node.get_meta("ticket")):
					hits += 1
					rebuilt += 1
				else:
					rejected += 1
					node.free()
					node = null
			if not node:
				node = _chunk(id)
			pages[id] = node
			var attach := Time.get_ticks_usec()
			_activate(node)
			attach_us += Time.get_ticks_usec()-attach
			for i in 2:
				if id==CUTS[i]/8:
					roofs[i] = node.get_child(1).get_meta("span")
			loaded += 1
	var start := Time.get_ticks_usec()
	if not _publish():
		return false
	terrain_us += Time.get_ticks_usec()-start
	if mask[0] or mask[1]:
		last_shapes = outgoing
	if prefetch_enabled and not full:
		start = Time.get_ticks_usec()
		_ahead(z)
		staging_us += Time.get_ticks_usec()-start
	return true


func _publish() -> bool:
	var mask := mine.dirty_pages()
	for id in 16:
		if mask&(1<<id) and not _rebuild(id):
			return false
	return mine.dirty_pages()==0


func _display() -> void:
	for i in roofs:
		roofs[i].position.y = last[3+2*i]*.001
	var pixels := mine.water_surface()
	var image := Image.create_from_data(32,128,false,Image.FORMAT_RGBAF,pixels.to_byte_array())
	image.convert(Image.FORMAT_RGBAH)
	water_map.update(image)
	flow.set_shader_parameter("seconds",clock/30.)


func _step() -> bool:
	last = mine.advance(clock) if report_flow else mine.advance_play(clock)
	clock += 1
	return last.size()==(14 if report_flow else 6) and last[0]==clock


var waiting := 0.
var drag_id := -1
var drag_start := Vector2.ZERO
var touch_move := Vector2.ZERO
var next_slot := 0
var last_save_attempt := 0
var save_failed := false


func _ready() -> void:
	setup()
	var restored := Store.recover(Store.PLAY,mine)
	clock = maxi(0,restored.x)
	next_slot = 1 if restored.y==0 else 0
	saved = clock
	last_save_attempt = clock
	if not _sync(27,false):
		get_tree().quit(1)
		return
	player = CharacterBody3D.new()
	tool = Pick.new()
	var capsule := CapsuleShape3D.new()
	capsule.height = 1.8
	capsule.radius = .34
	var shape := CollisionShape3D.new()
	shape.shape = capsule
	player.add_child(shape)
	player.collision_mask = 7
	player.position = Vector3(3.2,1.02,10.8)
	add_child(player)
	camera.reparent(player,false)
	camera.position = Vector3.UP*.66
	camera.fov = 70
	camera.add_child(tool)
	tool.equip(pages[2].get_child(1))
	var lamp := SpotLight3D.new()
	lamp.light_color = Color("ffe6bf")
	lamp.spot_range = 14.
	lamp.light_energy = 4.1
	lamp.shadow_enabled = true
	camera.add_child(lamp)
	var hud := CanvasLayer.new()
	add_child(hud)
	status = Label.new()
	status.position = Vector2(22,18)
	status.add_theme_color_override("font_outline_color",Color("101523"))
	status.add_theme_constant_override("outline_size",6)
	hud.add_child(status)
	var dot := Label.new()
	dot.text = "+"
	dot.set_anchors_preset(Control.PRESET_CENTER)
	dot.position = get_viewport().get_visible_rect().size*.5-Vector2(5,12)
	hud.add_child(dot)
	Input.mouse_mode = Input.MOUSE_MODE_CAPTURED
	get_tree().quit_on_go_back = false
	manual = true


func _save() -> bool:
	last_save_attempt = clock
	save_failed = Store.save(Store.PLAY,next_slot,mine)<=0
	if save_failed:
		push_error("Mine checkpoint failed")
		return false
	next_slot = 1-next_slot
	saved = clock
	return true


func _notification(what: int) -> void:
	if not manual:
		return
	if what == NOTIFICATION_WM_CLOSE_REQUEST or what == NOTIFICATION_WM_GO_BACK_REQUEST:
		if _save():
			get_tree().quit()
	elif what == NOTIFICATION_APPLICATION_PAUSED:
		_save()


func _input(event: InputEvent) -> void:
	if not manual:
		return
	if event is InputEventKey and event.pressed and not event.echo:
		if event.physical_keycode==KEY_ESCAPE:
			if _save():
				get_tree().quit()
		elif event.physical_keycode==KEY_E:
			action = true
		elif event.physical_keycode==KEY_F5:
			_save()
	if event is InputEventMouseButton and event.pressed and event.button_index==MOUSE_BUTTON_LEFT:
		action = true
	if event is InputEventMouseMotion and event.device!=InputEvent.DEVICE_ID_EMULATION:
		aim += event.screen_relative
	if event is InputEventScreenTouch:
		var uv: Vector2 = event.position/get_viewport().get_visible_rect().size
		if event.pressed and uv.x<.5:
			drag_id = event.index
			drag_start = event.position
		elif event.pressed and uv.y>.68:
			action = true
		elif not event.pressed and event.index==drag_id:
			drag_id = -1
			touch_move = Vector2.ZERO
	if event is InputEventScreenDrag:
		if event.index==drag_id:
			touch_move = ((event.position-drag_start)/90.).limit_length()
		else:
			aim += event.screen_relative


func _strike() -> void:
	var eye := camera.global_position
	var ray := PhysicsRayQueryParameters3D.create(eye,eye-camera.global_basis.z*6.,2)
	var hit := get_world_3d().direct_space_state.intersect_ray(ray)
	tool.swing = .26
	if hit.is_empty():
		return
	var p := Vector3i(((Vector3(hit.position)-Vector3(hit.normal)*.025)/STEP).floor())+Vector3i.UP
	var low := (p-Vector3i(1,2,1)).max(Vector3i(0,1,0))
	var high := (p+Vector3i(2,3,2)).min(Vector3i(32,16,128))
	# Clear the sill on a low strike so the capsule can walk through.
	if p.y<=4:
		low.y = 1
		high.y = maxi(6,high.y)
	if mine.dig(low,high)>0:
		failed = not _publish()


func _physics_process(dt: float) -> void:
	if not manual or failed:
		return
	player.rotation.y -= aim.x*.003
	camera.rotation.x = clampf(camera.rotation.x-aim.y*.003,-1.45,1.45)
	aim = Vector2.ZERO
	var input := Vector2(float(Input.is_physical_key_pressed(KEY_D))-float(Input.is_physical_key_pressed(KEY_A)),
		float(Input.is_physical_key_pressed(KEY_S))-float(Input.is_physical_key_pressed(KEY_W)))
	var v := player.basis*Vector3(input.x+touch_move.x,0,input.y+touch_move.y).limit_length()*4.6
	player.velocity = Vector3(v.x,player.velocity.y-18.*dt,v.z)
	player.move_and_slide()
	player.position.z = clampf(player.position.z,.45,50.75)
	if not _sync(floori(player.position.z/STEP),false):
		failed = true
		return
	tool.pose(dt)
	delay -= dt
	waiting += dt
	while waiting>=1./30.:
		waiting -= 1./30.
		if action and delay<=0.:
			action = false
			delay = .27
			_strike()
		if not _step():
			failed = true
			return
		_display()
		if clock-last_save_attempt>=150:
			_save()
	var controls := "WASD   Move    Click   Mine    F5   Save" if not OS.has_feature("android") else "Left drag   Move    Right drag   Look    Lower right   Mine"
	var checkpoint := "Save failed at %d" % last_save_attempt if save_failed else "Save %d" % saved
	status.text = "DEEP SHIFT   /   %d chunks    %d cells removed    %s\n%s"%[pages.size(),last[1] if last.size()>1 else 0,checkpoint,controls]
