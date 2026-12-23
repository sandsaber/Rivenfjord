extends Node
## Opt-in two-player castle fixture. The app supplies art and input only.
const Town = preload("res://tools/harbour_town.gd")
var town: Town
var town_mode := ""
var city_mode := ""
var pane: Node3D
var debris_view
var support_trial := false
var repeat_cuts := false
var rooms := false
var tour_position := -1.
const Quality = preload("res://quality.gd")
var cutaway: Node3D
var room_only := false
var exterior_far := 0.
var optimized_room := false
const Frames = preload("res://tools/castle_frames.gd")
var probe: Frames
const Models = preload("res://tools/castle_models.gd")
const World = preload("res://world.tscn")
const Replica = preload("res://tools/castle_replica.gd")
const MAX_MESSAGE := 131072
const ROUND_TICKS := 780
var end_tick := ROUND_TICKS
var world
var nodes := {}
var sources := {}
var visual_crc := 0
var replica := Replica.new()
var link := StreamPeerTCP.new()
var capture := StreamPeerTCP.new()
var pending := PackedByteArray()
var joined := false
var sequence := 0
var client_name := "Mac"
var auto_cut := false
var editing := false
const Cellar = preload("res://tools/cellar_view.gd")
var cellar: Cellar
var drift := false
var trio := false
var multi := false
var flood_mode := false
var inside := false
var last_water := -1
var scheduled := []
var reconnect_at := 0
var retry_until := 0
var last_snapshot := 0
var waiting_keyframe := false
var test_link := ""
var rejoined := false
var resume_epoch := -1
var world_id := 0
var server_pid := 0
var restored_at := 0
var last_split := -100
var port := 42821
var countdown := 0
var clock := 0.
var previous := 0
var finished := 0
var last_capture := 0
var overlay := Control.new()
var stopping := false
var snapshot_bytes := 0
var window_bytes := 0
var traffic := []
var rejected := 0


func _option(key: String, fallback: String) -> String:
	for arg in OS.get_cmdline_user_args():
		if arg.begins_with(key + "="):
			return arg.trim_prefix(key + "=")
	return fallback


func _ready() -> void:
	set_process(false)
	_start.call_deferred()


