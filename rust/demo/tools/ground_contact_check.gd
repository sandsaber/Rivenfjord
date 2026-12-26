extends "res://tools/castle_motion_check.gd"
## Live edits with a delayed terrain collider. Run with --fixed-fps 60.
const FOOT := "NorthFoot1"
const Archive = preload("res://archive.gd")
const Structure = preload("res://fortress/structure.gd")
var _publications := 0


func _owned(id: String) -> int:
	var total := district.actor(id).solid_count()
	for body in district.debris._active:
		if body.source_id == id:
			total += body.volume.solid_count()
	return total


func _check_live_edit() -> void:
	var actor := district.actor(FOOT)
	_check(actor.prepare(), "prepare footing")
	if not await _wait_ready():
		_check(false, "footing did not prepare")
		return
	var bounds := actor.source_mesh.get_aabb()
	var cut := bounds.get_center()
	cut.y = bounds.position.y + bounds.size.y * .23
	var extent := Vector3(bounds.size.x, minf(.5, bounds.size.y * .15), bounds.size.z)
	var reference = actor.volume.fork_edit()
	_check(reference.edit(0, 1, cut, extent, Vector3.ZERO, 1, null) > 0, "reference cut")
	var expected: int = reference.solid_count()
	var local := terrain.global_transform.affine_inverse() * actor.global_transform
	_check(reference.stage_ground(terrain, local) and reference.ground_status(terrain) == 1, "initial collider")
	# Paging bookkeeping changes the viewer count and storage key but
	# leaves the resident samples and active surface intact.
	var pin := VoxelViewer.new()
	pin.requires_visuals = false
	pin.requires_collisions = true
	pin.position = actor.global_position
	pin.view_distance = 48
	terrain.add_child(pin)
	_check(await _wait_ready() and reference.ground_status(terrain) == 1,
		"adding a viewer invalidated an unchanged ground sample")
	pin.queue_free()
	await process_frame
	_check(await _wait_ready() and reference.ground_status(terrain) == 1,
		"removing a viewer invalidated retained ground data")
	_check(reference.rebuild(true, 4, 4, 12, []), "dispatch reference split")
	var tool := terrain.get_voxel_tool()
	tool.channel = VoxelBuffer.CHANNEL_SDF
	tool.mode = VoxelTool.MODE_REMOVE
	terrain.set_collision_update_delay(500)
	var center := actor.to_global(cut)
	tool.do_sphere(center, 1.25)
	_check(reference.ground_status(terrain) < 0, "worker snapshot survived excavation")
	var deadline := Time.get_ticks_msec() + TIMEOUT_MSEC
	var result: int = reference.poll()
	while result == 0 and Time.get_ticks_msec() < deadline:
		await process_frame
		result = reference.poll()
	_check(result < 0 and reference.solid_count() == expected, "stale worker mutated its input")
	_check(reference.stage_ground(terrain, local), "resample edited field")
	# Force a second edit during the upload delay. The new SDF alone cannot
	# authorize a release through the old collider.
	if not await _wait_ready():
		_check(false, "first edit failed to settle")
		return
	terrain.set_collision_update_delay(2000)
	tool.do_sphere(center + Vector3.RIGHT, 1.5)
	_check(reference.stage_ground(terrain, local) and reference.ground_status(terrain) == 0,
		"accepted stale terrain collider")
	actor.changed.connect(func(): _publications += 1)
	actor.tiles_per_frame = 1
	_check(district.break_support(FOOT), "stage original band")
	deadline = Time.get_ticks_msec() + TIMEOUT_MSEC
	while actor._phase != actor.Phase.APPLYING and _publications == 0 and Time.get_ticks_msec() < deadline:
		OS.delay_msec(1)
		await process_frame
	_check(_publications == 0 and actor._phase == actor.Phase.APPLYING, "missing staged edit")
	terrain.set_collision_update_delay(0)
	tool.do_sphere(center - Vector3.RIGHT, 1.5)
	if not await _wait_ready():
		_check(false, "retry did not drain")
		return
	_check(_publications == 1 and actor.stats().get("ground_retries", 0) > 0,
		"stale handoff was not replaced exactly once")
	_check(_owned(FOOT) == expected, "cut sample balance")
	var held: int = actor.stats().get("embedded_samples", 0)
	_check(held > 0 and actor.solid_count() >= held, "missing embedded material")
	for i in 900:
		await physics_frame
	for body in district.debris._active:
		if body.source_id == FOOT:
			_check(district.debris.physical_body(body).sleeping, "footing still moving at save")
	var saved := district.snapshot()
	var before := actor.solid_count()
	var count := district.debris.active_count()
	_check(not saved.is_empty() and saved.get("layout") == Structure.CURRENT_LAYOUT and Archive.new()._valid_district(saved), "save contact layout")
	_check(district.restore(saved), "restore cut")
	if not await _wait_ready():
		_check(false, "restore did not drain")
		return
	actor = district.actor(FOOT)
	_check(actor.solid_count() == before and _owned(FOOT) == expected and district.debris.active_count() == count,
		"restoring a parent duplicated or dropped a fragment")
	var dig := actor.to_global(bounds.position + Vector3(bounds.size.x * .5, 1, bounds.size.z * .5))
	var area := AABB(dig - Vector3.ONE * 10, Vector3.ONE * 20)
	_check(tool.is_area_editable(area), "excavation outside active terrain")
	tool.do_sphere(dig, 8)
	district.terrain_edited(area)
	_check(await _wait_ready(), "excavation did not drain")
	_check(actor.solid_count() == 0 and _owned(FOOT) == expected, "excavated parent remained anchored or lost mass")
	print("GROUND sample ledger source=", FOOT, " cut=", expected, " buried=", held,
		" parent=", before, " after_dig=", actor.solid_count(), " owned=", _owned(FOOT))


