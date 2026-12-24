extends Node3D
## A separate expedition uses a fresh save and the existing Shattered Coast world.
const World = preload("res://world.tscn")
const Layout = preload("res://mine/layout.gd")
const Works = preload("res://mine/works.gd")
const Quality = preload("res://quality.gd")
const Drain = preload("res://mine/drain.gd")
var drain := Drain.new()
const Stope = preload("res://mine/stope.gd")
const Pick = preload("res://mine/pick.gd")
var stope := Stope.new()
var pick := Pick.new()
var readout: Label
var aim_mark: Label
var strike_requested := false
const START := Vector3(-31.5,7.63,-50.5)
const TITLES := ["North Keep","The old portal","Lantern hall","Switch No. 4","Haulage drift",
	"Amethyst vault","The ore seam","High gallery","Flooded hoist","The underground lake"]
const SHOT_TIME := 3.5
var layout := Layout.new()
var works := Works.new()
var world
var player
var camera: Camera3D
var sun: DirectionalLight3D
var lamp := SpotLight3D.new()
var active := false
var inside := false
var light_on := true
var elapsed := 0.
var touring := false
var touch_move := -1
var touch_origin := Vector2.ZERO
var touch_direction := Vector2.ZERO
var hint: Label
var report := {}


func _ready() -> void:
	_begin.call_deferred()


func _begin() -> void:
	if not await _setup():
		if not world.exiting:
			get_tree().quit(1)
		return
	var layer := CanvasLayer.new()
	add_child(layer)
	hint = Label.new()
	layer.add_child(hint)
	hint.position = Vector2(26,20)
	hint.add_theme_font_size_override("font_size",24)
	hint.add_theme_color_override("font_outline_color",Color("101523"))
	hint.add_theme_constant_override("outline_size",7)
	if OS.has_feature("android"):
		hint.text = "Left drag   Walk     /     Right drag   Look     /     Top   Ore  /  Lake  /  Falls  /  Tour     /     Lower right   Strike"
	else:
		hint.text = "WASD   Walk     /     Click   Strike     /     M   Ore     /     F   Lake     /     G   Falls     /     L   Lamp     /     T   Tour     /     R   Return     /     H   Hide"
	_mining_ui(layer)
	active = true
	_home()
	if "--flood" in OS.get_cmdline_user_args():
		_to_drain()
	elif "--ore" in OS.get_cmdline_user_args():
		_to_stope()
	Input.mouse_mode = Input.MOUSE_MODE_CAPTURED


