extends "res://tools/bridge_load.gd"
## E4 meshes are frozen display objects. Only the server releases and moves them.
var link := preload("res://tools/rejoin_link.gd").new()
var role := 0
var world_id := 0
var epoch := 0
var geometry := 0
var released := -1
var targets: Array[Transform3D] = []
var replicas: Array[RigidBody3D] = []
var badge := Label.new()


func _apply_frame(bytes: PackedByteArray, expected: int) -> bool:
	var data = JSON.parse_string(bytes.get_string_from_utf8())
	if not data is Dictionary or data.tick != expected or data.world <= 0 or data.cargo_kg != CART_KG:
		return false
	if world_id and (data.world != world_id or data.geometry != geometry):
		return false
	var start := -1 if data.released == null else int(data.released)
	if (released >= 0 and released != start) or (start >= 0 and released < 0 and start != expected):
		return false
	if data.bodies.size() != (0 if start < 0 else replicas.size()):
		return false
	# Validate the complete frame before touching any visible body.
	var poses: Array[Transform3D] = []
	for i in data.bodies.size():
		var body: Dictionary = data.bodies[i]
		if body.key.id != i+1 or body.key.generation != 1 or body.tick != expected:
			return false
		var p: Array = body.position
		var q: Array = body.rotation
		var origin := Vector3(p[0], p[1], p[2])
		var rotation3 := Quaternion(q[0], q[1], q[2], q[3])
		if not origin.is_finite() or not rotation3.is_finite() or not rotation3.is_normalized():
			return false
		poses.append(Transform3D(Basis(rotation3.normalized()), origin))
	if start < 0:
		cargo.position = Vector3(data.cart_x, 29.12, -60.)
		for wheel in wheels:
			wheel.rotation.z = -(data.cart_x + 89.25) / .51
	else:
		if released < 0:
			bearing_block.free()
		for i in poses.size():
			replicas[i].global_transform = poses[i]
			replicas[i].reset_physics_interpolation()
	targets = poses
	released = start
	world_id = int(data.world)
	geometry = int(data.geometry)
	tick = expected
	epoch = report.drops + 1
	_bridge_view(tick)
	badge.modulate = Color("82f2db")
	badge.text = "JOLT   %d     /     STEP   %03d" % [epoch, tick]
	return true


func _confirm_poses(bytes: PackedByteArray) -> bool:
	var worst := 0.
	for i in targets.size():
		var body := replicas[i]
		if not body.freeze or not body.is_inside_tree() or not body.is_visible_in_tree():
			return false
		var actual := body.global_transform
		if not actual.is_finite() or not actual.basis.is_equal_approx(targets[i].basis):
			return false
		worst = maxf(worst, actual.origin.distance_to(targets[i].origin))
	var hash := HashingContext.new()
	hash.start(HashingContext.HASH_SHA256)
	hash.update(bytes)
	report.frames.append([tick, epoch, hash.finish().hex_encode(), targets.size(), worst, cargo.position.x])
	return worst < .00001


func _capture(at: int) -> void:
	await get_tree().process_frame
	if OS.get_name() == "macOS":
		RenderingServer.force_draw(false, 1./60.)
	else:
		await RenderingServer.frame_post_draw
	_send(report.photos.size()*2, get_viewport().get_texture().get_image().save_jpg_to_buffer(.94))
	report.photos.append(at)


func _listen() -> bool:
	if not await link.open(1, role, 0, 0, 0, 0):
		return false
	var lost := 0
	for expected in 300:
		var bytes := await link.read_packet(report.drops + 1)
		while bytes.is_empty():
			if link.failed or trial != "restart" or epoch != 1 or released < 0:
				return false
			if not lost:
				lost = Time.get_ticks_usec()
				report.drops += 1
				report.lost = tick
				badge.modulate = Color("ffbf68")
				badge.text = "LINK LOST     /     HOLD   %03d" % tick
				if film:
					await _capture(-1)
			if Time.get_ticks_usec() - lost > 15000000:
				return false
			report.attempts += 1
			await get_tree().create_timer(.12).timeout
			if not await link.open(2, role, world_id, epoch, tick, 0):
				return false
			bytes = await link.read_packet(2)
		if not _apply_frame(bytes, expected):
			return false
		if lost:
			report.gap_us = Time.get_ticks_usec() - lost
			report.joined = tick
			lost = 0
		if film and tick % 2 == 0:
			await _capture(tick)
		await get_tree().physics_frame
		if not _confirm_poses(bytes):
			return false
		link.acknowledge(epoch, tick)
	return true


func _run() -> void:
	if not await _bridge_connect():
		return
	var route := socket.get_u8()
	role = floori(route / 2.) + 1
	trial = "reference" if route % 2 == 0 else "restart"
	film = socket.get_u8() == 1
	report = {"platform": OS.get_name(), "version": Engine.get_version_info().string,
		"role": role, "trial": trial, "frames": [], "photos": [], "drops": 0,
		"attempts": 0, "gap_us": 0, "lost": -1, "joined": -1, "errors": []}
	add_child(link)
	if not _bridge_setup():
		get_tree().quit(2)
		return
	replicas.append_array(stones)
	replicas.append(cargo)
	for body in replicas:
		body.collision_layer = 0
		body.collision_mask = 0
	var layer := CanvasLayer.new()
	add_child(layer)
	layer.add_child(badge)
	badge.position = Vector2(26, 648)
	badge.add_theme_font_size_override("font_size", 25)
	badge.add_theme_color_override("font_outline_color", Color("08161f"))
	badge.add_theme_constant_override("outline_size", 7)
	report.failed = not await _listen()
	_send(-1, JSON.stringify(report).to_utf8_buffer())
	await get_tree().create_timer(.2).timeout
	get_tree().quit(int(report.failed))