func _start() -> void:
	client_name = _option("--peer", "A16" if OS.has_feature("android") else "Mac")
	auto_cut = OS.get_cmdline_user_args().has("--auto-cut")
	town_mode = _option("--town","")
	rooms = town_mode == "rooms"
	city_mode = _option("--city-mode","")
	if city_mode and (not rooms or not auto_cut):
		push_error("city study requires automatic room cuts")
		get_tree().quit(2)
		return
	repeat_cuts = town_mode == "repeat"
	support_trial = repeat_cuts or town_mode == "wake"
	if rooms or support_trial:
		town_mode = "district"
	if not town_mode in ["","bare","full","auto","impact","chain","district"]:
		push_error("invalid town mode")
		get_tree().quit(2)
		return
	drift = not town_mode.is_empty() or OS.get_cmdline_user_args().has("--drift")
	trio = drift and OS.get_cmdline_user_args().has("--trio")
	multi = drift or OS.get_cmdline_user_args().has("--breaches")
	flood_mode = multi or OS.get_cmdline_user_args().has("--flood")
	editing = flood_mode or OS.get_cmdline_user_args().has("--edit")
	var variant := _option("--frame-probe", "")
	if variant:
		probe = Frames.new()
		probe.variant = variant
		probe.city = not town_mode.is_empty()
		RenderingServer.frame_post_draw.connect(_measure)
	if editing and auto_cut:
		scheduled = [[216, "SaltGallery"]] if client_name == "A16" else [[60, "EastWall0"], [330, "SaltSpire"]]
		if probe:
			scheduled = [] if client_name == "A16" else [[60, "EastWall0"], [216, "SaltGallery"], [330, "SaltSpire"]]
		if drift:
			match client_name:
				"A16": scheduled = [[84,"SaltGallery"],[319,"Middle"]]
				"S26": scheduled = [[438,"EastWall0"]]
				_: scheduled = [[255,"Upper"]] if trio else [[255,"Upper"],[438,"EastWall0"]]
			if town_mode in ["chain","district"]:
				scheduled = scheduled.filter(func(e): return e[1] in ["Upper","Middle"])
			if rooms:
				if client_name == "A16":
					scheduled.append([357,"Wall",117,2,450])
				if client_name == "S26" or (not trio and client_name == "Mac"):
					scheduled.append([366,"Wall",117,1,504])
				if client_name == "Mac":
					scheduled.append([375,"Wall",117,0,564])
					scheduled.append([390,"Wall",117,3,582 if city_mode else 630])
			if repeat_cuts:
				if client_name == "A16":
					scheduled.append([465,"Deck",110,0,624])
				if client_name == "S26" or (not trio and client_name == "Mac"):
					scheduled.append([480,"Deck",113,1,681])
				if client_name == "Mac":
					scheduled.append([495,"Deck",113,0,720])
		elif multi:
			scheduled = [[84,"SaltGallery"],[366,"Middle"]] if client_name == "A16" else [[264,"Upper"],[474,"EastWall0"]]
		elif flood_mode:
			scheduled = [[105,"SaltGallery"]] if client_name == "A16" else [[210,"SaltSpire"],[414,"EastWall0"]]
	var art := FileAccess.get_file_as_bytes(_option("--visual", "res://restart.visual.json"))
	var district = JSON.parse_string(art.get_string_from_utf8())
	if not district is Dictionary:
		push_error("Missing or invalid castle visual")
		get_tree().quit(2)
		return
	visual_crc = replica.checksum(art)
	sources = district.sources
	world = World.instantiate()
	world.set_meta("test_controls", true)
	var choice := Quality.from_arguments(OS.get_cmdline_user_args())
	if not Quality.is_choice(choice):
		push_error("Unknown castle profile " + choice)
		get_tree().quit(2)
		return
	var android := OS.has_feature("android")
	var model := OS.get_model_name() if android else ""
	var graphics := Quality.castle_profile(choice,android,model,RenderingServer.get_video_adapter_name())
	optimized_room = android and graphics == "low" and flood_mode and not OS.get_cmdline_user_args().has("--reference-room")
	if android and graphics == "high":
		get_tree().root.content_scale_size = Vector2i(1920,1080)
	world.args = PackedStringArray(["--profile="+graphics])
	if probe and probe.variant != "after" and not drift:
		world.args.append("--reference-shadows")
	add_child(world)
	world.demo_mode = "capture"
	if town_mode in ["full","auto","impact","chain","district"]:
		town = Town.new()
		town.support_trial = support_trial
		town.repeat_cuts = repeat_cuts
		town.mobile_district = town_mode == "district" and graphics == "low" and not OS.get_cmdline_user_args().has("--reference-district")
		world.add_child(town)
		var stats := town.build(world.field,town_mode in ["auto","impact","chain","district"],graphics=="low")
		world.flora.lot_reserved = town.reserved
		stats["mode"] = "rooms" if rooms else "repeat" if repeat_cuts else "wake" if support_trial else town_mode
		print("CASTLE TOWN ",JSON.stringify(stats))
	elif town_mode == "bare":
		print('CASTLE TOWN {"mode":"bare","houses":0}')
	exterior_far = world.explorer.camera.far
	_view()
	var deadline := Time.get_ticks_msec() + 90000
	while (not world.playing or world.fortress.is_busy()) and Time.get_ticks_msec() < deadline:
		await get_tree().process_frame
	if not world.playing or world.fortress.is_busy():
		_stop("scene timeout")
		return
	world.hud.visible = false
	world.hud.hud_hidden = true
	nodes = await Models.restore(world, district, deadline, town_mode in ["auto","impact","chain","district"] and graphics == "low")
	if nodes.is_empty():
		_stop("model restore")
		return
	# All moving models below are detached from local rigid bodies.
	PhysicsServer3D.set_active(false)
	if flood_mode:
		cellar = Cellar.new()
		cellar.position = Vector3(-39.2,14.,-61.5)
		cellar.rotation.y = PI*.5
		world.add_child(cellar)
		cellar.build(world.fortress.citadel,true,multi,drift)
		if optimized_room:
			cutaway = cellar.cutaway_walls()
		cellar.present(PackedByteArray())
		if city_mode:
			var surface = load("res://tools/city_pane.gd").new()
			world.add_child(surface)
			if not await surface.open_pane(cellar.source,city_mode):
				_stop("city pane unavailable")
				return
			pane = surface
			var effects := _option("--city-effects","")
			if effects:
				debris_view = load("res://tools/city_debris.gd").new()
				world.add_child(debris_view)
				var pose := town.global_transform*town._poses[debris_view.LOT]
				if not await debris_view.prepare(client_name,pose,effects):
					_stop("debris setup failed")
					return
		Input.mouse_mode = Input.MOUSE_MODE_VISIBLE
	var layer := CanvasLayer.new()
	add_child(layer)
	layer.add_child(overlay)
	overlay.draw.connect(_draw)
	for node in nodes.values():
		node.visible = false
	port = int(_option("--port", "42821"))
	var film := int(_option("--film-port", "0"))
	if film > 0:
		if capture.connect_to_host("127.0.0.1", film) != OK:
			_stop("capture unavailable")
			return
		RenderingServer.frame_post_draw.connect(_capture)
	if link.connect_to_host("127.0.0.1", port) != OK:
		_stop("connection failed")
		return
	previous = Time.get_ticks_usec()
	var viewport := get_viewport()
	var window := get_tree().root
	var pixels := window.size
	if window.content_scale_mode == Window.CONTENT_SCALE_MODE_VIEWPORT:
		pixels = Vector2i(viewport.get_visible_rect().size)
	var sun: DirectionalLight3D
	for light in world.atmosphere.get_children():
		if light is DirectionalLight3D:
			sun = light
	print("CASTLE GRAPHICS ",JSON.stringify({"profile":world.profile,"model":model,
		"scale":viewport.scaling_3d_scale,"width":pixels.x,"height":pixels.y,
		"aa":viewport.screen_space_aa,"shadow_range":sun.directional_shadow_max_distance,
		"shadow_mode":sun.directional_shadow_mode,"room_culling":optimized_room}))
	print("CASTLE CONNECT ", client_name, " crc=", visual_crc, " parts=", nodes.size())
	set_process(true)