func _setup() -> bool:
	world = World.instantiate()
	world.set_meta("test_controls",true)
	var mobile := OS.has_feature("android")
	var profile := Quality.castle_profile(Quality.from_arguments(OS.get_cmdline_user_args()),mobile,
		OS.get_model_name() if mobile else "",RenderingServer.get_video_adapter_name())
	world.args = PackedStringArray(["--profile="+profile])
	if not world.field.set_passages(layout.cuts):
		push_error("Excavation rejected")
		return false
	add_child(world)
	world.demo_mode = "capture"
	player = world.explorer
	camera = player.camera
	camera.fov = 68.
	camera.near = .055
	player.place(Vector3(-74.,9.,-65.),Layout.FORK)
	world.terrain.set_lod_distance(64)
	world.viewer.view_distance = 152
	world.audio.set_muted(true)
	var until := Time.get_ticks_msec()+120000
	while (not world.playing or world.fortress.is_busy()) and Time.get_ticks_msec()<until:
		await get_tree().process_frame
		if world.exiting:
			return false
	if not world.playing or world.fortress.is_busy():
		push_error("Mine terrain timeout")
		return false
	world.hud.hud_hidden = true
	world.hud.visible = false
	world.set_process(false)
	world.set_physics_process(false)
	# Keep the stream centred on both decks. Walking the tour must not chase
	# an unfinished collider as it turns a corner on the low profile.
	world.viewer.position = Vector3(-74.,9.,-65.)
	world.atmosphere.lamp.visible = false
	for node in world.atmosphere.get_children():
		if node is DirectionalLight3D:
			sun = node
		elif node is OmniLight3D:
			node.visible = false
	add_child(works)
	works.build(layout)
	stope.position = Layout.STOPE
	stope.rotation.y = PI*.5
	add_child(stope)
	stope.build(works)
	drain.position = Layout.DRAIN
	drain.rotation.y = PI
	add_child(drain)
	if "--braced" in OS.get_cmdline_user_args():
		drain.rack.mode = "braced"
	if "--grid-water" in OS.get_cmdline_user_args():
		drain.hybrid.enabled = false
	if "--fixed-water" in OS.get_cmdline_user_args():
		drain.hybrid.adaptive = false
	if "--adaptive-grid" in OS.get_cmdline_user_args():
		drain.adaptive_grid = true
	if "--three-falls" in OS.get_cmdline_user_args():
		drain.hybrid.triple = true
	if "--full-upload" in OS.get_cmdline_user_args():
		drain.hybrid.upload.full = true
	drain.build(works)
	camera.add_child(pick)
	pick.equip(works)
	pick.visible = false
	camera.add_child(lamp)
	lamp.position = Vector3(.16,-.08,-.08)
	lamp.light_color = Color("ffe6bf")
	lamp.spot_range = 16.
	lamp.spot_angle = 35.
	lamp.spot_angle_attenuation = 1.25
	lamp.spot_attenuation = 1.16
	lamp.light_energy = 5.2
	lamp.shadow_enabled = true
	lamp.shadow_bias = .035
	lamp.shadow_normal_bias = .8
	var env: Environment = world.atmosphere.environment
	env.glow_enabled = profile=="high"
	env.glow_intensity = .85
	env.glow_bloom = .07
	env.glow_hdr_threshold = 1.
	# Draw the underground shadow and particle variants while streaming settles.
	var warmup := _prime_stope()
	var primed_frames := 0
	var quiet := 0
	var built := -1
	while quiet<20 and Time.get_ticks_msec()<until:
		await RenderingServer.frame_post_draw
		if world.exiting:
			return false
		# The bridge sees the lamp, supports and overhead shadows from further away.
		# Prepare their shader variants behind the same cover, without extra frames.
		if warmup and primed_frames<14:
			primed_frames += 1
			if primed_frames in [5,9,13]:
				var eye := Vector3(-.65,1.7,7.2-(primed_frames-5)*.35)
				player.place(stope.to_global(eye),stope.to_global(Vector3(0,2.5,0)))
				_lighting(0.,true)
		var state: Dictionary = world.terrain.get_statistics()
		quiet = quiet+1 if built==state.meshes_built and state.render_uploads==0 else 0
		built = state.meshes_built
	if warmup:
		# A new jet shader can otherwise stall the first through-cut on Android.
		drain.prime()
		for place in [Vector3(0,1.7,4.2),Vector3(.4,2.8,9.),Vector3(0,1.9,17.)]:
			player.place(drain.to_global(place),drain.to_global(Vector3(0,1.5,place.z-5.)))
			_lighting(0.,true)
			for i in 3:
				await RenderingServer.frame_post_draw
				if world.exiting:
					return false
		drain.hybrid.prime(true)
		player.place(drain.to_global(Vector3(7,1.73,9.44)),drain.to_global(Vector3(7,1.48,6.)))
		_lighting(0.,true)
		for i in 3:
			await RenderingServer.frame_post_draw
			if world.exiting:
				return false
		drain.hybrid.prime(false)
		drain.finish_prime()
		pick.visible = false
		_shot(9,.5)
		for i in 3:
			await RenderingServer.frame_post_draw
			if world.exiting:
				return false
		warmup.free()
		_home()
	report = {"trial":"mine","platform":OS.get_name(),"profile":profile,
		"scale":get_viewport().scaling_3d_scale,"segments":layout.cuts.size()/3,
		"paths":layout.paths.size(),"metres":works.rail_length,"carts":works.carts,
		"crystals":works.crystals,"supports":works.supports,"lights":works.lamps.size(),
		"shadow":lamp.shadow_enabled,"meshes":built,"errors":[],"runs":[]}
	print("MINE READY ",JSON.stringify(report))
	return quiet>=20


