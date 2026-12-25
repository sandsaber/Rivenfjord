extends "res://mine/cave.gd"
## Only the server steps Jolt and the water graph. Each rejoin starts with a full view.
const PORT := 42924
const END := 360
var socket := StreamPeerTCP.new()
var authority := StreamPeerTCP.new()
var actor := 0
var identity := 0
var epoch := 0
var pending := 0
var cursor := 0
var last_ack := 0
var cut := -1
var blocks := {}
var film := false
var restart := false
var report := {"frames":[],"photos":[],"gaps":[],"attempts":0}


func _ready() -> void:
	_start.call_deferred()


func _packet(version: int) -> PackedByteArray:
	var until := Time.get_ticks_msec()+90000
	var size := 0
	while Time.get_ticks_msec()<until:
		authority.poll()
		if authority.get_status()!=StreamPeerTCP.STATUS_CONNECTED:
			return PackedByteArray()
		if size==0 and authority.get_available_bytes()>=8:
			if authority.get_u32()!=version:
				return PackedByteArray()
			size = authority.get_u32()
			if size<20 or size>2000000:
				return PackedByteArray()
		if size>0 and authority.get_available_bytes()>=size:
			var value := authority.get_data(size)
			if value[0]==OK:
				return value[1]
			return PackedByteArray()
		await get_tree().process_frame
	return PackedByteArray()


func _connect_peer(version: int) -> PackedByteArray:
	var port := PORT+version-1
	if epoch==0 and actor==3:
		port = PORT+3
	elif actor==1 and version==2:
		port = PORT+4
	var until := Time.get_ticks_msec()+90000
	while Time.get_ticks_msec()<until:
		report.attempts += 1
		authority = StreamPeerTCP.new()
		if authority.connect_to_host("127.0.0.1",port)==OK:
			while authority.get_status()==StreamPeerTCP.STATUS_CONNECTING and Time.get_ticks_msec()<until:
				authority.poll()
				await get_tree().process_frame
			if authority.get_status()==StreamPeerTCP.STATUS_CONNECTED:
				authority.set_no_delay(true)
				for value in [actor,identity,epoch,cursor,pending]:
					authority.put_u32(value)
				var packet := await _packet(version)
				if not packet.is_empty():
					return packet
		await get_tree().create_timer(.12).timeout
	return PackedByteArray()


func _fragment(id: int) -> Node3D:
	var art := Art.new()
	if id<=4:
		art.box(Vector3.ZERO,Vector3(2.64,.34,.4),Color("c58546"))
		for x in [-1.12,1.12]:
			art.box(Vector3(x,0,0),Vector3(.1,.36,.41),Works.IRON)
	else:
		var tint := Color("926e5a").lightened(.05*(id%5))
		art.box(Vector3.ZERO,Vector3.ONE*.41,tint)
		art.box(Vector3(.04,.08,.203),Vector3(.22,.053,.015),Color("e9ab4e"))
	var node := MeshInstance3D.new()
	node.mesh = art.finish()
	var mat := ShaderMaterial.new()
	mat.shader = preload("res://tools/journal_wall.gdshader")
	node.material_override = mat
	add_child(node)
	return node


func _active(data: Dictionary, t: int, edits: int) -> bool:
	var raw := Marshalls.base64_to_raw(data.fluid)
	if world.restore(raw)!=t/2 or world.snapshot()!=raw:
		return false
	var path := world.region(Vector3i(31,16,5))==world.region(Vector3i(31,3,5))
	if path!=data.path or not _focus(16.):
		return false
	if edits!=cut:
		for id in [1,2]:
			if not _rebuild(id):
				return false
	cut = edits
	var count := 0
	for body in data.bodies:
		count += 1
		if body.key.id!=count or body.key.generation!=1 or body.tick!=t:
			return false
		if not blocks.has(count):
			blocks[count] = _fragment(count)
		var node: Node3D = blocks[count]
		var p: Array = body.position
		var q: Array = body.rotation
		var orientation := Quaternion(q[0],q[1],q[2],q[3])
		if not orientation.is_finite() or not orientation.is_normalized():
			return false
		node.transform = Transform3D(Basis(orientation),Vector3(p[0],p[1],p[2]))
		if not node.position.is_finite():
			return false
		node.reset_physics_interpolation()
	if blocks.size()!=count or count!=4+8*int(edits>=1)+8*int(edits>=3):
		return false
	_display()
	var high := smoothstep(0.,42.,t)-smoothstep(51.,109.,t)
	high += smoothstep(175.,202.,t)-smoothstep(267.,325.,t)
	var wide := smoothstep(320.,360.,t)
	var target := Vector3(16.,1.9+5.*high+3.1*wide,2.)
	camera.position = target+Vector3(sin(.037*t)*.95,1.04,5.6+3.6*high+8.5*wide)
	camera.look_at(target)
	return true


