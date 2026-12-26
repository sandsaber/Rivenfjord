extends SceneTree
## Run headless with the built RivenVolume extension in res://bin/.
const Pool = preload("res://addons/rivenfjord/debris.gd")
const Piece = preload("res://addons/rivenfjord/debris_body.gd")
const LAYER := 8
const CENTER := Vector3(2, 0, -1)

var _pool: Pool
var _source
var _failure := ""
var _outer := StandardMaterial3D.new()
var _second := StandardMaterial3D.new()
var _inner := StandardMaterial3D.new()


func _initialize() -> void:
	_run.call_deferred()


func material_count() -> int:
	return 2


func _material(slot: int) -> Material:
	if slot < 0:
		return _inner
	return _outer if slot == 0 else _second


func _resolve(id: String) -> Dictionary:
	if id != "wall":
		return {}
	return {"volume": _source, "materials": _material, "layer": LAYER}


func _piece() -> Piece:
	for child in _pool.get_children():
		if _pool.owns(child):
			return child
	return null


func _sync() -> bool:
	for i in 300:
		await physics_frame
		if not _pool.is_busy():
			await physics_frame
			return true
	return false


func _ray(piece: Piece, x: float) -> Dictionary:
	var p := CENTER + Vector3.RIGHT * x
	var ray := PhysicsRayQueryParameters3D.create(piece.to_global(p + 2 * Vector3.BACK),
		piece.to_global(p + 2 * Vector3.FORWARD), LAYER)
	return root.world_3d.direct_space_state.intersect_ray(ray)


func _wall() -> ArrayMesh:
	var box := BoxMesh.new()
	box.size = Vector3(6, 3, 0.5)
	var arrays := box.get_mesh_arrays()
	var vertices: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
	for i in vertices.size():
		vertices[i] += CENTER
	arrays[Mesh.ARRAY_VERTEX] = vertices
	var mesh := ArrayMesh.new()
	var indices: PackedInt32Array = arrays[Mesh.ARRAY_INDEX]
	var split := indices.size() >> 1
	arrays[Mesh.ARRAY_INDEX] = indices.slice(0, split)
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	arrays[Mesh.ARRAY_INDEX] = indices.slice(split)
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh


func _check() -> String:
	if not ClassDB.class_exists("RivenVolume"):
		return "Missing RivenVolume"
	_source = ClassDB.instantiate("RivenVolume")
	if not _source.prepare(_wall(), Vector3.ONE, 0.25, 1, false, false) or _source.poll() != 1:
		return "Source preparation failed: " + _source.error_message()
	_source.set_mode(1)
	_source.invalidate_all()
	if not _source.rebuild(false, -1, 0, 0, []) or _source.poll() != 1:
		return "Source rebuild failed"
	_pool = Pool.new()
	_pool.max_bodies = 4
	_pool.lifetime = 0.0
	_pool.failed.connect(func(reason: String): _failure = reason)
	root.add_child(_pool)
	var pose := Transform3D(Basis(Vector3.UP, 0.63), Vector3(2, 6, 7))
	_pool.spawn([_source], pose, _material, LAYER, "wall")
	if not await _sync() or _pool.active_count() != 1:
		return "Whole piece did not activate"
	var piece := _piece()
	if not piece.center_of_mass.is_equal_approx(CENTER) or piece.mass <= 0 or piece.inertia.x <= 0:
		return "Wrong mass or model-space center"
	var contact := _ray(piece, -1.6)
	if not _pool.owns(contact.get("collider")) or _pool.sculpt(contact, NAN, false):
		return "Invalid ray ownership or edit validation"
	if not _pool.sculpt(contact, 0.65, false) or not await _sync():
		return "Further damage failed"
	if not _ray(piece, -1.6).is_empty() or _ray(piece, 0).is_empty():
		return "Compound collision did not preserve the cut"
	var seen := {}
	for tile: MeshInstance3D in piece.get_children():
		if tile.mesh:
			for i in tile.mesh.get_surface_count():
				seen[tile.mesh.surface_get_material(i)] = true
	if not seen.has(_outer) or not seen.has(_second) or not seen.has(_inner):
		return "Source and cut materials were not retained"

	piece.linear_velocity = Vector3(1, 2, -3)
	piece.angular_velocity = Vector3(0, 0.5, 0)
	var saved: Array = JSON.parse_string(JSON.stringify(_pool.snapshot(), "", true, true))
	if saved.size() != 1 or saved[0].source_id != "wall":
		return "Missing saved fragment"
	var broken := saved.duplicate(true)
	broken[0].pose[0] = 100
	if _pool.restore(saved + broken, _resolve) or not _pool.owns(piece):
		return "Invalid save replaced an active body"
	if not _pool.restore(saved, _resolve) or _piece() != piece:
		return "Restore did not reuse the body"
	if not piece.linear_velocity.is_equal_approx(Vector3(1, 2, -3)) \
			or not piece.angular_velocity.is_equal_approx(Vector3(0, 0.5, 0)):
		return "Restored velocity mismatch"
	if not await _sync() or not _ray(piece, -1.6).is_empty():
		return "Restored hole lost"
	if not _pool.sculpt(_ray(piece, 0), 1.75, false) or not await _sync() or _pool.active_count() != 2:
		return "Moving piece did not split in two"
	var after := _pool.snapshot()
	_pool.clear()
	if not _pool.restore(after.slice(0, 1), _resolve) or not _pool.restore(after.slice(1), _resolve, true):
		return "Batched stream-in failed"
	if _pool.active_count() != 2 or _pool.get_child_count() != 2:
		return "Unexpected body count after batched restoration"
	_pool.max_bodies = 1
	await _sync()
	if _pool.active_count() != 1 or _pool.stats().evictions != 1:
		return "Body budget was not enforced"
	_pool.clear()
	_pool.lifetime = 0.01
	_pool.spawn([_source], pose, _material, LAYER, "wall")
	for i in 8:
		await physics_frame
	if _pool.active_count() != 0 or _pool.stats().expired != 1:
		return "Lifetime did not release a body"

	# Room for a hit is made of what lies still, the lightest first.
	_pool.lifetime = 0
	_pool.max_bodies = 4
	for i in 4:
		_pool.spawn([_source], pose.translated(Vector3(0, 0, i * 4)), _material, LAYER, "wall")
	if not await _sync() or _pool.active_count() != 4:
		return "No bodies to make room of"
	var lying := _pool.members()
	for i in 4:
		lying[i].mass = 40.0 - i * 10.0
		lying[i].sleeping = i != 3
	if _pool.make_room(1) != 1 or _pool.owns(lying[2]) or _pool.active_count() != 3:
		return "Room was not made of the lightest body at rest"
	if _pool.make_room(1) != 1 or _pool.active_count() != 3:
		return "More was retired than the room asked for"
	if _pool.make_room(3, lying[0]) != 2 or not _pool.owns(lying[0]) or not _pool.owns(lying[3]):
		return "A moving body or the struck one made room"
	_pool.clear()

	# A body freed by hand leaves the pool's bookkeeping with it: the pool
	# reports it, gives its slot back and goes on spawning.
	_pool.max_bodies = 2
	_pool.lifetime = 0
	_pool.spawn([_source], pose, _material, LAYER, "wall")
	if not await _sync() or _pool.active_count() != 1:
		return "No body to free by hand"
	var freed: Array = [0]
	var count_freed := func(_id: String, reason: String) -> void:
		if reason == "freed":
			freed[0] += 1
	_pool.retired.connect(count_freed)
	var children: int = _pool.get_child_count()
	_piece().free()
	if not await _sync() or _pool.active_count() != 0 or freed[0] != 1 \
			or _pool.available_count() != 2 or _pool.get_child_count() != children - 1:
		return "A body freed by hand stayed in the pool: %s" % _pool.stats()
	_pool.retired.disconnect(count_freed)
	_pool.spawn([_source], pose, _material, LAYER, "wall")
	if not await _sync() or _pool.active_count() != 1:
		return "The pool did not go on after a body was freed by hand"
	_pool.clear()

	# A drained whole volume gets a full refresh on activation. Exercise the
	# smooth mesher and verify a moving piece accepts construction too.
	_source.set_mode(0)
	_pool.lifetime = 0
	_pool.spawn([_source], pose, _material, LAYER, "wall")
	await _sync()
	piece = _piece()
	var old_count: int = piece.volume.solid_count()
	if not _pool.sculpt(_ray(piece, 0), 0.6, true) or not await _sync() \
			or piece.volume.solid_count() <= old_count:
		return "Smooth debris did not accept new material"
	_pool.clear()

	var floor_body := StaticBody3D.new()
	var shape := BoxShape3D.new()
	shape.size = Vector3(40, 2, 40)
	var floor_collider := CollisionShape3D.new()
	floor_collider.shape = shape
	floor_body.add_child(floor_collider)
	floor_body.position.y = -1
	root.add_child(floor_body)
	_pool.spawn([_source], pose, _material, LAYER, "wall")
	await _sync()
	piece = _piece()
	for i in 240:
		await physics_frame
		if piece.sleeping:
			break
	var height := piece.to_global(piece.center_of_mass).y
	if height < 1.3 or height > 1.7 or not piece.sleeping:
		return "Expected the wall to fall, collide and sleep, center height %f" % height
	if not _pool.restore(_pool.snapshot(), _resolve) or not _piece().sleeping:
		return "Sleeping state was not preserved"
	return _failure


func _run() -> void:
	var reason := await _check()
	if not reason.is_empty():
		push_error(reason + " " + _failure)
		quit(1)
		return
	print("DEBRIS PASS ", _pool.stats())
	quit(0)