func _prime_stope() -> Node3D:
	var holder := Node3D.new()
	add_child(holder)
	var layer := CanvasLayer.new()
	holder.add_child(layer)
	var cover := ColorRect.new()
	cover.color = Color("0a1922")
	layer.add_child(cover)
	cover.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	var title := Label.new()
	title.text = "Entering the mine…"
	title.add_theme_font_size_override("font_size",28)
	layer.add_child(title)
	title.set_anchors_and_offsets_preset(Control.PRESET_CENTER)
	_to_stope()
	pick.visible = true
	var point := stope.to_global(Vector3(0,1.6,-1.45))
	for material in [1,2]:
		Stope.Effects.burst(holder,point,material,.49,18,false,stope.global_basis.z,.35)
		Stope.Effects.burst(holder,point,material,.44,9,true,stope.global_basis.z,.16)
	return holder


func _mining_ui(layer: CanvasLayer) -> void:
	readout = Label.new()
	aim_mark = Label.new()
	for label in [readout,aim_mark]:
		layer.add_child(label)
		label.add_theme_font_size_override("font_size",26)
		label.add_theme_color_override("font_outline_color",Color("101523"))
		label.add_theme_constant_override("outline_size",7)
		label.visible = false
	readout.position = Vector2(26,65)
	aim_mark.text = "+"
	aim_mark.set_anchors_and_offsets_preset(Control.PRESET_CENTER)


func _to_stope() -> void:
	touring = false
	player.place(stope.to_global(Stope.ENTRY),stope.to_global(Vector3(0,1.52,-2)))
	player.flying = false
	_lighting(elapsed,true)


func _to_drain() -> void:
	touring = false
	player.place(drain.to_global(Drain.SPAWN),drain.to_global(Vector3(0,1.3,0)))
	player.flying = false
	_lighting(elapsed,true)


func _sluice() -> void:
	touring = false
	drain.hybrid.sluice = not drain.hybrid.sluice
	if drain.hybrid.sluice:
		player.place(drain.to_global(Vector3(7,1.73,9.44)),drain.to_global(Vector3(7,1.48,6.)))
		player.flying = false
		_lighting(elapsed,true)


func _mine_input(delta: float) -> void:
	var local := drain.to_local(camera.global_position)
	var lower := local.y<5.7 and local.z>0 and local.z<25 and absf(local.x)<14
	var nearby := not touring and (lower or camera.global_position.distance_to(Layout.STOPE)<11.)
	pick.visible = nearby
	readout.visible = nearby
	aim_mark.visible = nearby
	if nearby:
		if strike_requested or Input.is_physical_key_pressed(KEY_E):
			_strike()
		pick.pose(delta)
		var status: String = ["Braced","One prop left","Cave-in"][stope.broken.size()]
		readout.text = "Gold  %d    /    %s    /    Left %d    Right %d" % [
			stope.vein.collected,status,stope.health[0],stope.health[1]]
		readout.modulate = Color("ffc479") if stope.broken.is_empty() else Color("ff8869")
		if lower:
			var state := "Sealed" if drain.seal.rows.is_empty() else "Open"
			var depth := drain.depth_at(local)
			readout.text = "Lake  %s    /    %.2f m³/s    /    Depth %.2f m    /    Props %d" % [
				state,drain.discharge,depth,2-drain.roof.broken.size()]
			var rack := drain.rack
			if rack.caught or rack.released:
				var condition := "Released" if rack.released else "Rack  %.1f / %.1f kN" % [
					rack.filtered/1000.,rack.limit/1000.]
				readout.text += "\n"+condition+"    /    Timbers at rack  %d" % rack.caught
			if local.x>3.:
				readout.text = "Spillway  %s    /    Depth %.2f m" % ["Open" if drain.hybrid.sluice else "Closed",depth]
			if drain.hybrid.enabled:
				readout.text += "    /    %d drops" % (drain.hybrid.particles.size()/8)
			if drain.adaptive_grid:
				readout.text += "\nAdaptive grid    /    %d one-metre cells" % (drain.detail.count(2)/4)
			readout.modulate = Color("7de4ee")
	strike_requested = false


