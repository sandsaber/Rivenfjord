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
		print("Restored the exit save and all three cuts")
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
