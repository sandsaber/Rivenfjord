extends SceneTree
## Use a fresh world and real physics rays. A second hit on loose wood must
## transfer its samples once, including across streaming and restart.
const World = preload("res://world.tscn")
const CARGO := "YardCargo1"
var world
var failed := false
var folder := "world-damage-%s-%s" % [OS.get_process_id(), int(Time.get_unix_time_from_system() * 1000000)]


func _initialize() -> void:
	_run.call_deferred()


func _check(ok: bool, label: String) -> void:
	if not ok:
		failed = true
		push_error(label)


func _idle() -> void:
	while not world.playing or world.fortress.is_busy():
		await process_frame
	await physics_frame


func _spawn() -> void:
	world = World.instantiate()
	world.set_meta("test_directory", folder)
	root.add_child(world)
	await _idle()
	world.visit_yard()
	await create_timer(.6).timeout
	await _idle()


func _ledger() -> Array:
	var actor = world.fortress.actor(CARGO)
	var records := []
	var total: int = actor.solid_count()
	for body in world.fortress.debris.members():
		if body.source_id == CARGO:
			total += body.volume.solid_count()
			records.append(body.volume.delta().hex_encode().sha256_text())
	records.sort()
	return [total, actor.volume.delta().hex_encode().sha256_text(), records]


func _moving_hit() -> Dictionary:
	var pool = world.fortress.debris
	for body in pool.members():
		if body.source_id != CARGO:
			continue
		var point: Vector3 = body.to_global(body.center_of_mass)
		for axis in [Vector3.UP, Vector3.RIGHT, Vector3.BACK, Vector3.LEFT]:
			var contact: Dictionary = world.explorer.cast(point + axis * .55, -axis, 1.2, 8)
			if pool.member_at_contact(contact) == body:
				return contact
	return {}


func _post_hit() -> Dictionary:
	var post = world.fortress.actor("YardPostE")
	var point: Vector3 = post.global_position + Vector3.UP * .45
	return world.explorer.cast(point + Vector3.BACK * 2., Vector3.FORWARD, 4, 8)


func _contacts() -> void:
	var pool = world.fortress.debris
	var missile
	var target
	for body in pool.members():
		if is_instance_valid(body.assembly):
			continue
		if body.source_id == CARGO and (not target or body.mass > target.mass):
			target = body
		# The lintel and copper cap can also fall. Keep the projectile
		# independent of which other supports failed in this run.
		elif body.source_id == "YardPostW" and (not missile or body.mass > missile.mass):
			missile = body
	if not missile or not target:
		_check(false, "Missing collision pair")
		return
	var before := _ledger()
	missile.arm(0, false, pool.chain_depth)
	target.arm(0, false, pool.chain_depth)
	var point: Vector3 = target.to_global(target.center_of_mass)
	pool.queue_collision(missile, target, 0, point, Vector3.UP, 32.)
	pool.queue_collision(target, missile, 0, point, Vector3.DOWN, 24.)
	_check(pool._collisions.size() == 1, "Double contact budget")
	pool._dispatch_collision()
	_check(missile.spent and target.pending != null, "Rejected secondary fracture")
	await _idle()
	var after := _ledger()
	_check(after[0] == before[0] and after[2].size() > before[2].size(), "Secondary strike ledger")
	# Launch one real member downward over open, loaded ground. The solver
	# supplies its own manifold and must produce exactly one terrain cut.
	var landing: Dictionary = world.explorer.cast(Vector3(7, 30, 5), Vector3.DOWN, 50, 1)
	if landing.is_empty():
		_check(false, "Missing ground")
		return
	var cuts: int = world.archive.cuts.size()
	missile.global_position += landing.position + Vector3.UP * 8.0 - missile.to_global(missile.center_of_mass)
	missile.sleeping = false
	missile.angular_velocity = Vector3.ZERO
	missile.linear_velocity = Vector3.DOWN * maxf(35., sqrt(1600000.0 / missile.mass))
	missile.arm(0, false, pool.chain_depth)
	print("DROP ", missile.source_id, " ", missile.mass, " ", missile.linear_velocity, " ", landing.position)
	for i in 90:
		await physics_frame
	_check(missile.spent and world.archive.cuts.size() == cuts + 1, "Expected exactly one ground impact")
	print("SECONDARY ", before[2].size(), " -> ", after[2].size(), " ground cuts ", world.archive.cuts.size() - cuts)


func _post_samples(post) -> int:
	# Losing the other support can break a post without burning any wood.
	var samples: int = post.solid_count()
	for body in world.fortress.debris.members():
		if body.source_id == post.debris_source_id:
			samples += body.volume.solid_count()
	return samples


