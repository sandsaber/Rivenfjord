extends "res://mine/levels.gd"
## The mine authority owns motion, both cuts, the water field and contact damage.
## Only the camera and checkpoint display run locally.
const PORT := 42924
const START := 120
const END := 600
var socket := StreamPeerTCP.new()
var authority := StreamPeerTCP.new()
var actor := 0
var identity := 0
var epoch := 0
var pending_seq := 0
var last_ack := 0
var frame_tick := 0
var cut := 0
var blocks := {}
var film := false
var report := {"frames":[],"photos":[],"drops":0,"gap_us":0,"retries":0}
var badge := Label.new()


func _ready() -> void:
	_start.call_deferred()


func _open(next_epoch: int) -> bool:
	var until := Time.get_ticks_msec()+15000
	while Time.get_ticks_msec()<until:
		authority = StreamPeerTCP.new()
		if authority.connect_to_host("127.0.0.1",PORT+next_epoch-1)==OK:
			while authority.get_status()==StreamPeerTCP.STATUS_CONNECTING and Time.get_ticks_msec()<until:
				authority.poll()
				await get_tree().process_frame
			if authority.get_status()==StreamPeerTCP.STATUS_CONNECTED:
				authority.set_no_delay(true)
				for value in [actor,identity,epoch,frame_tick,pending_seq]:
					authority.put_u32(value)
				return true
		await get_tree().create_timer(.08).timeout
	return false


func _read_packet() -> PackedByteArray:
	var until := Time.get_ticks_msec()+90000
	var size := 0
	while Time.get_ticks_msec()<until:
		authority.poll()
		if authority.get_status()!=StreamPeerTCP.STATUS_CONNECTED:
			return PackedByteArray()
		if size==0 and authority.get_available_bytes()>=8:
			var version := authority.get_u32()
			size = authority.get_u32()
			if version!=1+report.drops or size<20 or size>2000000:
				failed = true
				return PackedByteArray()
		if size>0 and authority.get_available_bytes()>=size:
			var value := authority.get_data(size)
			if value[0]==OK:
				return value[1]
			return PackedByteArray()
		await get_tree().process_frame
	failed = true
	return PackedByteArray()


func _fragment(id: int) -> Node3D:
	var node := Node3D.new()
	add_child(node)
	var art := Art.new()
	if id<=4:
		art.box(Vector3.ZERO,Vector3(2.90,.38,.44),Color("bc7a46"))
		for x in [-1.22,1.22]:
			art.box(Vector3(x,0,0),Vector3(.1,.40,.45),Works.IRON)
	else:
		var tint := Color("92766d").lightened(.04*(id%5))
		art.box(Vector3.ZERO,Vector3.ONE*.467,tint)
		art.box(Vector3(.05,.13,.23),Vector3(.23,.05,.024),tint.darkened(.24))
	var mesh := MeshInstance3D.new()
	mesh.mesh = art.finish()
	var mat := StandardMaterial3D.new()
	mat.vertex_color_use_as_albedo = true
	mat.vertex_color_is_srgb = true
	mesh.material_override = mat
	node.add_child(mesh)
	return node


func _apply(bytes: PackedByteArray) -> bool:
	var data = JSON.parse_string(bytes.get_string_from_utf8())
	if not data is Dictionary:
		return false
	var t := int(data.tick)
	var seq := int(data.ack)
	var edits := int(data.applied)
	if t!=(START if frame_tick==0 else frame_tick+1) or (identity!=0 and int(data.world)!=identity):
		return false
	if seq<last_ack or seq>edits or edits<cut or edits>2 or data.bodies.size()!=4+12*edits:
		return false
	if report.drops==1 and epoch==1 and (seq!=1 or data.contact==null or int(data.contact.tick)!=t):
		return false
	var raw := Marshalls.base64_to_raw(data.fluid)
	if world.restore(raw)!=t/2 or world.snapshot()!=raw:
		return false
	for i in range(cut,edits):
		if not _rebuild(i):
			return false
	cut = edits
	tick = t/2
	_display()
	var id := 0
	for body in data.bodies:
		id += 1
		if body.key.id!=id or body.key.generation!=1 or body.tick!=t:
			return false
		if not blocks.has(id):
			blocks[id] = _fragment(id)
		var node: Node3D = blocks[id]
		var p: Array = body.position
		var q: Array = body.rotation
		var rotation3 := Quaternion(q[0],q[1],q[2],q[3])
		if not rotation3.is_finite() or not rotation3.is_normalized():
			return false
		node.transform = Transform3D(Basis(rotation3),Vector3(p[0],p[1],p[2]))
		if not node.position.is_finite():
			return false
		node.reset_physics_interpolation()
	if blocks.size()!=id:
		return false
	identity = int(data.world)
	epoch = 1+report.drops
	frame_tick = t
	last_ack = seq
	if pending_seq==seq:
		pending_seq = 0
	var sha := HashingContext.new()
	sha.start(HashingContext.HASH_SHA256)
	sha.update(bytes)
	report.frames.append([t,epoch,sha.finish().hex_encode(),id,seq])
	_view(t)
	return true