func _apply(bytes: PackedByteArray, version: int) -> bool:
	var data = JSON.parse_string(bytes.get_string_from_utf8())
	if not data is Dictionary:
		return false
	var t := int(data.tick)
	var seq := int(data.ack)
	var edits: int = data.journal.accepted.size()
	var expected := cursor+1
	if epoch==0:
		expected = 156 if actor==3 else 0
	elif version!=epoch and actor==1 and version==2:
		expected += 12
	if t!=expected or (identity!=0 and int(data.journal.world)!=identity) or seq<last_ack or seq>edits:
		return false
	if pending!=0 and version!=epoch and seq!=pending:
		return false
	tick = t/2
	if data.get("away",false):
		if data.has("bodies") or data.has("fluid") or not _focus(36.8):
			return false
		for node in blocks.values():
			node.free()
		blocks.clear()
		cut = -1
		_display(.3)
		if pages.has(1) or pages.has(2):
			return false
	elif not _active(data,t,edits):
		return false
	cursor = t
	last_ack = seq
	identity = int(data.journal.world)
	epoch = version
	if pending==seq:
		pending = 0
	var digest := HashingContext.new()
	digest.start(HashingContext.HASH_SHA256)
	digest.update(bytes)
	report.frames.append([t,epoch,digest.finish().hex_encode(),blocks.size(),seq,pages.size()])
	hud.text = "SERVER %d    /    TICK %03d    /    %02d PIECES"%[epoch,t,blocks.size()]
	hud.modulate = Color("82f2db")
	return true


func _photo(at: int) -> void:
	await get_tree().process_frame
	await RenderingServer.frame_post_draw
	_send(2*report.photos.size(),get_viewport().get_texture().get_image().save_jpg_to_buffer(.94))
	report.photos.append(at)


func _run() -> bool:
	_setup()
	liquid.shader = preload("res://tools/rift_section.gdshader")
	hud.position = Vector2(26,648)
	hud.add_theme_font_size_override("font_size",26)
	hud.add_theme_constant_override("outline_size",10)
	var version := 2 if restart and actor==3 else 1
	var packet := await _connect_peer(version)
	while not packet.is_empty():
		if not _apply(packet,version):
			return false
		if film and cursor>0 and cursor%3==0:
			await _photo(cursor)
		var cmd := 0
		if actor==1:
			cmd = [48,210,264].find(cursor)+1
			if cmd>0:
				pending = cmd
		var view := 1 if cursor==72 else (2 if cursor==155 else 0)
		for word in [epoch,cursor,cmd,view]:
			authority.put_u32(word)
		if cursor==END:
			return last_ack==3 and pending==0
		await get_tree().physics_frame
		packet = await _packet(version)
		if packet.is_empty() and restart and version<3:
			var lost := Time.get_ticks_usec()
			hud.text = "LINK LOST    /    HOLDING TICK %03d"%cursor
			hud.modulate = Color("ffbd69")
			if film:
				await _photo(-version)
			version += 1
			packet = await _connect_peer(version)
			report.gaps.append([cursor,pending,Time.get_ticks_usec()-lost])
	return false


func _start() -> void:
	var request := await _request()
	if request.x<0:
		return
	actor = request.x/2+1
	film = request.y==1
	restart = request.x%2==1
	report.trial = "restart" if restart else "reference"
	report.actor = actor
	report.platform = OS.get_name()
	report.failed = not await _run()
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
