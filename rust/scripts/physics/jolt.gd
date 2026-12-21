extends SceneTree
## Replay the same scene file as the Rust server in a fresh headless Jolt
## world. Measure the physics-frame interval outside setup and sampling.
var bodies := {}
var terrain := {}
var colliders := 0
var finish := PhysicsMaterial.new()


func _initialize() -> void:
	_run.call_deferred()


func _vector(v: Array) -> Vector3:
	return Vector3(v[0], v[1], v[2])


func _pose(p: Array, q: Array) -> Transform3D:
	return Transform3D(Basis(Quaternion(q[0], q[1], q[2], q[3]).normalized()), _vector(p))


func _shape(node: CollisionObject3D, pose: Transform3D, shape: Shape3D) -> void:
	var owner := node.create_shape_owner(node)
	node.shape_owner_set_transform(owner, pose)
	node.shape_owner_add_shape(owner, shape)
	colliders += 1


func _ground(change: Dictionary) -> void:
	if terrain.has(change.id):
		terrain[change.id].free()
		terrain.erase(change.id)
		colliders -= 1
		# Removing support does not wake a sleeping Jolt body automatically.
		for pair in bodies.values():
			pair[0].sleeping = false
	if change.faces.is_empty():
		return
	var plane := StaticBody3D.new()
	plane.position = _vector(change.origin)
	plane.collision_layer = 1
	plane.collision_mask = 0xffffffff
	plane.physics_material_override = finish
	var mesh := ConcavePolygonShape3D.new()
	mesh.backface_collision = true
	var faces := PackedVector3Array()
	for p in change.faces:
		faces.append(_vector(p))
	mesh.set_faces(faces)
	_shape(plane, Transform3D.IDENTITY, mesh)
	root.add_child(plane)
	terrain[change.id] = plane


func _spawn(data: Dictionary) -> void:
	var body := RigidBody3D.new()
	body.transform = _pose(data.position, data.rotation)
	body.mass = data.mass
	body.center_of_mass_mode = RigidBody3D.CENTER_OF_MASS_MODE_CUSTOM
	body.center_of_mass = _vector(data.center)
	body.inertia = _vector(data.inertia)
	body.linear_damp_mode = RigidBody3D.DAMP_MODE_REPLACE
	body.angular_damp_mode = RigidBody3D.DAMP_MODE_REPLACE
	body.linear_damp = .12
	body.angular_damp = .5
	body.collision_layer = int(data.layer)
	body.collision_mask = int(data.mask)
	body.continuous_cd = data.ccd
	body.physics_material_override = finish
	for member in data.members:
		var local := _pose(member.offset, member.rotation)
		for s in member.shapes:
			if s.has("Box"):
				var box := BoxShape3D.new()
				box.size = _vector(s.Box.half) * 2.
				box.margin = .001
				_shape(body, local.translated_local(_vector(s.Box.center)), box)
			else:
				var hull := ConvexPolygonShape3D.new()
				var points := PackedVector3Array()
				for p in s.Hull:
					points.append(_vector(p))
				hull.points = points
				hull.margin = .001
				_shape(body, local, hull)
	root.add_child(body)
	body.linear_velocity = _vector(data.linear)
	body.angular_velocity = _vector(data.angular)
	body.sleeping = data.sleeping
	bodies[int(data.key.id)] = [body, data.key]


func _array(v: Vector3) -> Array:
	return [v.x, v.y, v.z]


func _states(tick: int) -> Array:
	var result := []
	for id in bodies:
		var b: RigidBody3D = bodies[id][0]
		var q := b.global_basis.get_rotation_quaternion()
		result.append({"key":bodies[id][1], "tick":tick, "position":_array(b.global_position),
			"rotation":[q.x,q.y,q.z,q.w], "linear":_array(b.linear_velocity),
			"angular":_array(b.angular_velocity), "sleeping":b.sleeping})
	return result


func _run() -> void:
	var args := OS.get_cmdline_user_args()
	var backend := root.world_3d.direct_space_state.get_class()
	if args.size() != 2 or backend != "JoltPhysicsDirectSpaceState3D" or not DisplayServer.get_name() == "headless":
		quit(2)
		return
	Engine.physics_ticks_per_second = 60
	physics_interpolation = false
	finish.friction = .6
	var scene: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(args[0]))
	var trace := {"engine":backend, "hz":60, "frames":[], "times_us":[],
		"workers":ProjectSettings.get_setting("threading/worker_pool/max_threads")}
	await physics_frame
	var index := 0
	for tick in int(scene.steps):
		while index < scene.terrain.size() and scene.terrain[index].tick == tick:
			_ground(scene.terrain[index])
			index += 1
		if tick == 0:
			for data in scene.bodies:
				_spawn(data)
			trace.frames.append(_states(0))
		var start := Time.get_ticks_usec()
		await physics_frame
		trace.times_us.append(Time.get_ticks_usec() - start)
		trace.frames.append(_states(tick + 1))
	trace.colliders = colliders
	var file := FileAccess.open(args[1], FileAccess.WRITE)
	file.store_string(JSON.stringify(trace, "", false, true))
	file.close()
	print("JOLT ",scene.name," workers=",trace.workers," steps=",trace.times_us.size()," bodies=",bodies.size()," colliders=",colliders)
	quit()
