extends "res://tools/wet_deck_lab.gd"
## Save a field at 126. Six input records carry it to the last completed
## integration. The host owns the poses at that same boundary.
const RUNS := ["continuous", "interrupt", "resume", "lost_velocity", "viewer"]
const ANCHOR := 126
const STOP := 132
const JOIN := 241
const PATH := "user://wet-pine-46.bin"
const STRIDE := 19
const BLOCK := 512
var checkpoint := PackedByteArray()
var journal: Array = []
var previous := PackedByteArray()


func _digest(data: PackedByteArray) -> PackedByteArray:
	var sha := HashingContext.new()
	sha.start(HashingContext.HASH_SHA256)
	if not data.is_empty():
		sha.update(data)
	return sha.finish()


func _bodies() -> PackedFloat32Array:
	var result := PackedFloat32Array()
	for b in pieces:
		var t := b.global_transform
		for v: Vector3 in [t.basis.x,t.basis.y,t.basis.z,t.origin,b.linear_velocity,b.angular_velocity]:
			result.append(v.x)
			result.append(v.y)
			result.append(v.z)
		result.append(b.mass)
	return result


func _contacts() -> PackedFloat32Array:
	var result := PackedFloat32Array()
	for shape in mound:
		result.append(0. if shape.disabled else shape.shape.size.y)
	return result


func _vec(p: PackedFloat32Array, i: int) -> Vector3:
	return Vector3(p[i],p[i+1],p[i+2])


func _install(p: PackedFloat32Array, bed: PackedFloat32Array, spectator: bool) -> bool:
	if p.size()!=12*STRIDE or bed.size()!=64:
		return false
	for i in 12:
		var k := i*STRIDE
		var b := pieces[i]
		var basis := Basis(_vec(p,k),_vec(p,k+3),_vec(p,k+6))
		if p[k+18]!=72. or not basis.is_finite() or absf(basis.determinant()-1.)>.001:
			return false
		b.mass = p[k+18]
		b.global_transform = Transform3D(basis,_vec(p,k+9))
		b.freeze = spectator
		b.linear_velocity = _vec(p,k+12)
		b.angular_velocity = _vec(p,k+15)
		b.reset_physics_interpolation()
	for i in 64:
		var c := mound[i]
		c.disabled = bed[i]==0.
		if not c.disabled:
			c.shape.size.y = bed[i]
			c.position.y = bed[i]*.5
	return true


func _stage_save(d: RivenWetDeck) -> bool:
	var full := d.save_field()
	if full.is_empty() or checkpoint.is_empty() or journal.size()!=STOP-ANCHOR:
		return false
	var body := _bodies()
	var bed := _contacts()
	report.field_bytes = full.size()
	var direct := var_to_bytes([1,STOP,full,body,bed])
	report.full_bytes = direct.compress(FileAccess.COMPRESSION_DEFLATE).size()+32
	report.anchor_bytes = checkpoint.size()
	report.log_bytes = var_to_bytes(journal).compress(FileAccess.COMPRESSION_DEFLATE).size()
	var start := Time.get_ticks_usec()
	var data := var_to_bytes([1,STOP,checkpoint,journal,_digest(full),body,bed])
	var raw := data.compress(FileAccess.COMPRESSION_DEFLATE)
	var file := FileAccess.open(PATH+".tmp",FileAccess.WRITE)
	if not file:
		return false
	file.store_buffer(_digest(raw))
	file.store_buffer(raw)
	file.flush()
	var ok := file.get_error()==OK
	file.close()
	if not ok or DirAccess.rename_absolute(PATH+".tmp",PATH)!=OK:
		return false
	report.publish_us = Time.get_ticks_usec()-start
	# Simulate a torn next generation. Only the published path may load.
	file = FileAccess.open(PATH+".tmp",FileAccess.WRITE)
	if not file:
		return false
	file.store_buffer(raw.slice(0,77))
	file.close()
	report.save_bytes = raw.size()+32
	report.saved = _digest(data).hex_encode()
	return true


func _resume(d: RivenWetDeck, fault: bool) -> bool:
	var start := Time.get_ticks_usec()
	var file := FileAccess.open(PATH,FileAccess.READ)
	if not file or file.get_length()<=32 or file.get_length()>524288:
		return false
	var tag := file.get_buffer(32)
	var raw := file.get_buffer(file.get_length()-32)
	file.close()
	if _digest(raw)!=tag:
		return false
	var data := raw.decompress_dynamic(1048576,FileAccess.COMPRESSION_DEFLATE)
	var saved = bytes_to_var(data)
	if not saved is Array or saved.size()!=7 or saved[0]!=1 or saved[1]!=STOP:
		return false
	report.saved = _digest(data).hex_encode()
	if d.load_field(saved[2])!=ANCHOR or saved[3].size()!=STOP-ANCHOR:
		return false
	var replay := Time.get_ticks_usec()
	for i in STOP-ANCHOR:
		var row := d.step(saved[3][i])
		if row.size()!=27 or row[0]!=ANCHOR+i+1 or row[1]!=122:
			return false
	report.replay_us = Time.get_ticks_usec()-replay
	if _digest(d.save_field())!=saved[4] or not _install(saved[5],saved[6],false):
		return false
	if fault:
		pieces[0].linear_velocity = Vector3.ZERO
	report.restore_us = Time.get_ticks_usec()-start
	return true


func _capture_frame(t: int, first: int) -> void:
	if OS.get_name()=="macOS":
		RenderingServer.force_draw(false,1./60.)
	else:
		await RenderingServer.frame_post_draw
	_send(2*((t-first)/3),get_viewport().get_texture().get_image().save_jpg_to_buffer(.94))


