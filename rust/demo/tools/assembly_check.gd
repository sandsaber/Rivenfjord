extends SceneTree
## Release two adjacent sources on the same physics boundary, retaining their
## own samples, shape hits, mass properties and reversible rigid motion.
const Pool = preload("res://addons/rivenfjord/debris.gd")
const Assembly = preload("res://addons/rivenfjord/debris_assembly.gd")
const State = preload("res://addons/rivenfjord/debris_state.gd")

class Source extends Node3D:
	var layer := 8
	var material_id := 1
	var volume

	func material_for(_slot: int) -> Material:
		return null

var pool := Pool.new()
var sources := {}
var broken := false


func _initialize() -> void:
	_run.call_deferred()


func _check(ok: bool, label: String) -> void:
	if not ok:
		broken = true
		push_error(label)
	else:
		print("PASS ", label)


func _source(id: String, size: Vector3, pos: Vector3, material: int) -> Source:
	var source := Source.new()
	source.material_id = material
	root.add_child(source)
	source.position = pos
	var mesh := BoxMesh.new()
	mesh.size = size
	source.volume = ClassDB.instantiate("RivenVolume")
	_check(source.volume.prepare(mesh, Vector3.ONE, 0.125, 1, false, false) and source.volume.poll() == 1,
		"prepare " + id)
	sources[id] = source
	pool.substrates[id] = material
	return source


func _resolve(id: String) -> Dictionary:
	var source: Source = sources.get(id)
	return {} if not source else {"volume": source.volume, "materials": source.material_for, "layer": source.layer}


func _stage(id: String):
	var source: Source = sources[id]
	return pool.stage([source.volume.fork_edit()], source, id, 0)


func _wait() -> void:
	while pool.is_busy():
		await process_frame


