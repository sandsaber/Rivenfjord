extends "res://tools/castle_motion_check.gd"
## Freeze the input to both standalone replays at each group's actual
## activation. The original host remains free to advance during export.
var hosts := []
var sources := {}
var seen := {}


func _v(p: Vector3) -> Array:
	return [p.x, p.y, p.z]


func _q(pose: Transform3D) -> Array:
	var q := pose.basis.get_rotation_quaternion()
	return [q.x, q.y, q.z, q.w]


func _key(id: int) -> Dictionary:
	return {"id":id, "generation":1}


func _member(body, host: RigidBody3D) -> Dictionary:
	var id := district._graph.ids.find(body.source_id) + 1
	_check(id > 0 and not sources.has(id), "Expected one released member per source")
	sources[id] = body.source_id
	var pose: Transform3D = host.global_transform.affine_inverse() * body.global_transform
	var shapes := []
	for owner in body.get_shape_owners():
		var local: Transform3D = body.shape_owner_get_transform(owner)
		for index in body.shape_owner_get_shape_count(owner):
			var shape: Shape3D = body.shape_owner_get_shape(owner, index)
			if shape is BoxShape3D:
				_check(local.basis.is_equal_approx(Basis.IDENTITY), "Rotated member box")
				shapes.append({"Box":{"center":_v(local.origin), "half":_v(shape.size * .5)}})
			elif shape is ConvexPolygonShape3D:
				var points := []
				for point in shape.points:
					points.append(_v(local * point))
				shapes.append({"Hull":points})
			else:
				_check(false, "Unknown dynamic shape")
	_check(not shapes.is_empty(), "Missing member geometry")
	return {"key":_key(id), "material":district.debris.substrates[body.source_id],
		"samples":body.volume.solid_count(), "pitch":body.volume.actual_pitch(), "offset":_v(pose.origin), "rotation":_q(pose), "shapes":shapes}


func _capture() -> void:
	for body in district.debris.members():
		if seen.has(body.source_id):
			continue
		var host := district.debris.physical_body(body)
		var members := []
		for part in district.debris.members():
			if district.debris.physical_body(part) == host:
				members.append(_member(part, host))
				seen[part.source_id] = true
		var pose := host.global_transform
		hosts.append({"key":members[0].key, "activation_tick":0,
			"position":_v(pose.origin), "rotation":_q(pose), "center":_v(host.center_of_mass),
			"linear":_v(host.linear_velocity), "angular":_v(host.angular_velocity),
			"mass":host.mass, "inertia":_v(host.inertia), "members":members,
			"layer":host.collision_layer, "mask":host.collision_mask, "ccd":host.continuous_cd,
			"sleeping":host.sleeping})


func _static_faces(node: Node, out: Array) -> void:
	if node is StaticBody3D and node.collision_layer:
		for owner in node.get_shape_owners():
			if node.is_shape_owner_disabled(owner):
				continue
			var pose: Transform3D = node.global_transform * node.shape_owner_get_transform(owner)
			for index in node.shape_owner_get_shape_count(owner):
				var shape = node.shape_owner_get_shape(owner, index)
				if not shape is ConcavePolygonShape3D:
					_check(false, "Unknown static shape")
					continue
				var points := []
				var vertices: PackedVector3Array = shape.get_faces()
				for i in range(0, vertices.size(), 3):
					var a: Vector3 = pose * vertices[i]
					# Keep the entire castle, bridge and surrounding ground.
					if a.x < -125 or a.x > -20 or a.z < -90 or a.z > -22:
						continue
					for j in 3:
						points.append(_v(pose * vertices[i+j]))
				if not points.is_empty():
					out.append({"id":out.size()+1,"revision":1,"tick":0,"origin":[0,0,0],"faces":points})
	for child in node.get_children():
		_static_faces(child, out)


func _run() -> void:
	var args := OS.get_cmdline_user_args()
	if args.size() != 2 or not args[0].is_absolute_path():
		quit(2)
		return
	var cases := {"bridge":["Pier1","Pier2"], "single":["RavenBase"], "six":SUPPORTS, "ten":Bench.SUPPORTS, "restart":Bench.SUPPORTS}
	var name := args[1]
	if not cases.has(name):
		quit(2)
		return
	_setup(false)
	if not await _wait_ready():
		quit(1)
		return
	district.changed.connect(_capture)
	for id in cases[name]:
		_check(district.break_support(id), "Cut rejected: " + id)
	_check(await _wait_ready(), "Handoff failed")
	var statics := []
	# The restart server generates its own wider Fjord collision grid.
	if name != "restart":
		_static_faces(terrain, statics)
	_static_faces(district, statics)
	var saved := district.snapshot()
	_check(not saved.is_empty() and not hosts.is_empty() and not statics.is_empty(), "Incomplete scene")
	_check(saved.get("bodies", []).size() == sources.size(), "Lost a source")
	var path := args[0].path_join(name)
	if _errors.is_empty():
		var file := FileAccess.open(path + ".json", FileAccess.WRITE)
		file.store_string(JSON.stringify({"name":name, "steps":360, "bodies":hosts, "terrain":statics}, "", true, true))
		file.close()
		var scene := FileAccess.open(path + ".visual.json", FileAccess.WRITE)
		scene.store_string(JSON.stringify({"sources":sources,"save":saved}))
		scene.close()
		print("EXPORT ", name, " bodies=", hosts.size(), " members=", sources.size(), " statics=", statics.size())
	for error in _errors:
		printerr("EXPORT FAIL ", error)
	district.queue_free()
	terrain.queue_free()
	await process_frame
	quit(int(not _errors.is_empty()))
