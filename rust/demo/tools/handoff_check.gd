extends "res://tools/castle_motion_check.gd"
## Atomic publication, capacity and revalidation under the real district pump.
const BASE := "RavenBase"
const TOP := "RavenSpire"
var _expected_rejection := false
var _reasons: Array[String] = []
var _callbacks := 0
var _old_frames := 0
var _new_frames := 0
var _bad_frames := 0


func _check(ok: bool, label: String) -> void:
	if not ok:
		if _expected_rejection and label in [
			"Insufficient debris capacity for the connected structure",
			"No room for the complete fracture. The previous structure was retained.",
			"The prepared structure changed before activation",
			"The debris reservation expired before activation",
			"A participating actor left the scene",
			"A staged actor was removed",
			"A reserved member was lost before activation"]:
			_reasons.append(label)
		else:
			_errors.append(label)


func _wait_until(test: Callable, label: String) -> bool:
	var deadline := Time.get_ticks_msec() + TIMEOUT_MSEC
	while not test.call() and Time.get_ticks_msec() < deadline:
		OS.delay_msec(1)
		await process_frame
	var passed := bool(test.call())
	_check(passed, label)
	return passed


func _inactive() -> bool:
	return district._pending.is_empty() and not district.is_busy()


func _publication_ready() -> bool:
	return district._groups_ready and not district._ready_ids.is_empty()


func _sources() -> Array[String]:
	var ids: Array[String] = []
	for member in district.debris.members():
		ids.append(member.source_id)
	return ids


func _pristine(label: String) -> void:
	_check(_inactive() and district.debris.available_count() == district.debris.max_bodies,
		label + " leaked a reservation")
	_check(district.snapshot().get("objects", {"unexpected": true}).is_empty(), label + " changed a save")
	_check(_sources().is_empty() and is_instance_valid(district.actor(TOP)._tiles._original),
		label + " replaced a source")


func _capacity() -> void:
	var pool := district.debris
	var base := district.actor(BASE)
	_check(base.prepare(), "prepare a source for the pool")
	if not await _wait_until(_inactive, "prepare before capacity"):
		return
	# Existing reservations have first claim on all 64 slots. A rejected
	# input cannot evict them, consume a single sample or cancel their work.
	var parts := []
	for i in pool.max_bodies:
		parts.append(base.volume.fork_edit())
	var full := pool.stage(parts, base, BASE, 0)
	if not full:
		_check(false, "could not reserve the entire pool")
		return
	_expected_rejection = true
	_check(district.break_support(BASE), "submit full pool cut")
	await _wait_until(func(): return not _reasons.is_empty(), "full pool did not reject")
	_check(not full.cancelled and pool.available_count() == 0, "another reservation was evicted")
	pool.cancel(full)
	_pristine("full pool")
	# The initiating actor fits but the connected component does not.
	pool.max_bodies = 2
	_check(district.break_support(BASE), "submit undersized pool cut")
	await _wait_until(func(): return _reasons.size() >= 2, "impossible group did not reject")
	pool.max_bodies = 64
	_pristine("oversize group")
	# Lose a reservation between validation and the physics boundary.
	district.set_physics_process(false)
	_check(district.break_support(BASE), "stage for cancellation")
	if not await _wait_until(_publication_ready, "did not reach publication boundary"):
		return
	_check(district.snapshot().is_empty(), "snapshot admitted an incomplete generation")
	# Simulate a member freed after staging but before the physics step.
	var member = district.actor(TOP).reservation().bodies[0]
	member.free()
	district.set_physics_process(true)
	await _wait_until(func(): return _reasons.size() >= 3, "cancelled batch did not roll back")
	_expected_rejection = false
	_pristine("cancelled batch")


