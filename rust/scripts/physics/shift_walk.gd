extends SceneTree
## Exercise the same ray, capsule, movement and checkpoint path as free play.


func _initialize() -> void:
	_walk.call_deferred()


func _walk() -> void:
	var profile := OS.get_environment("RV_SHIFT_PROFILE")
	if profile.is_empty() or not ProjectSettings.globalize_path("user://").begins_with(profile+"/"):
		push_error("Run this probe through shift_lab.py --walk with a disposable profile")
		quit(1)
		return
	var scene = load("res://mine/shift.tscn").instantiate()
	root.add_child(scene)
	for i in 12:
		await physics_frame
	if OS.get_environment("RV_SHIFT_PHASE")=="restore":
		if scene.saved<=300 or scene.last[1]!=108 or scene.failed:
			quit(1)
			return
		scene.manual = false
		if not await _seam(scene):
			push_error("A prepared boundary disagrees with a fresh build")
			quit(1)
			return
		print("Restored the exit save and verified both sides of a delayed cut")
		quit()
		return
	scene.aim.y = 90
	scene.action = true
	for i in 28:
		await physics_frame
	scene.touch_move = Vector2(0,-1)
	for i in 48:
		await physics_frame
	if scene.player.position.z>8.6:
		push_error("Low strike left a sill")
		quit(1)
		return
	scene.touch_move = Vector2.ZERO
	scene.action = true
	for i in 30:
		await physics_frame
	scene.touch_move = Vector2(0,1)
	for i in 80:
		await physics_frame
	scene.touch_move = Vector2.ZERO
	scene.aim.x = PI/.003
	scene.aim.y = -10
	scene.action = true
	for i in 26:
		await physics_frame
	scene.touch_move = Vector2(0,-1)
	for i in 600:
		if i==345:
			if absf(scene.player.position.z-35.12)>.1:
				push_error("Expected a parked cart to block the track")
				quit(1)
				return
			scene.touch_move = Vector2(1,0)
		if i==363:
			scene.touch_move = Vector2(0,-1)
		await physics_frame
	if scene.failed or scene.player.position.z<50. or scene.evicted!=12 or scene.saved!=300:
		push_error("Could not reach the lower end of the track")
		quit(1)
		return
	print("Walked past both parked carts and evicted twelve chunks")
	scene.notification(Node.NOTIFICATION_WM_CLOSE_REQUEST)


func _seam(scene) -> bool:
	# Leave the next two pages detached. Change only the halo of page 4.
	if not scene._sync(0,false):
		return false
	for i in 120:
		if not scene._sync(1,false):
			return false
		if scene.staged.has(4) and scene.staged.has(5):
			break
		await physics_frame
	if scene.staged.size()!=2 or scene.mine.dig(Vector3i(6,1,31),Vector3i(7,7,33))!=-1:
		return false
	if scene.mine.dig(Vector3i(6,1,31),Vector3i(7,7,32))!=6:
		return false
	var hits: int = scene.hits
	var rejected: int = scene.rejected
	if not scene._sync(16,false) or scene.hits!=hits+1 or scene.rejected!=rejected+1:
		return false
	var ref := RivenMineStream.new()
	if ref.restore(scene.mine.snapshot())!=scene.clock:
		return false
	ref.focus(16,false)
	for id in [2,4,5]:
		var body: StaticBody3D = scene.pages[id].get_child(0)
		var cells := VoxelBuffer.new()
		cells.create(18,18,18)
		var bytes := ref.page(id)
		if not cells.set_channel_from_byte_array(scene.COLOR,bytes):
			return false
		if body.get_meta("cells").get_channel_as_byte_array(scene.COLOR)!=bytes:
			return false
		var pair: Dictionary = scene.mesher.build_mesh_with_collision(cells)
		if body.get_child(0).mesh.surface_get_arrays(0)!=pair.mesh.surface_get_arrays(0):
			return false
		if body.get_child(1).shape.get_faces()!=pair.shape.get_faces():
			return false
	return true