func _run() -> void:
	create_timer(15.0).timeout.connect(func(): quit(2))
	Engine.physics_ticks_per_second = 60
	root.add_child(pool)
	pool.max_bodies = 2
	pool.structural_bias = 0.05
	var a := _source("a", Vector3(1, 2, 1), Vector3(0, 8, 0), 1)
	var b := _source("b", Vector3(2, 1, 1), Vector3(1.5, 8.5, 0), 2)
	var first = _stage("a")
	var second = _stage("b")
	if not first or not second:
		_check(false, "stage both bodies")
		quit(1)
		return
	while not first.ready() or not second.ready():
		await process_frame
	await physics_frame
	var members := [first.bodies[0], second.bodies[0]]
	_check(pool.can_publish_all([first, second]) and not pool.can_publish_all([first, first]), "validate atomic batch")
	_check(not pool.publish_all([first, second], [[members[0], members[0]]]) and pool.active_count() == 0,
		"reject invalid group without publishing")
	first.jobs[0].linear = Vector3(1, 0, 0)
	second.jobs[0].linear = Vector3(0, 0, 1)
	var expected_momentum: Vector3 = members[0].mass * first.jobs[0].linear + members[1].mass * second.jobs[0].linear
	pool.spawns_per_frame = 1
	_check(pool.prepare_groups([first, second], [members]) == 0, "prepare incrementally")
	var prepared_host := pool.physical_body(members[0]) as Assembly
	_check(prepared_host and prepared_host.freeze and prepared_host.collision_layer == 0 and not prepared_host.visible
		and not members[0].is_visible_in_tree() and pool.active_count() == 0 and pool.available_count() == 0,
		"staged host is invisible, noncolliding and still reserved")
	pool.discard_groups()
	_check(first.ready() and second.ready() and members[0].get_parent() == pool and not members[0].visible
		and members[0].global_position == a.position, "discard leaves reusable staged batches")
	_check(pool.prepare_groups([first, second], [members]) == 0, "restart compound preparation")
	prepared_host = pool.physical_body(members[0]) as Assembly
	await process_frame
	_check(pool.prepare_groups([first, second], [members]) == 1, "finish compound preparation")
	await physics_frame
	var staged_hit := root.world_3d.direct_space_state.intersect_ray(PhysicsRayQueryParameters3D.create(
		members[0].to_global(Vector3(0, 0, 3)), members[0].to_global(Vector3.ZERO), 8))
	_check(staged_hit.is_empty(), "prepared compound has no physical ray hit")
	_check(pool.publish_all([first, second], [members]), "publish connected group")
	_check(pool.members().size() == 2 and pool.available_count() == 0, "each source consumes one slot")
	var one: RigidBody3D = members[0]
	var two: RigidBody3D = members[1]
	var host := pool.physical_body(one) as Assembly
	if not host:
		quit(1)
		return
	_check(host == prepared_host, "commit activates cached host")
	_check(pool.physical_body(two) == host and pool.source_ids(host).size() == 2, "one physical host")
	_check(is_equal_approx(host.mass, one.mass + two.mass), "aggregate sample mass")
	_check((host.linear_velocity * host.mass).is_equal_approx(expected_momentum), "aggregate linear momentum")
	var center := (one.mass * one.to_global(one.center_of_mass) + two.mass * two.to_global(two.center_of_mass)) / host.mass
	_check(host.to_global(host.center_of_mass).distance_to(center) < 0.0001, "aggregate center of mass")
	var world_moment := Assembly.tensor(members, center)
	var local_moment := host.global_basis.transposed() * world_moment * host.global_basis
	_check(absf(local_moment.x.y) / host.inertia.length() < 0.0001 and absf(local_moment.x.z) / host.inertia.length() < 0.0001
		and absf(local_moment.y.z) / host.inertia.length() < 0.0001, "inertia uses principal axes")
	var offset := one.global_transform.affine_inverse() * two.global_transform
	var pose := host.global_transform
	host.linear_velocity = Vector3(0.5, 0.2, 0.1)
	host.angular_velocity = Vector3(0.2, 0.3, 0.4)
	for i in 12:
		await physics_frame
	_check(host.global_position.distance_to(pose.origin) > 0.03 and one.global_position.distance_to(a.position) > 0.03,
		"real dynamic motion follows the host")
	_check(offset.is_equal_approx(one.global_transform.affine_inverse() * two.global_transform), "source joint stays rigid")
	var saved: Array = JSON.parse_string(JSON.stringify(pool.snapshot(), "", true, true))
	_check(saved.size() == 2 and saved[0].assembly == saved[1].assembly and State.valid_record(saved[0]), "save per-source group")
	pool.clear()
	_check(pool.active_count() == 0 and pool.stats().assemblies == 0, "retire compound")
	var restored = pool.stage_restore(saved, _resolve)
	if not restored:
		_check(false, "stage compound restore")
		quit(1)
		return
	while not restored.ready():
		await process_frame
	await physics_frame
	_check(pool.publish(restored), "publish staged compound restore")
	one = pool.members()[0]
	two = pool.members()[1]
	host = pool.physical_body(one) as Assembly
	if not host:
		quit(1)
		return
	_check(pool.physical_body(two) == host and offset.is_equal_approx(one.global_transform.affine_inverse() * two.global_transform),
		"restore connected poses")
	await physics_frame
	var hit := root.world_3d.direct_space_state.intersect_ray(PhysicsRayQueryParameters3D.create(
		two.to_global(Vector3(0, 0, 3)), two.to_global(Vector3.ZERO), 8))
	_check(pool.member_at_contact(hit) == two, "ray identifies actual member")
	_check(pool.member_at_contact({"collider": host, "shape": 65535}) == null, "reject invalid shape index")
	var pose_a := one.global_transform
	var pose_b := two.global_transform
	var v_a := pool.member_velocity(one)
	var v_b := pool.member_velocity(two)
	var w := host.angular_velocity
	pool._separate(host)
	_check(one.global_transform.is_equal_approx(pose_a) and two.global_transform.is_equal_approx(pose_b), "release preserves poses")
	_check(one.linear_velocity.is_equal_approx(v_a) and two.linear_velocity.is_equal_approx(v_b)
		and one.angular_velocity.is_equal_approx(w) and two.angular_velocity.is_equal_approx(w), "release preserves rigid velocity field")
	_check(one.volume.solid_count() == a.volume.solid_count() and two.volume.solid_count() == b.volume.solid_count(), "source samples unchanged")
	pool.clear()
	_check(pool.restore(saved, _resolve), "restore for member edit")
	one = pool.members()[0]
	two = pool.members()[1]
	await physics_frame
	hit = root.world_3d.direct_space_state.intersect_ray(PhysicsRayQueryParameters3D.create(
		two.to_global(Vector3(0, 0, 3)), two.to_global(Vector3.ZERO), 8))
	_check(pool.member_at_contact(hit) == two and pool.sculpt(hit, 0.3, false), "edit a compound member by its collision shape")
	await _wait()
	_check(pool.stats().assemblies == 0 and pool.active_count() == 2, "committed edit releases rigid connection")
	_check(one.volume.solid_count() == a.volume.solid_count() and two.volume.solid_count() < b.volume.solid_count(), "only struck source edited")
	pool.clear()
	_check(pool.restore(saved, _resolve), "restore for external member removal")
	one = pool.members()[0]
	two = pool.members()[1]
	one.free()
	_check(pool.active_count() == 1 and pool.stats().assemblies == 0 and not two.freeze, "freeing one member releases the other")
	pool.clear()
	_check(pool.restore(saved, _resolve), "restore for external host removal")
	host = pool.physical_body(pool.members()[0]) as Assembly
	host.free()
	_check(pool.active_count() == 0 and pool.stats().assemblies == 0 and pool.available_count() == 2, "freeing host returns every member slot")
	_check(pool.restore(saved, _resolve), "restore for real impact")
	one = pool.members()[0]
	host = pool.physical_body(one) as Assembly
	host.linear_velocity = Vector3.DOWN * 10
	host.angular_velocity = Vector3.ZERO
	var floor_body := StaticBody3D.new()
	floor_body.position.y = -0.5
	var box := BoxShape3D.new()
	box.size = Vector3(30, 1, 30)
	var collider := CollisionShape3D.new()
	collider.shape = box
	floor_body.add_child(collider)
	root.add_child(floor_body)
	print("Backend ", root.world_3d.direct_space_state.get_class())
	for i in 90:
		await physics_frame
		if pool.stats().assemblies == 0:
			break
	_check(pool.stats().assemblies == 0 and pool.active_count() == 2, "strong physical impact parts the connection")
	pool.clear()
	first = _stage("a")
	second = _stage("b")
	while not first.ready() or not second.ready():
		await process_frame
	members = [first.bodies[0], second.bodies[0]]
	_check(pool.prepare_groups([first, second], [members]) == 0, "prepare for external cancellation")
	members[0].free()
	_check(first.cancelled and second.ready() and members[1].get_parent() == pool and not members[1].visible,
		"freeing staged member rolls back group without cancelling unrelated batch")
	pool.cancel(second)
	_check(pool.available_count() == 2 and not pool.is_busy(), "all staged reservations released")
	print("ASSEMBLY ", "FAIL" if broken else "PASS")
	quit(int(broken))
