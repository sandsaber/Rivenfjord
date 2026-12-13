extends SceneTree
## Open the editor's saved scene in a fresh game process, with a rotation
## known to affect the last bit of the source basis column lengths.


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	var scene := preload("res://addons/editor_bake/wall.tscn").instantiate()
	scene.rotation.y = 0.16
	root.add_child(scene)
	var actor := scene.get_node("Actor")
	var deadline := Time.get_ticks_msec() + 15000
	while actor.is_busy() and Time.get_ticks_msec() < deadline:
		await process_frame
	if actor.is_busy() or not actor.prepared_resource or actor.prepared_resource.resource_path != "res://grid.res" \
			or not actor.stats().prepared_resource or actor.solid_count() != 3072:
		push_error("Saved scene failed to reuse the baked grid")
		quit(1)
		return
	if not actor.stroke(0, actor.global_position, Vector3.ONE * 0.8):
		quit(1)
		return
	while actor.is_busy() and Time.get_ticks_msec() < deadline:
		await process_frame
	for i in 3:
		await physics_frame
	var ray := PhysicsRayQueryParameters3D.create(
			actor.to_global(Vector3(0, 0, 2)), actor.to_global(Vector3(0, 0, -2)), 8)
	var clear := root.world_3d.direct_space_state.intersect_ray(ray).is_empty()
	var passed: bool = clear and not actor.is_busy() and actor.solid_count() == 2584
	scene.queue_free()
	await process_frame
	if passed:
		print("BAKED SCENE PASS")
	quit(0 if passed else 1)
