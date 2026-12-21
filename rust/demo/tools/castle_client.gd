extends Node
## Opt-in two-player castle fixture. The app supplies art and input only.
const Models = preload("res://tools/castle_models.gd")
const World = preload("res://world.tscn")
const Replica = preload("res://tools/castle_replica.gd")
const MAX_MESSAGE := 131072
const END := 780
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
	world.args = PackedStringArray(["--profile=low" if OS.has_feature("android") else "--profile=high"])
	add_child(world)
	world.demo_mode = "capture"
	_view()
	var deadline := Time.get_ticks_msec() + 90000
	while (not world.playing or world.fortress.is_busy()) and Time.get_ticks_msec() < deadline:
		await get_tree().process_frame
	if not world.playing or world.fortress.is_busy():
		_stop("scene timeout")
		return
	world.hud.visible = false
	world.hud.hud_hidden = true
	nodes = await Models.restore(world, district, deadline)
	if nodes.is_empty():
		_stop("model restore")
		return
	# All moving models below are detached from local rigid bodies.
	PhysicsServer3D.set_active(false)
	var layer := CanvasLayer.new()
	add_child(layer)
	layer.add_child(overlay)
	overlay.draw.connect(_draw)
	for node in nodes.values():
		node.visible = false
	var port := int(_option("--port", "42821"))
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
	print("CASTLE CONNECT ", client_name, " crc=", visual_crc, " parts=", nodes.size())
	set_process(true)


func _stop(reason := "") -> void:
	if stopping:
		return
	stopping = true
	set_process(false)
	if RenderingServer.frame_post_draw.is_connected(_capture):
		RenderingServer.frame_post_draw.disconnect(_capture)
	if not reason.is_empty():
		push_error("CASTLE FAIL " + reason)
	print("CASTLE END peer=", client_name, " bytes=", snapshot_bytes, " rejected=", rejected, " frames=", replica.received, " tick=", replica.tick, " reason=", reason)
	link.disconnect_from_host()
	capture.disconnect_from_host()
	world.stop(0 if reason.is_empty() else 1)


func _send(message: Dictionary) -> void:
	if link.put_data((JSON.stringify(message) + "\n").to_utf8_buffer()) != OK:
		_stop("write failed")


func _command() -> void:
	if replica.peer < 0 or replica.peers < 2 or finished or stopping:
		return
	sequence += 1
	if replica.tick < 0:
		_send({"type":"collapse", "seq":sequence})
	else:
		_send({"type":"push", "seq":sequence, "id":91, "generation":replica.owners[91].generation})


func _input(event: InputEvent) -> void:
	if event is InputEventKey and event.pressed and not event.echo:
		if event.keycode == KEY_SPACE:
			_command()
		elif event.keycode == KEY_ESCAPE and is_instance_valid(world):
			_stop()
	elif event is InputEventScreenTouch and event.pressed:
		_command()


func _packet(line: String) -> void:
	var msg = JSON.parse_string(line)
	if not msg is Dictionary:
		_stop("invalid message")
		return
	match msg.get("type"):
		"welcome":
			if not replica.welcome(msg, sources, visual_crc):
				_stop("inconsistent ownership or art")
				return
			print("CASTLE JOIN id=", replica.peer, " epoch=", replica.epoch, " tick=", msg.tick)
			replica.present(nodes, 0)
			for node in nodes.values():
				node.visible = true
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
			if not replica.accept(msg, line):
				rejected += 1
				print("CASTLE REJECT tick=", msg.get("tick"))
				return
			if replica.received == 1:
				clock = replica.tick
				print("CASTLE START tick=", replica.tick)
			_send({"type":"ack", "tick":replica.tick, "hash":msg.hash})
			if replica.tick == END:
				finished = Time.get_ticks_msec()
				print("CASTLE SYNC peer=", client_name, " tick=", replica.tick, " hash=", msg.hash, " frames=", replica.received)


