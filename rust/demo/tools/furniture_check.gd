extends SceneTree
## Furniture is sampled finer than the walls, so a blow breaks a chair into
## parts. Its cuts survive a save, and a save made on the old grid opens on it.
const District = preload("res://fortress/district.gd")
const CHAIR := "WatchSeat"
const DESK := "WatchDesk"
const WALL := "Court1_1"
var failed := false


func _initialize() -> void:
	_run.call_deferred()


func _check(ok: bool, label: String) -> void:
	if not ok:
		failed = true
		push_error(label)


func _open(saved: Dictionary) -> District:
	var field := VoxelGeneratorFjord.new()
	field.seed = 731
	var district := District.new()
	root.add_child(district)
	district.setup(field, saved)
	await _idle(district)
	return district


func _idle(district: District) -> void:
	while district.is_busy():
		await process_frame


func _bodies(district: District, id: String) -> Array:
	return district.debris.members().filter(func(body) -> bool: return body.source_id == id)


## A blow of 0.35 m straight down, near the end of the top.
func _hit(district: District, id: String) -> void:
	var part := district.actor(id)
	var box: AABB = part.source_mesh.get_aabb()
	var top := box.get_center() + Vector3(box.size.x * .3, box.size.y * .5, 0)
	_check(part.collide(part.to_global(top), Vector3.DOWN, 90.0, 10.0, .35, 6), id + " refused the blow")
	await _idle(district)


func _ledger(district: District, id: String) -> Vector2i:
	var fallen := 0
	for body in _bodies(district, id):
		fallen += body.volume.solid_count()
	return Vector2i(district.actor(id).solid_count(), fallen)


func _reopen(district: District) -> District:
	var saved: Dictionary = JSON.parse_string(JSON.stringify(district.snapshot(), "", true, true))
	_check(not saved.is_empty(), "Nothing was saved")
	district.free()
	return await _open(saved)


func _run() -> void:
	create_timer(50).timeout.connect(func(): quit(2))
	var district := await _open({})
	var fine := 0
	for id: String in district._pieces:
		var furniture: bool = district._pieces[id].has_meta("furniture")
		fine += int(furniture)
		_check(is_equal_approx(district.actor(id).pitch, .1 if furniture else .25), id + " has the wrong grid")
	_check(district.actor(DESK).pitch < .2 and district.actor(WALL).pitch > .2, "One grid for all")

	await _hit(district, CHAIR)
	await _hit(district, DESK)
	var parts := _bodies(district, CHAIR).size()
	_check(parts >= 4, "The chair broke into %d parts" % parts)
	_check(_bodies(district, DESK).size() >= 4, "The desk broke into %d parts" % _bodies(district, DESK).size())
	var chair := _ledger(district, CHAIR)
	var desk := _ledger(district, DESK)
	_check(chair.y > 0 and chair.x + chair.y <= district.actor(CHAIR).initial_solid_count, "The chair grew")
	district = await _reopen(district)
	_check(district.actor(CHAIR).pitch < .2 and _ledger(district, CHAIR) == chair \
		and _ledger(district, DESK) == desk and district.can_edit(), "The save changed the furniture")
	district.free()

	# Layout 3 had the same meshes on the grid of the walls.
	district = await _open({"version": 1, "layout": 3})
	_check(is_equal_approx(district.actor(DESK).pitch, .25), "An old world must keep its grid")
	await _hit(district, DESK)
	desk = _ledger(district, DESK)
	district = await _reopen(district)
	_check(is_equal_approx(district.actor(DESK).pitch, .25) and _ledger(district, DESK) == desk \
		and district.can_edit() and district.stats().failed == 0, "An old save lost its desk")
	if not failed:
		print("FURNITURE PASS pieces ", fine, " chair parts ", parts, " old desk ", desk)
	quit(int(failed))
