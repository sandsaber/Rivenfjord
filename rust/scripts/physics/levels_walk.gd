extends SceneTree
## Use a temporary profile so the walk cannot overwrite a player's mine.


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	var profile := OS.get_environment("RV_SHIFT_PROFILE")
	if profile.is_empty() or not ProjectSettings.globalize_path("user://").begins_with(profile+"/"):
		quit(1)
		return
	var scene = load("res://mine/levels.tscn").instantiate()
	root.add_child(scene)
	for i in 8:
		await physics_frame
	if OS.get_environment("RV_SHIFT_PHASE")=="restore":
		if scene.state[10]!=6 or scene.state[11]!=6 or scene.state[4]<=0:
			quit(1)
			return
		for i in 3:
			var key := InputEventKey.new()
			key.physical_keycode = KEY_1+i
			key.pressed = true
			scene._input(key)
			for j in 15:
				await physics_frame
			if absf(scene.player.position.y-scene._height(i)-.9)>.06:
				quit(1)
				return
		print("Restored both openings and landed on three separate floors")
		quit()
		return
	for i in 2:
		var centre := Vector3(3.75 if i==0 else 12.25,scene._height(i),4.3)
		var click := InputEventMouseButton.new()
		click.button_index = MOUSE_BUTTON_LEFT
		click.pressed = true
		click.position = scene.camera.unproject_position(centre)
		for j in 2:
			scene._input(click)
			for k in 6:
				await physics_frame
			print("Deck ",i," hit ",j," openings ",scene.state[10+i])
			if scene.state[10+i]!=6*j:
				quit(1)
				return
	scene.notification(Node.NOTIFICATION_WM_CLOSE_REQUEST)
