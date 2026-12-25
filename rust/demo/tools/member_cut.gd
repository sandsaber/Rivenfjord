extends "res://tools/hybrid_room_lab.gd"
## Compare the same stepped arch in a dense room and one expanded wall.
const Piece = preload("res://tools/inertia_body.gd")
const TRIALS := ["blocked","oblique","voronoi"]
const CUTS := [[0,1],[0,2],[0,3],
	[1,-7,0,16,7,12,19],[1,-6,12,16,6,16,19],[1,-4,16,16,4,20,19],
	[1,-16,10,16,16,20,19]]
const CONTOUR := [[-7,0],[7,0],[7,12],[6,12],[6,16],[4,16],[4,20],
	[-4,20],[-4,16],[-6,16],[-6,12],[-7,12]]
const DENSITY := 1600.
var fragments: Array = []
var arch: PackedInt32Array


func _apply(room: RivenHybridRoom, index: int) -> PackedInt64Array:
	var row := room.change(index,PackedInt32Array(CUTS[index]))
	if row.size()!=12 or not room.accept(row[0]):
		_check(false,"Missing stage or stale publication")
		return PackedInt64Array()
	return row


func _restore_room(mode: int, bytes: PackedByteArray) -> RivenHybridRoom:
	var restored := asset.instance(mode)
	var commands: Array = bytes_to_var(bytes)
	for i in commands.size():
		var row := restored.change(i,PackedInt32Array(commands[i]))
		_check(row.size()==12 and restored.accept(row[0]),"Replay rejected")
	return restored


func _graphs() -> void:
	var dense := asset.instance(1)
	var local := asset.instance(2)
	for i in CUTS.size():
		var a := _apply(dense,i)
		var b := _apply(local,i)
		if a.is_empty() or b.is_empty():
			return
		_check(a.slice(3,6)==b.slice(3,6) and a.slice(8)==b.slice(8),"Different support outcome")
		_check(local.partition()==dense.partition() and local.member_boxes(0)==dense.member_boxes(0),
			"Different partition or contact boxes")
		report.audit.append([i,b[3],b[4],b[5],b[8],a[6],b[6],b[7]])
		if i==5:
			arch = dense.partition().slice(0,1920)
			var bytes := var_to_bytes(CUTS.slice(0,6))
			var restored := _restore_room(2,bytes)
			_check(restored.partition()==dense.partition(),"Missing restored arch")
			local = restored
			_check(b[3]==19704 and b[8]==72 and not (b[5]&16),"Lost the upper floor too early")
		if i==6:
			_check(b[8]==0 and (b[5]&16)!=0,"Upper floor still held")
	for k in 7:
		var times := [0,0]
		for mode in [1,2] if k%2==0 else [2,1]:
			var room := asset.instance(mode)
			var start := Time.get_ticks_usec()
			for i in CUTS.size():
				_apply(room,i)
			times[mode-1] = Time.get_ticks_usec()-start
		if k>0:
			report.groups.append(times)


func _drain(v: RivenVolume) -> void:
	while v.tiles_left()>0:
		v.take_tiles(64)


func _split(volume: RivenVolume, seed_value: int) -> Array:
	var polygon := PackedVector3Array()
	for p in CONTOUR:
		polygon.append(Vector3(p[0],p[1],17.5)*Bake.PITCH)
	if not volume.rebuild_slice(polygon,.1875,7,false,-1,8,1,[],seed_value) or volume.poll()!=1:
		_check(false,"Profile rejected "+volume.error_message())
		return []
	var parts := volume.take_fragments()
	_drain(volume)
	for part in parts:
		_drain(part)
	return parts


func _coverage() -> bool:
	# Expand the exact fragment boxes back into the front member's ZXY order.
	var seen := PackedByteArray()
	seen.resize(arch.size())
	for part: RivenVolume in fragments:
		var props := part.cut_boxes(128,0.)
		if props.is_empty():
			return false
		for box: AABB in props.boxes:
			var lo := Vector3i((box.position/Bake.PITCH).round())
			var hi := Vector3i((box.end/Bake.PITCH).round())
			for z in range(lo.z,hi.z):
				for x in range(lo.x,hi.x):
					for y in range(lo.y,hi.y):
						if z<16 or z>=19 or x< -16 or x>=16 or y<0 or y>=20:
							return false
						var k := ((z-16)*32+x+16)*20+y
						if seen[k] or arch[k]!=0:
							return false
						seen[k] = 1
	return seen.count(1)==arch.count(0)