func _stop(reason := "") -> void:
	if stopping:
		return
	stopping = true
	set_process(false)
	if RenderingServer.frame_post_draw.is_connected(_measure):
		RenderingServer.frame_post_draw.disconnect(_measure)
	if RenderingServer.frame_post_draw.is_connected(_capture):
		RenderingServer.frame_post_draw.disconnect(_capture)
	if not reason.is_empty():
		push_error("CASTLE FAIL " + reason)
	print("CASTLE END peer=", client_name, " bytes=", snapshot_bytes, " rejected=", rejected, " frames=", replica.received, " tick=", replica.tick, " reason=", reason)
	link.disconnect_from_host()
	capture.disconnect_from_host()
	if pane:
		await pane.close_pane()
	if debris_view:
		await debris_view.finish_effect()
	world.stop(0 if reason.is_empty() else 1)


# Only resume a running editable session. Never replay a gameplay command.
func _lost(reason: String, delay := 600) -> void:
	var now := Time.get_ticks_msec()
	if not editing or (replica.tick < 0 and not retry_until) or (retry_until and now >= retry_until):
		_stop(reason)
		return
	if not retry_until:
		resume_epoch = replica.epoch
		retry_until = now + 4000
		print("CASTLE LOST tick=", replica.tick, " reason=", reason)
	link.disconnect_from_host()
	reconnect_at = now + delay
	overlay.queue_redraw()


func _send(message: Dictionary) -> void:
	if link.put_data((JSON.stringify(message) + "\n").to_utf8_buffer()) != OK:
		_lost("write failed")


func _wall_cut(lot: int, wall: int, at := 0) -> void:
	sequence += 1
	var request := {"type":"wall","epoch":replica.epoch,"seq":sequence,"lot":lot,"wall":wall}
	if at:
		request["at"] = at
	_send(request)


func _deck_cut(lot: int, side: int, at := 0) -> void:
	sequence += 1
	var request := {"type":"deck","epoch":replica.epoch,"seq":sequence,"lot":lot,"side":side}
	if at:
		request["at"] = at
	_send(request)


func _strike(source: String) -> void:
	if multi and source in ["Upper","Middle"]:
		var target := int(source == "Middle")
		if replica.cellar.is_empty() or replica.cellar.decode_u32(28+4*target):
			return
		sequence += 1
		_send({"type":"pierce", "seq":sequence, "epoch":replica.epoch, "target":target})
		return
	for id in replica.owners:
		var host: Dictionary = replica.owners[id]
		if host.parts.size() < 2:
			continue
		for part in host.parts:
			if part[0] == source:
				sequence += 1
				var request := {"type":"split", "seq":sequence, "id":id, "generation":host.generation, "member":part[2]}
				if world_id:
					request["epoch"] = replica.epoch
				_send(request)
				print("CASTLE STRIKE ", source, " tick=", replica.tick, " host=", id)
				return


func _pick(screen: Vector2) -> String:
	# Local physics is disabled. Pick the nearest visible mesh tile in
	# model space and send only its identity to the authority.
	var camera: Camera3D = world.explorer.camera
	var origin := camera.project_ray_origin(screen)
	var ray := camera.project_ray_normal(screen)
	var nearest := INF
	var name_hit := ""
	for source in nodes:
		for tile in nodes[source].get_children():
			if not tile is MeshInstance3D or not tile.visible:
				continue
			var inv: Transform3D = tile.global_transform.affine_inverse()
			var local_origin := inv*origin
			var local_ray := inv.basis*ray
			for bounds: AABB in tile.get_meta("pick_boxes",[tile.get_aabb()]):
				var hit = bounds.intersects_ray(local_origin,local_ray)
				if hit != null:
					var distance := origin.distance_squared_to(tile.to_global(hit))
					if distance < nearest:
						nearest = distance
						name_hit = source
	return name_hit


