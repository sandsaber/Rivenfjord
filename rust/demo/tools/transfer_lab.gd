extends "res://tools/mine_lab.gd"
## Match the same one- and three-outlet discharge with both buffer ranges.
const STEPS := 720
var _bytes := PackedByteArray()


func _read(mesh: RID, size: int) -> void:
	var rd := RenderingServer.get_rendering_device()
	if rd:
		var buffer := RenderingServer.multimesh_get_buffer_rd_rid(mesh)
		if buffer.is_valid():
			_bytes = rd.buffer_get_data(buffer,0,size)


# Read back only outside the measured interval. Shrinking must leave the
# invisible tail alone in active mode. A full update must overwrite it.
func _probe() -> bool:
	var h := drain.hybrid
	var expected := PackedFloat32Array()
	expected.resize(h.batch.instance_count*16)
	for count in [h.batch.instance_count,1,0,9]:
		var data := PackedFloat32Array()
		data.resize(count*16)
		for j in count:
			data[16*j+3] = 1.+count+j
			data[16*j+15] = 2.
		if h.upload.full:
			expected.fill(0.)
		for k in data.size():
			expected[k] = data[k]
		h.upload.submit(h.batch,data)
		await RenderingServer.frame_post_draw
		_bytes.clear()
		RenderingServer.call_on_render_thread(_read.bind(h.batch.get_rid(),expected.size()*4))
		await RenderingServer.frame_post_draw
		if _bytes!=expected.to_byte_array() or h.batch.visible_instance_count!=count:
			print("BUFFER CHECK failed at ",count," read ",_bytes.size())
			return false
	h.batch.visible_instance_count = 0
	return true


func _begin() -> void:
	var request := await _request()
	if request.x<0:
		return
	var film := request.y==1
	var h := drain.hybrid
	h.upload.full = request.x==0
	drain.rack.mode = "baseline"
	if not await _setup():
		get_tree().quit(1)
		return
	report.trial = "full" if h.upload.full else "active"
	report.probe = await _probe()
	report.capacity = h.batch.instance_count
	report.times = []
	report.water_us = []
	report.rows = []
	report.peak_error = 0
	_view(0)
	for i in 12:
		await get_tree().process_frame
	var initial := h.upload.written
	var writes := h.upload.writes
	var first := Engine.get_physics_frames()
	var now := Time.get_ticks_usec()
	for t in STEPS:
		_view(t)
		h.triple = t>=336
		h.sluice = t<225 or (t>=336 and t<610)
		var start := Time.get_ticks_usec()
		drain.advance(1./60.)
		report.water_us.append(Time.get_ticks_usec()-start)
		var total := drain.store+h.flying[1]
		for ml in drain.water:
			total += ml
		report.peak_error = maxi(report.peak_error,absi(total-Drain.FULL))
		var count := h.particles.size()/8
		if count!=h.batch.visible_instance_count or h.diverted!=h.returned[1]+h.flying[1]:
			drain.error = true
		report.rows.append([count,h.flying[1],h.diverted,hash(h.particles),hash(drain.water)])
		if film and t%3==0:
			await RenderingServer.frame_post_draw
			_send(2*(t/3),get_viewport().get_texture().get_image().save_jpg_to_buffer(.92))
		await get_tree().process_frame
		var end := Time.get_ticks_usec()
		report.times.append(end-now)
		now = end
	report.steps = Engine.get_physics_frames()-first
	await RenderingServer.frame_post_draw
	report.failed = drain.error
	report.bytes = h.upload.written-initial
	report.writes = h.upload.writes-writes
	report.fallbacks = h.upload.fallbacks
	report.rejected = h.rejected
	report.outlets = Array(h.outlet_ml)
	print("TRANSFER ",report.trial," probe=",report.probe," bytes=",report.bytes," fallbacks=",report.fallbacks," rejected=",report.rejected)
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	world.stop(0)


func _view(t: int) -> void:
	var a := smoothstep(0.,225.,float(t))
	var eye := Vector3(7.5,1.3,9.78).lerp(Vector3(6.45,1.95,9.38),a)
	var focus := Vector3(7,1.45,6.6)
	var b := smoothstep(225.,335.,float(t))
	eye = eye.lerp(Vector3(7.86,1.74,10.73),b)
	focus.x += .2*b
	camera.fov = lerpf(68.,86.,b)
	if t>450:
		eye = eye.lerp(Vector3(7.62,1.25,10.52),smoothstep(450.,690.,float(t)))
	player.place(drain.to_global(eye),drain.to_global(focus))
	_lighting(float(t)/60.,true)