func _strike() -> String:
	var eye := camera.global_position
	var action := drain.strike(eye,-camera.global_basis.z) if drain.to_local(eye).y<5.7 else stope.strike(eye,-camera.global_basis.z)
	if not action.is_empty():
		pick.swing = .26
	return action


func _home() -> void:
	touring = false
	player.place(START,Vector3(-45.,7.65,-50.5))
	player.flying = false
	_lighting(0.,false)


func _lighting(time: float, underground: bool) -> void:
	var eye := camera.global_position
	if underground!=inside:
		inside = underground
		var env: Environment = world.atmosphere.environment
		sun.visible = not inside
		world.atmosphere.water.visible = not inside
		world.atmosphere.terrain_material.set_shader_parameter("underground",inside)
		env.background_mode = Environment.BG_COLOR if inside else Environment.BG_SKY
		env.background_color = Color("071522")
		env.ambient_light_color = Color("91abd4" if inside else "b7d9ff")
		env.ambient_light_energy = .26 if inside else .60
		env.tonemap_exposure = 1.03 if inside else .81
		env.fog_light_color = Color("284966" if inside else "92bbcf")
		env.fog_light_energy = .64 if inside else 1.
		env.fog_depth_begin = 3. if inside else 48.
		env.fog_depth_end = 42. if inside else 342.
		env.fog_depth_curve = 1.43 if inside else 1.25
		camera.far = 64. if inside else 600.
	if not inside:
		world.atmosphere.follow(eye)
	lamp.visible = inside and light_on
	works.update(time,eye)


func _shot(index: int, f: float) -> void:
	var eye := Vector3.ZERO
	var aim := Vector3.ZERO
	var u := smoothstep(0.,1.,f)
	match index:
		0:
			eye = Vector3(7,51,-13).lerp(Vector3(-15,33,-29),f)
			aim = Vector3(-56,29,-54).lerp(Vector3(-49,26,-56),u)
		1:
			eye = Vector3(-23.,10.4,-53.4).lerp(Vector3(-33.1,7.7,-50.5),f)
			aim = Vector3(-34,9.3,-50.5).lerp(Vector3(-45,7.58,-50.5),u)
		2:
			eye = Vector3(-34.4,7.82,-50.5).lerp(Vector3(-43.8,8.18,-49.12),f)
			aim = Vector3(-45,7.26,-50.5).lerp(Vector3(-46,7.31,-50.85),u)
		3:
			eye = Vector3(-54.,7.77,-56.2).lerp(Vector3(-62.4,8.98,-56.),f)
			aim = Vector3(-66,9.3,-56.).lerp(Vector3(-69,8.15,-59.),u)
		4:
			var pose := Layout.frame(layout.paths.deep,1.+f*12.)
			eye = pose.origin+Vector3.UP*1.76+pose.basis.x*1.38
			aim = Layout.frame(layout.paths.deep,7.+f*12.).origin+Vector3.UP*1.52
		5:
			eye = Vector3(-76.,8.,-50.).lerp(Vector3(-85.,7.75,-48.3),f)
			aim = Vector3(-84.,8.,-49.).lerp(Vector3(-88.,9.,-45.5),u)
		6:
			eye = Vector3(-96.,9.93,-50.2).lerp(Vector3(-103.3,10.23,-48.63),f)
			aim = Vector3(-103.,9.24,-47.).lerp(Vector3(-110.,10.4,-45.),u)
		7:
			eye = Vector3(-100.,13.76,-72.).lerp(Vector3(-100.,13.72,-81.4),f)
			aim = Vector3(-100.,13.4,-78.).lerp(Vector3(-97.,7.,-89.),u)
		8:
			eye = Vector3(-89.,3.84,-72.6).lerp(Vector3(-94.4,3.8,-76.9),f)
			aim = Vector3(-98.,3.7,-73.).lerp(Vector3(-94.,4.,-82.),u)
		9:
			eye = Vector3(-95.9,3.8,-82.).lerp(Vector3(-103.,4.7,-83.),f)
			aim = Vector3(-103.,4.1,-85.).lerp(Vector3(-110.,4.,-88.),u)
	player.place(eye,aim)
	_lighting((index+f)*SHOT_TIME,index>=2)


