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
	_check(after[0] == before[0] and after[2].size() > before[2].size(), "Moving fragment lost or duplicated samples")
	var tree := Vector3(-12.2, 0, 4.3)
	tree.y = world.field.height_at(tree.x, tree.z)
	var start := tree + Vector3(0, 1.1, 2)
	var end := tree + Vector3(0, 1.1, -1)
	var trunk: Dictionary = world.flora.pick(start, end)
	_check(world.sculpt(trunk, false, .3) and not world.sculpt(trunk, false, .3), "Duplicate tree harvest")
	_check(world.flora.pick(start, end).is_empty(), "Tree stayed targetable")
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
	if not failed:
		print("WORLD DAMAGE PASS ", before[2].size(), " -> ", after[2].size(), " bodies, ", after[0], " samples")
	world.stop(int(failed))