func _command(screen := Vector2(-1,-1)) -> void:
	if replica.peer < 0 or replica.peers < 2 or finished or stopping or reconnect_at:
		return
	if replica.tick < 0:
		sequence += 1
		_send({"type":"collapse", "seq":sequence})
	elif flood_mode and not auto_cut:
		var size := get_viewport().get_visible_rect().size
		if screen.x < 0:
			_strike("EastWall0" if inside else "SaltGallery")
		elif screen.y >= size.y*.865:
			if inside and multi:
				match int(screen.x*4./size.x):
					0: _strike("Upper")
					1: _strike("Middle")
					2: _strike("EastWall0")
					3: inside = false
				return
			match int(screen.x*3./size.x):
				0: _strike("SaltGallery")
				1: _strike("EastWall0")
				2: inside = not inside
		elif inside:
			if multi:
				var camera: Camera3D = world.explorer.camera
				var ray_from := cellar.to_local(camera.project_ray_origin(screen))
				var ray_dir := cellar.global_basis.inverse()*camera.project_ray_normal(screen)
				var hit = Plane(Vector3.BACK,0.).intersects_ray(ray_from,ray_dir)
				if hit != null and absf(hit.x) < 2.125 and hit.y >= .3 and hit.y <= 3.8:
					_strike("Upper" if hit.y > 2.24 else ("Middle" if hit.y > 1.45 else "EastWall0"))
			else:
				_strike("EastWall0")
		else:
			if rooms:
				var eye: Camera3D = world.explorer.camera
				var wall := town.wall_at(eye.project_ray_origin(screen),eye.project_ray_normal(screen),replica.ruins)
				if wall.x >= 0:
					_wall_cut(wall.x,wall.y)
					return
			if repeat_cuts:
				var camera: Camera3D = world.explorer.camera
				var point = Plane(Vector3.UP,2.15).intersects_ray(camera.project_ray_origin(screen),camera.project_ray_normal(screen))
				if point != null:
					var pick := town.deck_at(point,replica.ruins)
					if pick.x >= 0:
						_deck_cut(pick.x,pick.y)
						return
			_strike(_pick(screen))
	elif editing:
		_strike(_pick(screen if screen.x >= 0 else get_viewport().get_mouse_position()))
	else:
		sequence += 1
		_send({"type":"push", "seq":sequence, "id":91, "generation":replica.owners[91].generation})


func _input(event: InputEvent) -> void:
	# The top bar selects a viewpoint without rewinding the live simulation.
	if town and not auto_cut and not inside and replica.tick >= 0:
		if event is InputEventScreenDrag or (event is InputEventScreenTouch and event.pressed) \
				or (event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT) \
				or (event is InputEventMouseMotion and event.button_mask & MOUSE_BUTTON_MASK_LEFT):
			var size := get_viewport().get_visible_rect().size
			if event.position.y <= size.y*.08:
				tour_position = ROUND_TICKS*clampf(event.position.x/size.x,0.,1.)
				return
	if event is InputEventKey and event.pressed and not event.echo:
		if event.keycode == KEY_SPACE:
			_command()
		elif flood_mode and not auto_cut and event.keycode == KEY_TAB:
			inside = not inside
		elif event.keycode == KEY_ESCAPE and is_instance_valid(world):
			_stop()
	elif event is InputEventScreenTouch and event.pressed:
		_command(event.position)
	elif editing and event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT and event.device != InputEvent.DEVICE_ID_EMULATION:
		_command(event.position)