func _buried_tower() -> void:
	district.reset()
	if not await _wait_ready():
		_check(false, "district did not reset")
		return
	var actor := district.actor("CrownBase")
	_check(district.break_support("CrownBase"), "cut buried foundation")
	_check(await _wait_ready(), "buried cut did not settle")
	var retained := actor.solid_count()
	var embedded: int = actor.stats().get("embedded_samples", 0)
	_check(embedded > 0 and embedded <= retained and _owned("CrownBase") == retained,
		"buried tower lost or released material before excavation")
	var tool := terrain.get_voxel_tool()
	tool.channel = VoxelBuffer.CHANNEL_SDF
	tool.mode = VoxelTool.MODE_REMOVE
	var dig := actor.to_global(actor.source_mesh.get_aabb().get_center())
	var area := AABB(dig - Vector3.ONE * 9, Vector3.ONE * 18)
	_check(tool.is_area_editable(area), "buried tower is outside active terrain")
	tool.do_sphere(dig, 7)
	district.terrain_edited(area)
	_check(await _wait_ready(), "buried tower excavation did not drain")
	_check(actor.solid_count() == 0 and _owned("CrownBase") == retained,
		"excavating the tower did not transfer all its retained samples")
	print("GROUND sample ledger source=CrownBase buried=", embedded, " parent=", retained,
		" after_dig=", actor.solid_count(), " owned=", _owned("CrownBase"))


func _legacy_restore() -> void:
	district.queue_free()
	await process_frame
	var saved := {"version": 1, "objects": {}, "bodies": []}
	for pass_index in 2:
		district = District.new()
		district.cascading = false
		root.add_child(district)
		district.setup(_field, saved, terrain)
		if not await _wait_ready():
			_check(false, "legacy layout did not restore")
			return
		var base := district.actor("RavenBase")
		_check(absf(base.source_mesh.get_aabb().size.x - 7.5) < .001, "changed legacy tower mesh")
		if pass_index == 0:
			_check(district.break_support("RavenBase"), "legacy support cut")
			_check(await _wait_ready(), "legacy cut did not settle")
			saved = district.snapshot()
			_check(saved.get("layout") == 1 and saved.objects.has("RavenBase"), "legacy layout not persisted")
			saved.erase("layout")
			_check(Archive.new()._valid_district(saved), "unversioned layout rejected by archive")
			district.queue_free()
			await process_frame
		else:
			_check(base.snapshot().get("delta") == saved.objects.RavenBase.delta, "legacy delta changed")


