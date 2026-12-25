extends SceneTree
## Use a disposable user directory. Exercise the playable scene, including its save path.
const Scene = preload("res://mine/cave.tscn")


func _initialize() -> void:
	_run.call_deferred()


func _key(scene: Node3D, key: Key) -> void:
	var event := InputEventKey.new()
	event.pressed = true
	event.keycode = key
	scene._input(event)


func _run() -> void:
	var profile := OS.get_environment("RV_CAVE_PROFILE")
	if profile.is_empty() or not ProjectSettings.globalize_path("user://").begins_with(profile+"/"):
		push_error("Use a disposable cave profile")
		quit(1)
		return
	var scene := Scene.instantiate()
	root.add_child(scene)
	await physics_frame
	_key(scene,KEY_SPACE)
	for i in 12:
		await physics_frame
	if scene.world.measure(Vector3i(31,8,2),Vector3i(33,15,6))[0]<=0:
		quit(1)
		return
	_key(scene,KEY_B)
	_key(scene,KEY_F5)
	var saved: PackedByteArray = scene.world.snapshot()
	scene.free()
	scene = Scene.instantiate()
	root.add_child(scene)
	if scene.world.snapshot()!=saved or scene.world.region(Vector3i(31,14,2))!=-1:
		quit(1)
		return
	if not scene._focus(37.) or scene.pages.has(1) or scene.pages.has(2):
		quit(1)
		return
	_key(scene,KEY_SPACE)
	if scene.world.snapshot()!=saved or not scene._focus(16.):
		quit(1)
		return
	_key(scene,KEY_SPACE)
	if scene.world.region(Vector3i(31,14,2))<0:
		quit(1)
		return
	print("RIFT PLAY PASS")
	quit()