func _repair() -> void:
	district.set_physics_process(false)
	_check(district.break_support(BASE), "stage for repair")
	if not await _wait_until(_publication_ready, "repair missed commit boundary"):
		return
	var base := district.actor(BASE)
	var bounds := base.source_mesh.get_aabb()
	_check(base.stroke(2, base.to_global(bounds.get_center()), bounds.size, 1), "repair lost the unsplit input")
	district.set_physics_process(true)
	if not await _wait_until(_inactive, "repair did not drain"):
		return
	_check(_sources().is_empty() and base.initial_solid_count == base.solid_count(), "repair released stale members")
	_check(is_instance_valid(district.actor(TOP)._tiles._original), "repair removed the tower")
	_check(district.debris.available_count() == 64, "repair leaked a reservation")


func _observe() -> void:
	var top := district.actor(TOP)
	var old := is_instance_valid(top._tiles._original) and top._tiles._original.collision_layer == District.LAYER
	var moving := false
	for member in district.debris.members():
		if member.source_id != TOP:
			continue
		var host := district.debris.physical_body(member)
		moving = not host.freeze and host.collision_layer == District.LAYER and host.get_shape_owners().size() > 0
	if old == moving:
		_bad_frames += 1
	_old_frames += int(old)
	_new_frames += int(moving)


func _notified() -> void:
	_callbacks += 1
	_check(BASE in _sources() and TOP in _sources(), "partial group exposed to a callback")
	_check(not is_instance_valid(district.actor(TOP)._tiles._original), "both generations visible to callback")


func _recovery() -> void:
	district.actor(BASE).changed.connect(_notified, CONNECT_ONE_SHOT)
	physics_frame.connect(_observe)
	_check(district.break_support(BASE), "first admissible edit after pressure")
	await _wait_until(_inactive, "first admissible edit did not complete")
	# Take the snapshot at the first quiescent boundary. A later impact may
	# already be splitting the group by the end of the observation window.
	var saved := district.snapshot()
	var expected := _sources()
	for i in 6:
		await physics_frame
	physics_frame.disconnect(_observe)
	_check(_callbacks == 1, "wrong publication count")
	_check(_old_frames > 0 and _new_frames > 0 and not _bad_frames, "gap or overlap in source ownership")
	var stats := district.stats()
	_check(stats.handoff.max_skew == 0 and stats.handoff.largest_group >= 2, "uncoordinated activation")
	_check(stats.debris.evictions == 0 and stats.debris.staged == 0, "capacity balance after activation")
	if not await _wait_until(_inactive, "impact during observation did not drain"):
		return
	if saved.is_empty() or not district.restore(saved):
		_check(false, "save and restore after recovery")
		return
	await _wait_until(_inactive, "restored handoff did not settle")
	var restored := _sources()
	expected.sort()
	restored.sort()
	_check(expected == restored, "source ownership changed on reload")
	var topology := []
	var groups := {}
	for item in saved.bodies:
		var token: String = item.get("assembly", "")
		if token.is_empty():
			topology.append([item.source_id])
		else:
			if not groups.has(token):
				groups[token] = []
			groups[token].append(item.source_id)
	topology.append_array(groups.values())
	var signatures: Array[String] = []
	for group in topology:
		group.sort()
		signatures.append(",".join(group))
	signatures.sort()
	print("HANDOFF topology ", JSON.stringify(signatures))
	print("HANDOFF members=", expected, " old=", _old_frames, " new=", _new_frames,
		" invalid=", _bad_frames, " rejected=", stats.handoff.rejected)


# Direct cuts on different roots can publish independently. A pair
# deciding one span must keep the original colliders until both are ready.
func _independent() -> void:
	district.reset()
	if not await _wait_until(_inactive, "reset before independent cuts"):
		return
	var before: int = district.stats().handoff.commits
	var published := {}
	for id: String in [BASE, TOP, "Pier1", "Pier2", "Span1"]:
		var observe := func(key: String):
			published[key] = Engine.get_physics_frames()
			if published.size() == 1:
				_check(district.snapshot().is_empty(), "a partial world cannot be saved")
		district.actor(id).changed.connect(observe.bind(id), CONNECT_ONE_SHOT)
	for id: String in ["Pier1", BASE, "Pier2"]:
		_check(district.break_support(id), "multi-root cut " + id)
	if not await _wait_until(_inactive, "independent releases did not drain"):
		return
	_check(published.size() == 5, "a root or dependant was not published")
	if published.size() != 5:
		return
	_check(published.Pier1 == published.Pier2 and published.Pier1 == published.Span1,
		"shared span activated on separate ticks")
	_check(published[BASE] == published[TOP], "split the tower across physics ticks")
	# Span2 then lies on one pier alone and follows with a third.
	_check(district.stats().handoff.commits - before == 3 and published[BASE] != published.Pier1,
		"unrelated structures blocked each other")
	_check(not district.snapshot().is_empty(), "a complete world must be saveable")
	print("INDEPENDENT tower_tick=", published[BASE], " bridge_tick=", published.Pier1)