func _packet(line: String) -> void:
	var msg = JSON.parse_string(line)
	if not msg is Dictionary:
		_stop("invalid message")
		return
	match msg.get("type"):
		"welcome":
			var identity := int(msg.get("world", 0))
			var saved_tick := int(msg.get("restored_at", 0))
			if not replica.welcome(msg, sources, visual_crc) or replica.editable != editing or replica.flood_mode != flood_mode or replica.multi != multi or replica.drift != drift:
				_stop("inconsistent ownership or art")
				return
			if replica.rooms != rooms or replica.repeat_cuts != repeat_cuts or replica.support_trial != support_trial or replica.sections != (town_mode == "district") or replica.impact != (town_mode in ["impact","chain","district"]) or replica.chain != (town_mode in ["chain","district"]):
				_stop("inconsistent city mode")
				return
			if replica.impact:
				if msg.get("town_crc") != replica.checksum(town.plan_bytes()):
					_stop("inconsistent city layout")
					return
				replica.town_kinds = town._kinds
			if resume_epoch >= 0:
				if identity != world_id or (replica.epoch != resume_epoch and (not world_id or saved_tick <= 0 or saved_tick > msg.tick)):
					_stop("wrong world or unrelated session")
					return
				if replica.epoch != resume_epoch:
					# A cold restart may roll back to the last completed save.
					# A fresh replica already discarded interpolation and deltas.
					traffic.clear()
					window_bytes = 0
					last_split = -100
			world_id = identity
			restored_at = saved_tick
			server_pid = int(msg.get("pid", 0))
			var limit := int(msg.get("end_tick", ROUND_TICKS))
			if limit < ROUND_TICKS or limit > 300 * ROUND_TICKS or limit % ROUND_TICKS or (retry_until and limit != end_tick):
				_stop("inconsistent session duration")
				return
			end_tick = limit
			test_link = msg.get("test_link", "")
			print("CASTLE JOIN id=", replica.peer, " epoch=", replica.epoch, " tick=", msg.tick)
			if msg.running:
				return # Wait for the current snapshot before displaying a late join.
			replica.present(nodes, 0)
			for node in nodes.values():
				node.visible = not room_only
		"lobby":
			if replica.epoch == msg.epoch and replica.tick < 0:
				replica.peers = int(msg.peers)
		"frame", "packed":
			var count := line.length() + 1
			snapshot_bytes += count
			window_bytes += count
			traffic.append([int(msg.tick), count])
			while traffic.size() > 1 and traffic[0][0] <= int(msg.tick) - 60:
				window_bytes -= traffic.pop_front()[1]
			var revision := replica.revision
			if not replica.accept(msg, line):
				waiting_keyframe = true
				rejected += 1
				print("CASTLE REJECT tick=", msg.get("tick"))
				return
			if flood_mode:
				cellar.present(replica.cellar,pane!=null)
				if debris_view:
					debris_view.observe(town,replica.ruins,replica.cellar,replica.tick)
				var ml := replica.cellar.decode_u32(12)
				if replica.tick % 60 == 0 or (last_water == 0 and ml > 0) or last_water < 0:
					print("CASTLE WATER tick=",replica.tick," ml=",ml," opened=",replica.cellar.decode_u32(4)," hash=",msg.hash)
				last_water = ml
			if probe:
				probe.snapshot()
			waiting_keyframe = false
			last_snapshot = Time.get_ticks_msec()
			if retry_until:
				retry_until = 0
				rejoined = true
				print("CASTLE RESUMED tick=", replica.tick)
			if editing and (revision != replica.revision or replica.received == 1):
				print("CASTLE MAP tick=", replica.tick, " revision=", replica.revision, " bodies=", replica.owners.size())
				if revision != replica.revision:
					last_split = replica.tick
			if replica.received == 1:
				for node in nodes.values():
					node.visible = not room_only
				clock = replica.tick
				print("CASTLE START tick=", replica.tick)
			_send({"type":"ack", "tick":replica.tick, "hash":msg.hash})
			if replica.tick == end_tick and not reconnect_at:
				finished = Time.get_ticks_msec()
				print("CASTLE SYNC peer=", client_name, " tick=", replica.tick, " hash=", msg.hash, " frames=", replica.received)


func _network() -> void:
	if finished:
		return
	link.poll()
	if link.get_status() == StreamPeerTCP.STATUS_CONNECTING:
		return
	if link.get_status() != StreamPeerTCP.STATUS_CONNECTED:
		_lost("server disconnected")
		return
	if not joined:
		joined = true
		link.set_no_delay(true)
		var hello := {"type":"join", "name":client_name}
		if editing:
			hello["codec"] = "packed12" if rooms else "packed11" if repeat_cuts else "packed10" if support_trial else "packed9" if town_mode == "district" else "packed7" if town_mode == "chain" else "packed6" if town_mode == "impact" else "packed5" if drift else ("packed4" if multi else ("packed3" if flood_mode else "packed2"))
		elif not OS.get_cmdline_user_args().has("--legacy"):
			hello["codec"] = "packed1"
		_send(hello)
		if reconnect_at or stopping:
			return
	var available := mini(link.get_available_bytes(), MAX_MESSAGE)
	if available:
		var result := link.get_data(available)
		if result[0] != OK:
			_lost("read failed")
			return
		pending.append_array(result[1])
		var at := 0
		while not stopping and not reconnect_at:
			var end := pending.find(10, at)
			if end == -1:
				break
			if end - at > MAX_MESSAGE:
				_stop("oversized packet")
				return
			_packet(pending.slice(at, end).get_string_from_utf8())
			at = end + 1
		pending = pending.slice(at)
		if pending.size() > MAX_MESSAGE:
			_stop("unterminated packet")


