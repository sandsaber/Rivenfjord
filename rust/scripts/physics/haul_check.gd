extends SceneTree
## Exercise the interactive scene, including the gate crossing and the Space toggle.
const Route = preload("res://mine/haul.tscn")


func _initialize() -> void:
	_run.call_deferred()


func _ride(intact: bool) -> bool:
	var scene = Route.instantiate()
	root.add_child(scene)
	var probe := PhysicsShapeQueryParameters3D.new()
	var lens := SphereShape3D.new()
	lens.radius = .12
	probe.shape = lens
	probe.collision_mask = 8
	for i in 602:
		await physics_frame
		if scene.tick==120 and intact:
			var event := InputEventKey.new()
			event.pressed = true
			event.keycode = KEY_SPACE
			scene._input(event)
		probe.transform = scene.camera.global_transform
		if not scene.get_world_3d().direct_space_state.intersect_shape(probe,1).is_empty():
			push_error("Camera intersects the gate at tick %d" % scene.tick)
			return false
		if scene.tick==388 and scene.camera.position.z<=scene.gate.position.z+.12:
			push_error("The gate obscures the falling span")
			return false
		if scene.tick==600:
			var finish := 33.9 if intact else 30.
			var ok: bool = scene.player.is_on_floor() and absf(scene.cart.position.z-finish)<.002
			scene.queue_free()
			await process_frame
			return ok
	return false


func _run() -> void:
	for intact in [false,true]:
		if not await _ride(intact):
			push_error("Haul Road check failed")
			quit(1)
			return
	print("Both haul routes passed the camera and arrival checks")
	quit(0)