# Hold the old colliders until the scheduled step, including when a
# reserved batch is cancelled or its input is repaired before the swap.
func _scheduled() -> void:
	const Clock = preload("res://fortress/publication_clock.gd")
	district.reset()
	if not await _wait_until(_inactive, "reset before replay"):
		return
	var discarded := Clock.new(0, Engine.get_physics_frames())
	discarded.target_input(BASE, 8)
	await physics_frame
	await physics_frame
	discarded.accept(BASE)
	_check(discarded.due([BASE]) == -1, "an abandoned input scheduled an unrelated cut")
	var clock := Clock.new(36, Engine.get_physics_frames())
	district.publication_clock = clock
	await _repair()
	_check(_sources().is_empty(), "a repair published the stale assembly")
	if not _errors.is_empty():
		return
	var count := clock.history.size()
	_old_frames = 0
	_new_frames = 0
	_bad_frames = 0
	physics_frame.connect(_observe)
	_check(district.break_support(BASE), "scheduled tower cut")
	await _wait_until(_inactive, "scheduled cut stalled")
	await physics_frame
	physics_frame.disconnect(_observe)
	_check(_old_frames > 0 and not _bad_frames, "scheduled tower lost exclusive ownership")
	_check(clock.history.size() > count, "scheduled cut produced no publication")
	if clock.history.size() > count:
		var record: Dictionary = clock.history[count]
		_check(record.members.has(TOP) and record.members.has(BASE), "scheduled group incomplete")
		_check(record.target == record.requests[BASE] + clock.delay and record.commit == record.target,
			"scheduled tower missed target %s" % [record])
		_check(record.ready < record.commit, "missing readiness boundary")
		print("SCHEDULE ", JSON.stringify(record))
	# Deliberately skip the target. Publish once on the next available tick.
	district.publication_clock = null
	district.reset()
	if not await _wait_until(_inactive, "reset before late cut"):
		return
	clock = Clock.new(3, Engine.get_physics_frames())
	district.publication_clock = clock
	district.set_physics_process(false)
	_check(district.break_support(BASE), "defer late tower")
	if await _wait_until(_publication_ready, "late cut did not prepare"):
		for i in 4:
			await physics_frame
		_check(clock.history.is_empty() and _sources().is_empty() and district.snapshot().is_empty(),
			"prepared bodies leaked before physics")
	district.set_physics_process(true)
	await _wait_until(_inactive, "late cut stalled")
	_check(clock.history.size() == 1 and clock.history[0].commit > clock.history[0].target,
		"late publication duplicated or backdated")
	district.publication_clock = null


# Lose one reservation after its compound is ready. The unrelated cut
# must survive, whichever worker completed first.
func _isolated_failure() -> void:
	district.reset()
	if not await _wait_until(_inactive, "reset before selective rollback"):
		return
	district.set_physics_process(false)
	var before := _reasons.size()
	_expected_rejection = true
	for id: String in ["Pier1", BASE, "Pier2"]:
		_check(district.break_support(id), "independent input before failure")
	if not await _wait_until(_publication_ready, "independent set did not stage"):
		return
	var tower := district._ready_ids.has(BASE)
	var cancelled := BASE if tower else "Pier1"
	var other := "Pier1" if tower else BASE
	district.debris.cancel(district.actor(cancelled).reservation())
	district.set_physics_process(true)
	if not await _wait_until(_inactive, "selective rollback did not drain"):
		return
	_expected_rejection = false
	var saved := district.snapshot()
	_check(_reasons.size() == before + 1 and not saved.is_empty(), "exactly one failed group")
	_check(not saved.objects.has(cancelled) and saved.objects.has(other), "lost or leaked the wrong edit")
	_check(cancelled not in _sources() and other in _sources(), "wrong dynamic owner after rejection")
	_check(district.debris.available_count() + district.debris.active_count() == 64,
		"selective rollback leaked a reservation")