func _network() -> void:
	if finished:
		return
	link.poll()
	if link.get_status() == StreamPeerTCP.STATUS_CONNECTING:
		return
	if link.get_status() != StreamPeerTCP.STATUS_CONNECTED:
		_stop("server disconnected")
		return
	if not joined:
		joined = true
		link.set_no_delay(true)
		var hello := {"type":"join", "name":client_name}
		if not OS.get_cmdline_user_args().has("--legacy"):
			hello["codec"] = "packed1"
		_send(hello)
	var available := mini(link.get_available_bytes(), MAX_MESSAGE)
	if available:
		var result := link.get_data(available)
		if result[0] != OK:
			_stop("read failed")
			return
		pending.append_array(result[1])
		var at := 0
		while not stopping:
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


func _process(_delta: float) -> void:
	_network()
	if stopping:
		return
	var now := Time.get_ticks_usec()
	if replica.tick >= 0:
		# The local USB link is ordered. Blend towards the newest snapshot
		# over one send interval. Never extrapolate or replay a backlog.
		var target := float(replica.tick)
		clock = clampf(clock + (now - previous) * .00006, maxf(clock, target - 3.), target)
		replica.present(nodes, clock)
	elif auto_cut and replica.peers >= 2 and not sequence:
		if not countdown:
			countdown = Time.get_ticks_msec() + 3500
		elif Time.get_ticks_msec() >= countdown:
			_command()
	previous = now
	_view()
	overlay.queue_redraw()
	if finished and Time.get_ticks_msec() - finished > 1200:
		_stop()


func _view() -> void:
	var t := smoothstep(0., 370., clock)
	var turn := smoothstep(340., 590., clock)
	var landing := smoothstep(440., 640., clock)
	var coast := smoothstep(524., 780., clock)
	var angle := 1. if client_name == "A16" else -1.
	world.explorer.camera.fov = 58 - t * 5 + turn * 6 - coast * 6
	var eye := Vector3(-29 - 8*t + 28*turn + 8*coast + angle*7., 54 - 5*t - 20*landing + angle*3., 6 - 8*t - 10*turn - 12*coast)
	var focus := Vector3(-46 + 12*t + 17*turn, 37 - 36*smoothstep(405., 574., clock) - 4*coast, -46 + 2*t - 12*coast)
	world.explorer.place(eye, focus)


func _draw() -> void:
	var size := get_viewport().get_visible_rect().size
	var scale := size.y / 1080.
	var x := size.x * .5 - 440 * scale
	var ink := Color("79ebd1") if replica.packed else Color("ffdb91")
	var label := "Galaxy A16" if client_name == "A16" else client_name
	var prompt := "Waiting for a second player"
	if replica.peers >= 2:
		prompt = "Tap or press Space to cut" if not auto_cut else "Ready to cut ten supports"
	if replica.tick >= 0:
		prompt = "RX   %.1f KiB/s    ·    %.1f KiB total" % [window_bytes / 1024., snapshot_bytes / 1024.]
	for i in 2:
		var y := (40 if i == 0 else 963) * scale
		var panel := StyleBoxFlat.new()
		panel.bg_color = Color("0d222bf2")
		panel.set_corner_radius_all(roundi(12*scale))
		overlay.draw_style_box(panel, Rect2(x,y,880*scale,76*scale))
		var codec := "DELTA" if replica.packed else "FULL JSON"
		var text := "%s   /   %s" % [label, codec] if i == 0 else prompt
		var right := "TICK  %03d" % roundi(clock) if i == 0 else "%05.2f s" % (clock/60.)
		var font: Font = world.hud.bold
		var pt := roundi((33 if i == 0 else 27)*scale)
		overlay.draw_string(font, Vector2(x+25*scale,y+49*scale), text, HORIZONTAL_ALIGNMENT_LEFT, -1, pt, ink if i == 0 else Color.WHITE)
		overlay.draw_string(font, Vector2(x+630*scale,y+49*scale), right, HORIZONTAL_ALIGNMENT_RIGHT, 224*scale, pt, Color.WHITE if i == 0 else ink)


func _capture() -> void:
	capture.poll()
	var now := Time.get_ticks_usec()
	if replica.epoch < 0 or now - last_capture < 30000 or capture.get_status() != StreamPeerTCP.STATUS_CONNECTED:
		return
	last_capture = now
	var frame := get_viewport().get_texture().get_image()
	var jpeg := frame.save_jpg_to_buffer(.91)
	capture.put_u32(jpeg.size())
	capture.put_32(roundi(clock) if replica.tick >= 0 else -1)
	if capture.put_data(jpeg) != OK:
		_stop("capture disconnected")