# A fresh subscriber gets the whole projection. Later packets replace
# only changed 512-byte ranges. The six joint bits alone cannot encode
# moving pieces, bed cover, excavation or the water surface.
func _project(t: int, r: PackedInt64Array, d: RivenWetDeck, poses: PackedFloat32Array) -> PackedByteArray:
	# All six beams share one cut and the same release tick.
	var joints := 63 if r[1]>0 and r[1]<=t else 0
	var bypass := int(r[8]+r[9]>0)
	var view := PackedInt32Array([t,joints,bypass,r[6],r[7],r[18],r[21],r[2]]).to_byte_array()
	view.append_array(poses.to_byte_array())
	view.append_array(_contacts().to_byte_array())
	view.append_array(d.surface().to_byte_array())
	view.append_array(d.particles().to_byte_array())
	return view


func _publish(t: int, view: PackedByteArray) -> void:
	var delta := PackedInt32Array([t,0 if previous.is_empty() else t-1,view.size()]).to_byte_array()
	delta.append_array(_digest(view))
	for offset in range(0,view.size(),BLOCK):
		var block := view.slice(offset,offset+BLOCK)
		if offset>=previous.size() or previous.slice(offset,offset+BLOCK)!=block:
			delta.append_array(PackedInt32Array([offset]).to_byte_array())
			delta.append_array(block)
	previous = view
	_send(-2,delta)


func _viewer(film: bool) -> bool:
	for t in range(JOIN,STEPS+1):
		var size := socket.get_u32()
		if size<3248 or size>50000:
			return false
		var read := socket.get_data(size)
		if read[0]!=OK:
			return false
		var data: PackedByteArray = read[1]
		var header := data.slice(0,32).to_int32_array()
		var bodies := data.slice(32,944).to_float32_array()
		var bed := data.slice(944,1200).to_float32_array()
		var water := data.slice(1200,3248).to_float32_array()
		var grains := data.slice(3248).to_int32_array()
		if header[0]!=t or header[1]!=63 or header[2]!=int(t>=420) or not _install(bodies,bed,true):
			return false
		if _bodies()!=bodies or _contacts()!=bed or (header[3]+header[4])*4!=grains.size():
			return false
		stage.show_tick(t-1,water,grains,false,header[2]!=0)
		report.views.append(_digest(data).hex_encode())
		if film and (t-1)%3==0:
			await _capture_frame(t,JOIN)
		await get_tree().physics_frame
	return true


func _run(mode: int, film: bool) -> bool:
	_build(false)
	for i in 4:
		await get_tree().physics_frame
	if mode==4:
		return await _viewer(film)
	var resumed := mode==2 or mode==3
	var first := STOP+1 if resumed else 1
	var end := STOP if mode==1 else (180 if mode==3 else STEPS)
	var d := _new(false,true,0,false,false)
	if report.failed or (resumed and not _resume(d,mode==3)):
		return false
	var grains := d.particles()
	stage.show_tick(first-1,d.surface(),grains,false,false)
	var last := Time.get_ticks_usec()
	for t in range(first,end+1):
		var begin := Time.get_ticks_usec()
		var force := Vector3.ZERO
		if t>122:
			_sample()
			if mode==1 and t>ANCHOR:
				journal.append(samples.duplicate())
		var row := d.step(samples if t>122 else no_samples)
		if row.size()!=27 or row[0]!=t:
			return false
		if t>122:
			force = _push(d.forces())
		if row[1]==t:
			_release(row[5])
		if t>=122 and (row[12]+row[14]>0 or t==420):
			grains = d.particles()
			_bed(d.bed())
		var poses := _bodies()
		if mode==2 and t>=JOIN:
			_publish(t,_project(t,row,d,poses))
		elif mode==0 and t>=JOIN:
			report.views.append(_digest(_project(t,row,d,poses)).hex_encode())
		stage.show_tick(t-1,d.surface(),grains,false,t>=420)
		var mean := Vector3.ZERO
		for piece in pieces:
			mean += piece.position/12.
		var owner := Time.get_ticks_usec()-begin
		if film and (t-1)%3==0:
			await _capture_frame(t,first)
		await get_tree().physics_frame
		var now := Time.get_ticks_usec()
		report.live.append([Array(row),roundi(mean.x*1000),roundi(mean.y*1000),
			roundi(force.x),roundi(force.y),owner,now-last])
		last = now
		if t>=122:
			var field := d.save_field()
			if field.is_empty():
				return false
			if mode==1 and t==ANCHOR:
				checkpoint = field
			report.checks.append([t,_digest(field).hex_encode(),_digest(samples.to_byte_array()).hex_encode(),
				_digest(d.forces().to_byte_array()).hex_encode(),_digest(_bodies().to_byte_array()).hex_encode(),
				_digest(_contacts().to_byte_array()).hex_encode()])
	if mode==1:
		report.staged = _stage_save(d)
		return report.staged
	return true


func _start() -> void:
	var request := await _request()
	if request.x<0:
		return
	Engine.max_physics_steps_per_frame = 1
	report.trial = RUNS[request.x]
	report.platform = OS.get_name()
	report.solver = get_world_3d().direct_space_state.get_class()
	report.checks = []
	report.views = []
	var mesh := BoxMesh.new()
	mesh.size = Vector3(4.,.25,.25)
	pack = FileAccess.get_file_as_string("res://mine/timber.json")
	if not source.prepare(mesh,Vector3.ONE,.125,0,false,false) or source.poll()!=1:
		report.failed = true
	else:
		report.failed = not await _run(request.x,request.y==1)
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	if request.x==1 and not report.failed:
		while socket.get_status()==StreamPeerTCP.STATUS_CONNECTED:
			socket.poll()
			OS.delay_msec(10)
	await get_tree().process_frame
	get_tree().quit(int(report.failed))