func _toggle() -> void:
	if touring:
		_home()
	else:
		touring = true
		elapsed = 0.


func _notification(what: int) -> void:
	# The expedition has no save loop. Close it like Escape even when the
	# operating system closes the window during loading.
	if what==NOTIFICATION_WM_CLOSE_REQUEST and is_instance_valid(world) and world.is_node_ready():
		active = false
		world.stop(0)


func _input(event: InputEvent) -> void:
	if not active:
		return
	if event is InputEventKey and event.pressed and not event.echo:
		match event.physical_keycode:
			KEY_T: _toggle()
			KEY_M: _to_stope()
			KEY_F: _to_drain()
			KEY_G: _sluice()
			KEY_R: _home()
			KEY_L: light_on = not light_on
			KEY_H: hint.visible = not hint.visible
			KEY_ESCAPE:
				active = false
				world.stop(0)
	if not touring and event is InputEventMouseButton and event.pressed \
			and event.button_index==MOUSE_BUTTON_LEFT and event.device!=InputEvent.DEVICE_ID_EMULATION:
		strike_requested = true
	if not touring and event is InputEventMouseMotion and event.device!=InputEvent.DEVICE_ID_EMULATION:
		player.look(event.screen_relative)
	if event is InputEventScreenTouch:
		var uv: Vector2 = event.position/get_viewport().get_visible_rect().size
		if event.pressed and uv.y<.15:
			if uv.x<.25:
				_to_stope()
			elif uv.x<.5:
				_to_drain()
			elif uv.x<.75:
				_sluice()
			else:
				_toggle()
		elif event.pressed and pick.visible and uv.x>.75 and uv.y>.75:
			strike_requested = true
		elif event.pressed and event.position.x<get_viewport().get_visible_rect().size.x*.5:
			touch_move = event.index
			touch_origin = event.position
		elif not event.pressed and event.index==touch_move:
			touch_direction = Vector2.ZERO
			touch_move = -1
	if not touring and event is InputEventScreenDrag:
		if event.index==touch_move:
			touch_direction = ((event.position-touch_origin)/95.).limit_length()
		else:
			player.look(event.screen_relative)


func _physics_process(delta: float) -> void:
	if not active:
		return
	elapsed += delta
	_mine_input(delta)
	drain.advance(delta)
	if touring:
		var s := elapsed/SHOT_TIME
		if s>=TITLES.size():
			_home()
		else:
			_shot(floori(s),fmod(s,1.))
		return
	var move := Input.get_vector("ui_left","ui_right","ui_up","ui_down")+touch_direction
	move += Vector2(player.axis(KEY_D,KEY_A),player.axis(KEY_S,KEY_W))
	_walk(move,delta)


func _walk(move: Vector2, delta: float) -> void:
	var dir: Vector3 = player.basis*Vector3(move.limit_length().x,0,move.limit_length().y)
	var speed := 6. if Input.is_physical_key_pressed(KEY_SHIFT) else 3.9
	player.velocity.x = dir.x*speed
	player.velocity.z = dir.z*speed
	player.velocity.y = maxf(-30.,player.velocity.y-21.*delta)
	if player.is_on_floor() and Input.is_physical_key_pressed(KEY_SPACE):
		player.velocity.y = 6.
	var depth := drain.depth_at(drain.to_local(player.position))
	if depth>.3 and player.position.y<Layout.DRAIN.y+depth+1.:
		var factor := clampf(1.-.44*depth,.38,1.)
		player.velocity.x *= factor
		player.velocity.z *= factor
		if depth>1.12:
			player.velocity.y = clampf((Layout.DRAIN.y+depth-.2-player.position.y)*5.,-3.,3.)
	player.move_and_slide()
	if player.position.y< -6.:
		_home()
	_lighting(elapsed,player.position.x< -34. and player.position.y<21.)