func _process(delta: float) -> void:
	if town and not inside and not auto_cut and replica.tick >= 0:
		var step := Input.get_axis("ui_left","ui_right")
		if step:
			tour_position = clampf((clock if tour_position < 0 else tour_position)+delta*step*150.,0.,ROUND_TICKS)
	var msec := Time.get_ticks_msec()
	if retry_until and msec >= retry_until:
		_stop("session recovery timed out")
		return
	if reconnect_at:
		if Time.get_ticks_msec() < reconnect_at:
			return
		reconnect_at = 0
		replica = Replica.new()
		link = StreamPeerTCP.new()
		joined = false
		pending.clear()
		if link.connect_to_host("127.0.0.1", port) != OK:
			_lost("reconnect failed")
			return
	_network()
	if stopping or reconnect_at:
		return
	if editing and not finished and not retry_until and last_snapshot and msec - last_snapshot > 2500:
		_lost("snapshot timeout")
		return
	var now := Time.get_ticks_usec()
	if replica.tick >= 0:
		# The local USB link is ordered. Blend towards the newest snapshot
		# over one send interval. Never extrapolate or replay a backlog.
		var target := float(replica.tick)
		clock = clampf(clock + (now - previous) * .00006, maxf(clock, target - 3.), target)
		replica.present(nodes, clock)
		if replica.impact:
			town.present(replica.frames,clock)
		if pane and not finished:
			pane.publish(cellar._mask)
		if editing and not scheduled.is_empty() and replica.tick >= scheduled[0][0]:
			var action: Array = scheduled.pop_front()
			if action[1] == "Wall":
				_wall_cut(action[2],action[3],action[4])
			elif action[1] == "Deck":
				_deck_cut(action[2],action[3],action[4])
			else:
				_strike(action[1])
		if editing and not rejoined and replica.tick >= 528 and OS.get_cmdline_user_args().has("--rejoin"):
			_lost("scheduled reconnect", 700)
	elif auto_cut and (not editing or client_name == "A16") and replica.peers >= (3 if trio else 2) and not sequence:
		if not countdown:
			countdown = Time.get_ticks_msec() + 3500
			if probe and probe.variant == "scan":
				countdown = Time.get_ticks_msec() + 90000
				await probe.scan(world)
				countdown = Time.get_ticks_msec() + 1000
		elif Time.get_ticks_msec() >= countdown:
			_command()
	previous = now
	_view()
	if debris_view:
		debris_view.present_effect(clock,not inside)
	overlay.queue_redraw()
	if finished and Time.get_ticks_msec() - finished > 1200:
		_stop()


func _edit_view() -> void:
	var phase := fmod(clock, ROUND_TICKS) if clock < end_tick else float(ROUND_TICKS)
	var side := 1. if client_name == "A16" else -1.
	var turn := smoothstep(128., 238., phase)
	var drift := smoothstep(200., 465., phase)
	var drop := smoothstep(300., 487., phase)
	var wide := smoothstep(570., 780., phase)
	var wall := Vector3(-44 + 3*smoothstep(50., 180., phase), 30, -60)
	var tower := Vector3(-41 + drift*26, 37 - drop*40, -44)
	var focus := wall.lerp(tower, turn).lerp(Vector3(-32, 13, -47), wide)
	var eye := Vector3(-21, 41 + side*4, -57 + side*10)
	eye = eye.lerp(Vector3(-17 + side*9 + drift*21, 48 - drop*19, -11 + drift*3), turn)
	eye = eye.lerp(Vector3(38 + side*12, 56, 5 + side*14), wide)
	world.explorer.camera.fov = 53 + turn*5 + drop*8
	world.explorer.place(eye, focus)


# The cutaway fits between 8 and 19 m from the camera. Stop submitting
# exterior meshes and their shadow casters once the camera is fully inside.
# Ownership, animation and the terrain viewer keep following the live world.
func _room_visibility(interior: bool) -> void:
	if not optimized_room or interior == room_only:
		return
	room_only = interior
	if cutaway:
		cutaway.visible = interior
	world.explorer.camera.far = 19. if interior else exterior_far
	world.atmosphere.water.visible = not interior
	world.fortress.visible = not interior
	world.flora.visible = not interior
	for model in nodes.values():
		model.visible = not interior and replica.tick >= 0


func _flood_view() -> void:
	var turn := smoothstep(50.,165.,clock) if multi else smoothstep(70.,275.,clock)
	var move := smoothstep(167.,249.,clock) if multi else smoothstep(292.,397.,clock)
	if not auto_cut:
		turn = 0.
		move = float(inside)
	# Pull clear of the falling spire, then look back towards the east footing.
	var eye := Vector3(-16,49,-8).lerp(Vector3(13,46,-22),turn)
	var focus := Vector3(-45,35,-47).lerp(Vector3(-31,29,-45),turn)
	if cellar:
		var pan := smoothstep(420.,760.,clock)
		var room_eye := cellar.to_global(Vector3(2.2-3.6*pan,3.55+(.6*pan if drift else 0.),11.8))
		eye = eye.lerp(room_eye,move)
		focus = focus.lerp(cellar.to_global(Vector3(0,1.93,0)),move)
	_room_visibility(move >= 1. and cellar != null)
	# Cut away the cliff stair between the camera and the cellar facade.
	world.explorer.camera.near = lerpf(.06,8.,smoothstep(.48,.92,move))
	world.explorer.camera.fov = lerpf(52.,30.,move)
	world.explorer.place(eye,focus)