func _collect(part) -> bool:
	var deadline := Time.get_ticks_msec() + TIMEOUT_MSEC
	while not part.field_ready() and Time.get_ticks_msec() < deadline:
		part.advance_work(true)
		OS.delay_msec(1)
		await process_frame
	_check(part.field_ready(), "could not collect the provisional field")
	return part.field_ready()


func _burst(wait_twice: bool, later_input := false) -> void:
	district.reset()
	if not await _wait_until(_inactive, "reset before burst"):
		return
	district.set_process(false)
	var wall := district.actor("NorthWall1")
	var base := district.actor(BASE)
	var order := []
	wall.changed.connect(func(): order.append("wall"), CONNECT_ONE_SHOT)
	base.changed.connect(func(): order.append("base"), CONNECT_ONE_SHOT)
	_check(wall.stroke(0, Vector3(-51.75, 31.25, -66), Vector3.ONE * 0.45), "initial wall stroke")
	if later_input:
		await process_frame
	_check(district.break_support(BASE), "independent tower stroke")
	if not await _collect(wall):
		district.set_process(true)
		return
	_check(not wall.reservation() and wall.volume.tiles_left() > 0,
		"a provisional static edit must still have its hidden uploads")
	if not later_input:
		_check(not district._select_inputs(), "a static result did not yield one poll to the burst")
	var promoted: District.Debris.Batch
	if later_input:
		if await _collect(base):
			_check(district._select_inputs() and district._selected.has("NorthWall1"),
				"a later input overtook a ready wall edit")
	elif wait_twice:
		_check(district._select_inputs() and district._selected.has("NorthWall1"),
			"an unrelated worker can delay a static edit by only one poll")
	elif await _collect(base):
		promoted = base.reservation()
		_check(district._select_inputs() and district._selected.has(BASE)
			and promoted and promoted.priority,
			"a ready reservation must get the first install turn")
	_check(order.is_empty() and district.snapshot().is_empty(), "selection exposed a partial result")
	district.set_process(true)
	if await _wait_until(_inactive, "burst did not drain"):
		var expected := ["wall", "base"] if wait_twice or later_input else ["base", "wall"]
		_check(order == expected, "burst publication order or fairness changed")
		_check(not promoted or not promoted.priority, "finished burst retained its temporary priority")
		_check(not district.snapshot().is_empty(), "both edits must survive the burst")


func _run() -> void:
	var requested := 0
	for arg in OS.get_cmdline_user_args():
		if arg.begins_with("--workers="):
			requested = arg.trim_prefix("--workers=").to_int()
	if requested in [1, 4]:
		VoxelEngine.set_thread_count(requested)
	_setup(false)
	if await _wait_ready():
		await _capacity()
		if _errors.is_empty():
			await _repair()
		if _errors.is_empty():
			await _recovery()
		if _errors.is_empty():
			await _scheduled()
		if _errors.is_empty():
			await _independent()
		if _errors.is_empty():
			await _isolated_failure()
		if _errors.is_empty():
			await _burst(false)
		if _errors.is_empty():
			await _burst(true)
		if _errors.is_empty():
			await _burst(false, true)
	else:
		_check(false, "district did not load")
	for error in _errors:
		printerr("HANDOFF failure ", error)
	print("HANDOFF ", "PASS" if _errors.is_empty() else "FAIL")
	district.queue_free()
	terrain.queue_free()
	await process_frame
	quit(0 if _errors.is_empty() else 1)
