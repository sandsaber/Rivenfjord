extends "res://tools/journal_lab.gd"
## D1 control. Publish each pair synchronously, including the shallow cut.
const FRAMES := [0,20,48,70,115,160,180]


func _points(faces: PackedVector3Array) -> String:
	# A compact integer triangle stream, independent of vertex indexing.
	var bytes := PackedByteArray()
	for v in faces:
		var p := v.round()
		if not p.is_equal_approx(v):
			wall.failed = true
		bytes.append(int(p.x))
		bytes.append(int(p.y))
		bytes.append(int(p.z))
	return bytes.hex_encode()


func _start() -> void:
	var request := await _request()
	if request.x!=0:
		return
	_room()
	wall.reset("A",true)
	var snapshot := PackedByteArray()
	var states := []
	for frame in 200:
		var action := FRAMES.find(frame)
		if action==6:
			var restored := VoxelBuffer.new()
			restored.create(Wall.SIZE.x,Wall.SIZE.y,Wall.SIZE.z)
			if not restored.set_channel_from_byte_array(Wall.COLOR,snapshot):
				wall.failed = true
			wall.cells = restored
			wall.reload_neighbour(6)
			wall.publish(wall.build(5))
		elif action>0:
			var job := wall.edit(action)
			if not job.is_empty():
				wall.publish(job)
			if action==5:
				snapshot = wall.cells.get_channel_as_byte_array(Wall.COLOR)
		if action>=0:
			await get_tree().physics_frame
			await get_tree().physics_frame
			var count := wall.check(mini(action,5))
			states.append({"cells":wall.cells.get_channel_as_byte_array(Wall.COLOR).hex_encode(),
				"count":count,"clear":wall.clear_path(),"mesh":_points(wall.surface.mesh.get_faces()),
				"collision":_points(wall.collider.shape.get_faces())})
		_view(frame*3)
		await RenderingServer.frame_post_draw
		if request.y==1:
			_send(frame*2,get_viewport().get_texture().get_image().save_jpg_to_buffer(.92))
	_send(-1,JSON.stringify({"trial":"control","platform":OS.get_name(),"failed":wall.failed,
		"solver":get_world_3d().direct_space_state.get_class(),"states":states}).to_utf8_buffer())
	await get_tree().process_frame
	get_tree().quit(int(wall.failed))