func _moments(seed_value: int) -> bool:
	var original := bake.grid.mass_frame(2,DENSITY,false)
	var v := bake.grid.fork_edit()
	var start := Time.get_ticks_usec()
	fragments = _split(v,seed_value)
	report.split_us = Time.get_ticks_usec()-start
	if fragments.is_empty() or v.solid_count()!=19704:
		push_error("Unexpected arch volume %d" % v.solid_count())
		return false
	var fresh := bake.grid.fork_delta(v.delta())
	if not fresh or fresh.delta()!=v.delta():
		return false
	if not _coverage() or not bake.open(bake.payload):
		return false
	var repeat := bake.grid.fork_edit()
	var again := _split(repeat,seed_value)
	if again.size()!=fragments.size() or v.delta()!=repeat.delta():
		return false
	var first := Vector3.ZERO
	var mass := 0.
	var tensor := Basis(Vector3.ZERO,Vector3.ZERO,Vector3.ZERO)
	var sizes := []
	var digests := []
	var all := [v]+fragments
	for i in all.size():
		var part: RivenVolume = all[i]
		var frame := part.mass_frame(2,DENSITY,true)
		var restored := bake.grid.fork_delta(part.delta())
		if not restored or frame.is_empty():
			return false
		var check := restored.mass_frame(2,DENSITY,false)
		if check.is_empty() or check.tensor!=frame.tensor or check.center!=frame.center or check.mass_kg!=frame.mass_kg:
			return false
		if i:
			if again[i-1].delta()!=part.delta():
				return false
			sizes.append(part.solid_count())
			digests.append(part.delta_base64().sha256_text())
		var r: Vector3 = frame.center-original.center
		first += r*frame.mass_kg
		mass += frame.mass_kg
		for j in 3:
			var column: Vector3 = frame.tensor[j]+frame.mass_kg*(Basis.IDENTITY[j]*r.length_squared()-r*r[j])
			tensor[j] += column
	var error := 0.
	var norm := 0.
	for j in 3:
		error += (tensor[j]-original.tensor[j]).length_squared()
		norm += original.tensor[j].length_squared()
	report.moments = [mass,first.length()/mass,sqrt(error/norm)]
	report.pieces = sizes
	report.fragments = digests
	report.parent = v.delta_base64().sha256_text()
	return absf(mass-original.mass_kg)<.01 and first.length()/mass<.00001 and sqrt(error/norm)<.00001


func _scatter() -> void:
	for part: RivenVolume in fragments:
		var body := Piece.new()
		if not body.configure(part,part.mass_frame(2,DENSITY,true),Transform3D.IDENTITY,false):
			body.free()
			_check(false,"Invalid piece")
			return
		var art := Bake.Art.new()
		for box: AABB in part.cut_boxes(128,0.).boxes:
			art.box(box.get_center(),box.size,Color("be855b"))
		var view := MeshInstance3D.new()
		view.mesh = art.finish()
		view.material_override = stage.paint
		view.transform = body.model_to_body
		body.add_child(view)
		var side := 1. if body.position.x>=0 else -1.
		var speed := body.position.x*3. if report.trial=="blocked" else side*4.2
		body.linear_velocity = Vector3(speed,1.+body.position.y,2.1)
		body.angular_velocity = Vector3(1.,body.position.x*2.,.4)
		body.gravity_scale = 1.
		stage.add_child(body)


func _capture(mode: int) -> void:
	_fresh()
	var room := asset.instance(mode)
	var blocked: bool = report.trial=="blocked"
	stage.upper.collision_mask = 3
	report.debris_hit = false
	for tick in 384:
		await get_tree().physics_frame
		if tick in [24,48,72]:
			var i := tick/24-1
			_apply(room,i)
			stage.release(i+1,false)
		if tick==108:
			for i in range(3,6):
				_apply(room,i)
			stage.commit_wall(stage.replacement(room.member_boxes(0)))
			_scatter()
		if tick==156:
			report.clear = stage.path_clear(0.)
			_check((blocked or report.clear) and not stage.path_clear(1.47),"Arch clearance")
		if tick==251:
			room = _restore_room(mode,var_to_bytes(CUTS.slice(0,6)))
			report.crossed = stage.crossed
			_check(stage.crossed!=blocked and stage.stopped==blocked,"Cart sweep mismatch")
		if tick==276:
			var row := _apply(room,6)
			stage.commit_wall(stage.replacement(room.member_boxes(0)))
			_check((row[5]&16)!=0,"Release failed")
			stage.upper.freeze = false
		if tick>=160 and tick<208 and not stage.stopped:
			var hit := KinematicCollision3D.new()
			if stage.runner.test_move(stage.runner.global_transform,Vector3(0,0,-.076),hit):
				report.debris_hit = hit.get_collider() is Piece
		stage.advance(tick)
		if tick%3==0:
			await RenderingServer.frame_post_draw
			_send(2*(tick/3),get_viewport().get_texture().get_image().save_jpg_to_buffer(.94))
	_check(report.debris_hit==blocked,"Unexpected cart obstacle")
	report.drop_mm = roundi(-stage.upper.position.y*1000.)
	_check(report.drop_mm>500,"Upper floor did not move")


func _start() -> void:
	var request := await _request()
	if request.x<0 or request.x>=TRIALS.size():
		get_tree().quit(2)
		return
	report.trial = TRIALS[request.x]
	report.platform = OS.get_name()
	report.solver = get_world_3d().direct_space_state.get_class()
	report.failed = not _bake()
	if not report.failed:
		_graphs()
		_check(_moments(-1 if request.x!=2 else 731),"Mass or fragment replay failed")
		if request.y==1 and not report.failed:
			await _capture(1 if request.x==1 else 2)
	_check(twin!=null and twin.partition()==intact,"Sibling changed")
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	get_tree().quit(int(report.failed))