func _view() -> void:
	if city_mode:
		inside = (clock >= 411 and clock < 498) or clock >= 681
	if not town_mode.is_empty():
		if town:
			town.visible = not inside
		if not inside:
			_room_visibility(false)
			var phase := clock if tour_position < 0 else tour_position
			if town_mode in ["impact","chain","district"]:
				Town.impact_view(world.explorer.camera,world.explorer,phase,town_mode in ["chain","district"],support_trial,repeat_cuts,rooms and (not city_mode or phase>=498.))
			else:
				Town.view(world.explorer.camera,world.explorer,phase)
			if town:
				town.update_detail(world.explorer.camera.global_position)
			return
	if flood_mode:
		_flood_view()
		return
	if editing:
		_edit_view()
		return
	var t := smoothstep(0., 370., clock)
	var turn := smoothstep(340., 590., clock)
	var landing := smoothstep(440., 640., clock)
	var coast := smoothstep(524., 780., clock)
	var angle := 1. if client_name == "A16" else -1.
	world.explorer.camera.fov = 58 - t * 5 + turn * 6 - coast * 6
	var eye := Vector3(-29 - 8*t + 28*turn + 8*coast + angle*7., 54 - 5*t - 20*landing + angle*3., 6 - 8*t - 10*turn - 12*coast)
	var focus := Vector3(-46 + 12*t + 17*turn, 37 - 36*smoothstep(405., 574., clock) - 4*coast, -46 + 2*t - 12*coast)
	world.explorer.place(eye, focus)


func _draw_flood() -> void:
	var size := get_viewport().get_visible_rect().size
	var k := size.y/720.
	var ink := Color("78eee2")
	var font: Font = world.hud.bold
	var ml := 0 if replica.cellar.is_empty() else replica.cellar.decode_u32(12)
	var text := "%s    /    JOLT    %03d" % [client_name,maxi(replica.tick,0)]
	var displaced := replica.cellar.decode_u32(36) if drift and ml else 0
	var state := "East wall intact" if not ml else "Cellar    %.2f m     /     %.2f m³" % [(ml+displaced)/24e6,ml/1e6]
	if replica.chain and not inside:
		var strikes := replica.ruins.values().filter(func(r): return r.source >= 0)
		state = "Harbour   /   %d houses hit" % replica.ruins.size()
		if rooms:
			state = "Tap a ground-floor wall" if not auto_cut else "Harbour   /   Room supports"
		elif repeat_cuts and not auto_cut and not replica.ruins.is_empty():
			state = "Tap a quay under rubble to cut it"
		elif not strikes.is_empty():
			state += "   /   %d secondary" % strikes.size()
	if replica.tick < 0:
		state = "Waiting for a second player" if replica.peers < 2 else ("Ready" if auto_cut else "Tap or press Space to start")
	if reconnect_at or waiting_keyframe or retry_until:
		state = "Waiting for server state"
	overlay.draw_rect(Rect2(0,0,size.x,49*k),Color("0a1c26ed"))
	overlay.draw_string(font,Vector2(24,33)*k,text,HORIZONTAL_ALIGNMENT_LEFT,-1,22*k,ink)
	overlay.draw_string(font,Vector2(size.x-590*k,33*k),state,HORIZONTAL_ALIGNMENT_RIGHT,566*k,22*k,Color.WHITE)
	if not auto_cut and replica.tick >= 0:
		if town and not inside:
			var progress := clampf((clock if tour_position < 0 else tour_position)/ROUND_TICKS,0.,1.)
			overlay.draw_string(font,Vector2(0,32)*k,"Drag to explore",HORIZONTAL_ALIGNMENT_CENTER,size.x,22*k,ink)
			overlay.draw_rect(Rect2(0,47*k,progress*size.x,3*k),ink)
		var lower := replica.cellar.decode_u32(4) > 0
		var actions := ["Hit Salt tower","Wall breached" if lower else "Breach east wall",
			"View castle" if inside else "View cellar"]
		if multi and inside:
			actions = ["Upper open" if replica.cellar.decode_u32(28) else "Hit upper",
				"Middle open" if replica.cellar.decode_u32(32) else "Hit middle",
				"Lower open" if lower else "Break wall", "View castle"]
		var width := size.x/actions.size()
		for i in actions.size():
			var action = actions[i]
			overlay.draw_rect(Rect2(i*width,size.y*.865,width-2,size.y*.135), Color("102935ed"))
			overlay.draw_string(font,Vector2(i*width,size.y*.945),action,HORIZONTAL_ALIGNMENT_CENTER,width,25*k,ink)