func _run() -> void:
	create_timer(75).timeout.connect(func(): quit(2))
	await _spawn()
	var district = world.fortress
	var actor = district.actor(CARGO)
	var pool = district.debris
	_check(district._graph.unsupported_ids().is_empty(), "Unsupported objects at rest")
	var other := StaticBody3D.new()
	root.add_child(other)
	var fake := {"collider": other, "position": Vector3.ZERO, "normal": Vector3.UP}
	_check(not world.sculpt(fake, false, 1.0) and world.archive.cuts.is_empty(), "Unknown hit edited terrain")
	other.free()
	var centre: Vector3 = actor.global_position + Vector3.UP * .15
	var first: Dictionary = world.explorer.cast(centre + Vector3.BACK * 3., Vector3.FORWARD, 5, 8)
	if district.owner_of(first.get("collider")) != actor or not world.impact(first, .55):
		push_error("No strike on cargo")
		world.stop(1)
		return
	await _idle()
	var before := _ledger()
	_check(before[0] == actor.initial_solid_count and before[2].size() > 0, "Cargo sample mismatch")
	var moving := _moving_hit()
	var capacity: int = pool.max_bodies
	pool.max_bodies = pool.active_count()
	_check(not world.impact(moving, .35) and _ledger() == before, "Full pool changed material")
	pool.max_bodies = capacity
	_check(world.impact(moving, .35), "Strike missed the released section")
	_check(district.snapshot().is_empty(), "A pending branch leaked into a checkpoint")
	await _idle()
	var after := _ledger()
	_check(district.published_fragments() == pool.active_count(), "Moving split escaped publication count")
	_check(after[0] == before[0] and after[2].size() > before[2].size(), "Moving fragment lost or duplicated samples")
	var tree := Vector3(-12.2, 0, 4.3)
	tree.y = world.field.height_at(tree.x, tree.z)
	var start := tree + Vector3(0, 1.1, 2)
	var end := tree + Vector3(0, 1.1, -1)
	var trunk: Dictionary = world.flora.pick(start, end)
	_check(world.sculpt(trunk, false, .3) and not world.sculpt(trunk, false, .3), "Duplicate tree harvest")
	_check(world.flora.pick(start, end).is_empty(), "Tree stayed targetable")
	var post = district.actor("YardPostE")
	_check(world.expose_wood(_post_hit(), 1.35, false, true), "Cannot ignite the post")
	await _idle()
	var count: int = post.initial_solid_count
	_check(district.fire.active.has("YardPostE") and count > 0, "Fire lost before checkpoint")
	var checkpoint: Dictionary = district.snapshot()
	if checkpoint.get("fires", {}).has("YardPostE"):
		checkpoint.fires.YardPostE[5] = -1
		_check(not world.archive._valid_district(checkpoint) and not district.restore(checkpoint),
			"Invalid clock accepted")
		_check(district.fire.active.YardPostE[5] > 0, "Checkpoint shared a mutable fire")
	else:
		_check(false, "Missing fire in checkpoint")
	world.save_world(true)
	while world.ticket or world._save_waiting or world.archive.write_pending():
		await process_frame
	_check(not world.save_failed and world.archive.serial >= 1, "Save failed")
	world.explorer.place(Vector3(600, 110, 0), Vector3(600, 0, -50))
	while district.can_edit():
		await process_frame
	world.visit_yard()
	while not district.can_edit():
		await process_frame
	await _idle()
	_check(_ledger() == after and not district.stats().failed, "Streamed cargo changed")
	world.queue_free()
	await process_frame
	await process_frame
	await _spawn()
	_check(world.archive.error.is_empty() and _ledger() == after, "Restart lost an edit")
	_check(world.flora.pick(start, end).is_empty(), "Felled tree grew back")
	_check(not world.fortress.stats().failed, "District failed")
	district = world.fortress
	post = district.actor("YardPostE")
	_check(district.fire.active.has("YardPostE"), "Restart lost active fire")
	_check(world.expose_wood(_post_hit(), 1.4, true), "Cannot extinguish")
	await _idle()
	_check(district.fire.active.is_empty() and post.solid_count() == count, "Water failed to save the post")
	var west = district.actor("YardPostW")
	var point: Vector3 = west.global_position + Vector3.UP * .55
	var hit: Dictionary = world.explorer.cast(point + Vector3.BACK * 2., Vector3.FORWARD, 4, 8)
	_check(world.expose_wood(hit, 1.4, false, true), "Cannot ignite dry wood")
	await _idle()
	var before_fire: int = west.initial_solid_count
	var spread := false
	for i in 200:
		await physics_frame
		if district.fire.active.has("YardPostE"):
			spread = true
	await _idle()
	var dry := _post_samples(west)
	var wet := _post_samples(post)
	print("BURN ", before_fire, " -> ", dry, " saved ", wet, "/", count)
	_check(not spread and district.fire.active.is_empty(), "Fire spread or failed to burn out")
	_check(dry < before_fire and wet == count, "Expected material loss only on the dry post")
	var ball := Vector3i(6, 18, 8)
	world.tool.mode = VoxelTool.MODE_ADD
	world.tool.do_sphere(Vector3(ball), 1.85)
	_check(world.tool.get_voxel_f(ball) < 0, "Missing island")
	world._queue_fall(Vector3(ball))
	world.save_world(true)
	_check(world._save_waiting, "Checkpoint accepted moving terrain")
	while world.ticket or world._save_waiting:
		await process_frame
	_check(world.tool.get_voxel_f(ball) > 0 and world.tool.get_voxel_f(ball - Vector3i(0, 4, 0)) < 0 \
		and not world.save_failed, "Island did not settle on the floor")
	await _contacts()
	if not failed:
		print("WORLD DAMAGE PASS ", before[2].size(), " -> ", after[2].size(), " bodies, ", after[0], " samples")
	world.stop(int(failed))
