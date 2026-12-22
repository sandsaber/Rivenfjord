extends RefCounted
## Fire the same real impact crop down three parallel lanes after a save/load.
## Lane 0 shares a source. Lane 1 changes the source. Lane 2 uses compound collision.
const Pool = preload("res://addons/rivenfjord/debris.gd")


static func run(tree: SceneTree, filtered: bool) -> Dictionary:
	var source := RivenVolume.new()
	var box := BoxMesh.new()
	box.size = Vector3.ONE * 2
	if not source.prepare(box, Vector3.ONE, .125, 1, false, false) or source.poll() != 1:
		return {}
	var cut = source.fork_edit()
	if not cut or not cut.rebuild_impact(Vector3.ZERO, Vector3.ZERO, .36, 1, false, -1, 0, 1, []) or cut.poll() != 1:
		return {}
	var parts: Array = cut.take_fragments()
	if parts.size() != 1:
		return {}
	var pool := Pool.new()
	pool.filter_chips = filtered
	tree.root.add_child(pool)
	var records := []
	for lane in 3:
		for side in [-1, 1]:
			var pose := [1,0,0, 0,1,0, 0,0,1, side * 1.5, 3.0 * lane, 0]
			records.append({"version":1, "source_id":"other" if lane == 1 and side > 0 else str(lane),
				"delta":Pool.State.encoded_delta(parts[0]), "pose":pose, "linear":[-side * 3.0, 0, 0],
				"angular":[0,0,0], "remaining":0, "paint":1, "sleeping":false,
				"impact_hull":lane != 2 or side < 0})
	var resolve := func(_id: String): return {"volume":source, "materials":func(_slot): return null, "layer":8}
	if not pool.restore(records, resolve):
		pool.free()
		return {}
	var bodies := pool.members()
	for body in bodies:
		body.gravity_scale = 0
	await tree.physics_frame
	var picked := 0
	for body in bodies:
		var p := body.to_global(body.center_of_mass)
		var ray := PhysicsRayQueryParameters3D.create(p + Vector3.BACK, p + Vector3.FORWARD, 8)
		if tree.root.world_3d.direct_space_state.intersect_ray(ray).get("collider") == body:
			picked += 1
	for tick in 46:
		await tree.physics_frame
	var crossed := []
	for lane in 3:
		crossed.append(bodies[2*lane].position.x > bodies[2*lane+1].position.x)
	var result := {"crossed":crossed, "picked":picked, "mass":bodies[0].mass,
		"hull":bodies[0]._hull, "exceptions":bodies[0].get_collision_exceptions().size()}
	pool.clear()
	result.clean = bodies.all(func(b): return b.get_collision_exceptions().is_empty())
	pool.free()
	return result