func _view(t: int) -> void:
	var rise := smoothstep(120.,174.,t)-smoothstep(196.,232.,t)
	var move := smoothstep(258.,368.,t)
	var wide := smoothstep(425.,575.,t)
	var target := Vector3(6.7+5.3*move-4.*wide,5.92+2.55*rise-3.10*move+3.45*wide,3.55)
	var offset := Vector3(-1.6+move*3.,1.4+wide*2.7,5.4+rise*2.4+move*3.4+wide*12.7)
	camera.position = target+offset
	camera.look_at(target)
	badge.modulate = Color("82f2db")
	badge.text = "SERVER %d    /    TICK %03d    /    %02d PIECES"%[epoch,t,blocks.size()]


func _photo(at: int) -> void:
	# Label layout and queued scene updates must reach the same draw.
	await get_tree().process_frame
	await RenderingServer.frame_post_draw
	var image := get_viewport().get_texture().get_image().save_jpg_to_buffer(.94)
	_send(2*report.photos.size(),image)
	report.photos.append(at)


func _run(restart: bool) -> bool:
	if not _setup():
		return false
	var layer := CanvasLayer.new()
	add_child(layer)
	badge.position = Vector2(26,648)
	badge.add_theme_font_size_override("font_size",25)
	badge.add_theme_color_override("font_outline_color",Color("08161f"))
	badge.add_theme_constant_override("outline_size",7)
	layer.add_child(badge)
	if not await _open(1):
		return false
	var lost := 0
	while frame_tick<END:
		var bytes := await _read_packet()
		if bytes.is_empty():
			if failed or not restart or frame_tick<=180 or epoch!=1 or report.gap_us>0:
				return false
			if lost==0:
				lost = Time.get_ticks_usec()
				report.drops = 1
				report.lost_at = frame_tick
				report.pending_at_loss = pending_seq
				badge.modulate = Color("ffbd69")
				badge.text = "LINK LOST    /    HOLDING TICK %03d"%frame_tick
				if film:
					await _photo(-1)
			if Time.get_ticks_usec()-lost>15000000:
				return false
			report.retries += 1
			await get_tree().create_timer(.12).timeout
			if not await _open(2):
				return false
			continue
		if not _apply(bytes):
			return false
		if lost!=0:
			report.gap_us = Time.get_ticks_usec()-lost
			report.joined_at = frame_tick
			lost = 0
			if film:
				await _photo(-2)
		if film and frame_tick%3==0 and frame_tick>START:
			await _photo(frame_tick)
		var cmd := 0
		if actor==1 and frame_tick in [180,360]:
			cmd = 1 if frame_tick==180 else 2
			pending_seq = cmd
		for word in [epoch,frame_tick,cmd]:
			authority.put_u32(word)
		await get_tree().physics_frame
	return last_ack==2 and pending_seq==0 and report.drops==int(restart)


func _start() -> void:
	var request := await _request()
	if request.x<0:
		return
	actor = request.x/2+1
	film = request.y==1
	var restart := request.x%2==1
	report.trial = "restart" if restart else "reference"
	report.actor = actor
	report.platform = OS.get_name()
	report.failed = not await _run(restart)
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().create_timer(.2).timeout
	get_tree().quit(int(report.failed))


func _send(index: int, data: PackedByteArray) -> void:
	socket.put_32(index)
	socket.put_u32(data.size())
	var status := socket.put_data(data)
	if status!=OK:
		push_error("Capture packet %d failed with %d" % [index,status])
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