func _layout_two_restore() -> void:
	district.queue_free()
	await process_frame
	var saved := {"version": 1, "layout": 2, "objects": {}, "bodies": []}
	var archive := Archive.new()
	var expected := 0
	for pass_index in 2:
		district = District.new()
		district.cascading = false
		district.failed.connect(func(reason: String): _check(false, reason))
		root.add_child(district)
		_check(archive._valid_district(saved), "layout 2 rejected by archive")
		district.setup(_field, saved, terrain)
		if not await _wait_ready():
			_check(false, "layout 2 did not restore")
			return
		var shaft := district.actor("Raven")
		if pass_index == 0:
			_check(shaft.prepare(), "prepare layout 2 shaft")
			if not await _wait_ready() or shaft.solid_count() <= 0:
				_check(false, "layout 2 shaft did not prepare")
				return
			# The old drum is filled even at its axis. Query an independent
			# copy so the test leaves the actual shaft intact until the edit.
			var probe = shaft.volume.fork_edit()
			var at := shaft.source_mesh.get_aabb().get_center()
			_check(probe.edit(0, 0, at, Vector3.ONE * .75, Vector3.ZERO, 1, null) > 0 \
				and probe.solid_count() < shaft.solid_count(), "layout 2 shaft lost its solid core")
			var intact := shaft.solid_count()
			_check(shaft.stroke(0, shaft.to_global(at + Vector3.RIGHT * 3.25), Vector3.ONE * .75), "layout 2 shaft cut")
			if not await _wait_ready():
				_check(false, "layout 2 shaft cut did not settle")
				return
			expected = shaft.solid_count()
			_check(expected > 0 and expected < intact, "layout 2 shaft cut did not remove material")
			saved = JSON.parse_string(JSON.stringify(district.snapshot()))
			if saved.get("layout") != 2 or not saved.get("objects", {}).has("Raven"):
				_check(false, "layout 2 shaft damage was not persisted")
				return
			for unsupported in [Structure.CURRENT_LAYOUT + 1, 2.5, "2", true, null]:
				var invalid := saved.duplicate(true)
				invalid.layout = unsupported
				_check(not archive._valid_district(invalid) and not district.restore(invalid), "unsupported layout accepted")
			district.queue_free()
			await process_frame
		else:
			_check(shaft.solid_count() == expected and shaft.snapshot().get("delta") == saved.objects.Raven.delta,
				"layout 2 shaft delta changed")
			_check(district.snapshot().get("layout") == 2, "layout 2 changed after restoring damage")


func _check_aim() -> void:
	var base := district.actor("RavenBase")
	var origin := base.global_position
	var collider := base._tiles._original
	district.stream(origin + Vector3.FORWARD * 20., collider)
	var due := district._aim_since + district.AIM_DELAY_MS
	district._track_ground(due - 1)
	_check(district._collision_viewers.is_empty(), "passing aim pinned a footing")
	district.stream(origin + Vector3.FORWARD * 18., collider)
	district._track_ground(due)
	_check(district._collision_viewers.size() == 1, "moving aim failed to pin one footing")
	for viewer in district._collision_viewers.values():
		_check(viewer.requires_collisions and not viewer.requires_visuals, "aim requested rendering")
	_check(base._phase == base.Phase.COLD and district.snapshot().objects.is_empty(),
		"aim started a bake or changed a save")
	# Compete with the existing mobile lookahead, then release the aim.
	district._nearby.assign(["Pier1", "Pier2", "SaltBase"])
	district._track_ground(due)
	_check(district._collision_viewers.size() <= 3, "aim exceeded the optional viewer budget")
	district._nearby.clear()
	district.stream(origin, district.actor("Raven")._tiles._original)
	district._track_ground(due)
	_check(district._collision_viewers.is_empty(), "aiming above a footing retained its viewer")
	district.stream(origin, collider)
	district.stream(origin)
	district._track_ground(due + 500)
	_check(district._collision_viewers.is_empty(), "a missed pick retained the aim")
	await process_frame
	_check(await _wait_ready(), "terrain stalled after moving aim")


func _check_approach() -> void:
	var eye := district.actor(FOOT).global_position
	for step in 10:
		district._approach_ground(eye + Vector3.RIGHT * (10 - step) * 1.25, step * 100)
		_check(district._nearby.is_empty(), "walking past a footing pinned it")
	district._approach_ground(eye, 1000)
	district._approach_ground(eye, 1349)
	_check(district._nearby.is_empty(), "a flyby allocated collision viewers")
	district._approach_ground(eye, 1350)
	district._track_ground()
	_check(FOOT in district._nearby and district._nearby.size() <= 3,
		"nearby foundations are missing or exceed the prefetch budget")
	_check(district._collision_viewers.size() > 0 and district._collision_viewers.size() <= 3,
		"unexpected collision demand from nearby foundations")
	for pin in district._collision_viewers.values():
		_check(pin.requires_collisions and not pin.requires_visuals, "lookahead requested a visual")
	var retained := district._nearby.duplicate()
	district._approach_ground(eye + Vector3.RIGHT * 3, 1400)
	_check(retained == district._nearby, "a small step unpinned the same foundations")
	district._approach_ground(eye + Vector3.RIGHT * 256, 1500)
	district._track_ground()
	_check(district._nearby.is_empty() and district._collision_viewers.is_empty(),
		"leaving the area retained lookahead cells")
	await process_frame
	_check(await _wait_ready(), "terrain stalled after releasing lookahead cells")


func _run() -> void:
	_setup(false)
	if await _wait_ready():
		await _check_aim()
		await _check_approach()
		await _check_live_edit()
		await _buried_tower()
		await _legacy_restore()
		await _layout_two_restore()
	else:
		_check(false, "terrain failed to load")
	for error in _errors:
		printerr("GROUND failure: ", error)
	print("GROUND CONTACT ", "PASS" if _errors.is_empty() else "FAIL")
	district.queue_free()
	terrain.queue_free()
	await process_frame
	quit(0 if _errors.is_empty() else 1)