func _draw() -> void:
	if flood_mode:
		_draw_flood()
		return
	var size := get_viewport().get_visible_rect().size
	var scale := size.y / 1080.
	var x := size.x * .5 - 440 * scale
	var ink := Color("79ebd1") if replica.packed else Color("ffdb91")
	if editing and client_name == "Mac":
		ink = Color("ffdb91")
	if test_link:
		ink = Color("79ebd1") if test_link == "clean" else Color("ffbc7d")
	var label := "Galaxy A16" if client_name == "A16" else client_name
	var prompt := "Waiting for a second player"
	if replica.peers >= 2:
		prompt = "Tap or press Space to cut" if not auto_cut else "Ready to cut ten supports"
	if replica.tick >= 0:
		prompt = "RX   %.1f KiB/s    ·    %.1f KiB total" % [window_bytes / 1024., snapshot_bytes / 1024.]
		if editing:
			prompt = "%d bodies   /   %d parts   /   REV %d" % [replica.owners.size(), nodes.size(), replica.revision]
			if test_link:
				prompt = "%d online   /   %d bodies   /   REV %d" % [replica.peers, replica.owners.size(), replica.revision]
			if reconnect_at:
				prompt = "Reconnecting to Jolt..."
			elif waiting_keyframe:
				prompt = "Missing update   /   waiting for sync"
			elif test_link and not finished and Time.get_ticks_msec() - last_snapshot > 230:
				prompt = "Link stalled   /   %d ms" % (Time.get_ticks_msec() - last_snapshot)
			elif rejoined and replica.received < 24:
				prompt = "Rejoined   /   %d bodies   /   REV %d" % [replica.owners.size(), replica.revision]
			elif replica.tick - last_split < 45:
				prompt = "Split   /   %d bodies   /   REV %d" % [replica.owners.size(), replica.revision]
	if world_id:
		if retry_until:
			prompt = "Server offline   /   reconnecting"
			ink = Color("ff977c")
		elif restored_at and replica.received < 36:
			prompt = "Restored tick %d   /   %d bodies" % [restored_at, replica.owners.size()]
			ink = Color("79ebd1")
	if probe and replica.tick >= 0:
		ink = Color("ffce88") if probe.variant == "before" else Color("79ebd1")
		prompt = "%d bodies   /   Max gap %.0f ms" % [replica.owners.size(), probe.max_gap]
	for i in 2:
		var y := (40 if i == 0 else 963) * scale
		var panel := StyleBoxFlat.new()
		panel.bg_color = Color("0d222bf2")
		panel.set_corner_radius_all(roundi(12*scale))
		overlay.draw_style_box(panel, Rect2(x,y,880*scale,76*scale))
		var codec := "DELTA" if replica.packed else "FULL JSON"
		if editing:
			codec = "JOLT"
		if test_link:
			codec = "STABLE" if test_link == "clean" else "UNSTABLE"
		if server_pid:
			codec = "PID %d" % server_pid
		if probe:
			codec = probe.variant.to_upper()
		var text := "%s   /   %s" % [label, codec] if i == 0 else prompt
		var right := "TICK  %03d" % roundi(clock) if i == 0 else "%05.2f s" % (clock/60.)
		var font: Font = world.hud.bold
		var pt := roundi((33 if i == 0 else 27)*scale)
		overlay.draw_string(font, Vector2(x+25*scale,y+49*scale), text, HORIZONTAL_ALIGNMENT_LEFT, -1, pt, ink if i == 0 else Color.WHITE)
		overlay.draw_string(font, Vector2(x+630*scale,y+49*scale), right, HORIZONTAL_ALIGNMENT_RIGHT, 224*scale, pt, Color.WHITE if i == 0 else ink)


func _measure() -> void:
	probe.draw(get_viewport(), replica.tick, end_tick)


func _capture() -> void:
	capture.poll()
	var now := Time.get_ticks_usec()
	if replica.epoch < 0 or now - last_capture < 30000 or capture.get_status() != StreamPeerTCP.STATUS_CONNECTED:
		return
	last_capture = now
	var frame := get_viewport().get_texture().get_image()
	var jpeg := frame.save_jpg_to_buffer(.91)
	capture.put_u32(jpeg.size())
	capture.put_32(replica.tick if flood_mode else (roundi(clock) if replica.tick >= 0 else -1))
	if capture.put_data(jpeg) != OK:
		_stop("capture disconnected")
