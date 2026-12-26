extends SceneTree
## Cut a gate out of its two posts. A part without a joint falls, the ends over
## the posts stay until their post goes, and a save brings back the same. With
## the pool full a part waits for room.
const District = preload("res://fortress/district.gd")
const BEAM := "CaveGate"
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


func _fallen(district: District) -> int:
	var samples := 0
	for body in district.debris.members():
		if body.source_id == BEAM:
			samples += body.volume.solid_count()
	return samples


## Cut the beam through on both sides of its middle at once.
func _cut(district: District, along: float) -> void:
	var beam := district.actor(BEAM)
	var box: AABB = beam.source_mesh.get_aabb()
	var axis := Vector3.RIGHT if box.size.x > box.size.z else Vector3.BACK
	var extent := box.size
	extent[axis.max_axis_index()] = 0.35
	for side in [-along, along]:
		_check(beam.stroke(0, beam.to_global(box.get_center() + axis * side), extent, 1), "Cut rejected")
	await _idle(district)


func _run() -> void:
	create_timer(40).timeout.connect(func(): quit(2))
	var district := await _open({})
	var beam := district.actor(BEAM)
	await _cut(district, 1.6)
	var stubs := beam.solid_count()
	var middle := _fallen(district)
	_check(middle > 0, "The middle hangs in the air")
	_check(stubs > 0 and district._graph.seats(BEAM).size() == 2, "The ends lost their posts")
	_check(district.debris.active_count() == 1 and district.stats().failed == 0, "One part must be one body")

	var saved: Dictionary = JSON.parse_string(JSON.stringify(district.snapshot(), "", true, true))
	_check(not saved.is_empty(), "Nothing was saved")
	district.free()
	district = await _open(saved)
	beam = district.actor(BEAM)
	_check(beam.solid_count() == stubs and _fallen(district) == middle, "The save changed the parts")

	# The post goes and the beam was not touched: the end on it goes too,
	# as soon as the pool can take it.
	var room: int = district.debris.max_bodies
	district.debris.max_bodies = district.debris.active_count() + beam.max_fragments - 1
	var post := district.actor("CaveGatePost1")
	var top: AABB = post.source_mesh.get_aabb()
	_check(post.stroke(0, post.to_global(top.get_center() + Vector3.UP * top.size.y * 0.5), \
		Vector3(top.size.x, 0.6, top.size.z), 1), "Post cut rejected")
	await _idle(district)
	for i in 30:
		await physics_frame
	_check(district._graph.seats(BEAM).size() == 1 and beam.solid_count() == stubs \
		and district.stats().failed == 0, "The end must wait for room")
	district.debris.max_bodies = room
	for i in 30:
		await physics_frame
	await _idle(district)
	_check(beam.solid_count() > 0 and beam.solid_count() < stubs, "The end without a post hangs in the air")
	_check(beam.solid_count() + _fallen(district) == stubs + middle, "Material was lost")
	_check(district._graph.seats(BEAM).size() == 1 and district.stats().failed == 0, "The other end must stand")
	if not failed:
		print("LOOSE PARTS PASS middle ", middle, " ends ", stubs, " left ", beam.solid_count())
	quit(int(failed))
