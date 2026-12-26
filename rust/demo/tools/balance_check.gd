extends SceneTree
## A part falls once its weight lies further beside its joints than the piece
## was built with: half of a beam, or a span without one of its piers. What is
## built out of a wall stays, also with a nick in it, and a weight over the
## joint holds the free end, as the bank does with the first span of the bridge.
## What its neighbours jam in its place does not vanish from there.
const District = preload("res://fortress/district.gd")
const BEAM := "Tie1"
var failed := false


func _initialize() -> void:
	_run.call_deferred()


func _check(ok: bool, label: String) -> void:
	if not ok:
		failed = true
		push_error(label)


func _open(saved: Dictionary, yard := false) -> District:
	var field := VoxelGeneratorFjord.new()
	field.seed = 731
	var district := District.new()
	district.include_yard = yard
	root.add_child(district)
	district.setup(field, saved)
	await _idle(district)
	return district


func _idle(district: District) -> void:
	while district.is_busy():
		await process_frame


func _fallen(district: District, id: String) -> int:
	var samples := 0
	for body in district.debris.members():
		if body.source_id == id:
			samples += body.volume.solid_count()
	return samples


func _bodies(district: District, id: String) -> Array:
	return district.debris.members().filter(func(body): return body.source_id == id)


func _axis(box: AABB) -> Vector3:
	return Vector3.RIGHT if box.size.x > box.size.z else Vector3.BACK


func _saw(district: District, id: String, along: float) -> void:
	var part := district.actor(id)
	var box: AABB = part.source_mesh.get_aabb()
	var extent := box.size
	extent[_axis(box).max_axis_index()] = 0.35
	_check(part.stroke(0, part.to_global(box.get_center() + _axis(box) * along), extent, 1), "Cut rejected: " + id)
	await _idle(district)


# Weights and joints of the whole castle, as built.
func _intact(district: District) -> void:
	var graph = district._graph
	_check(graph.tipping(district.debris.density).is_empty(), "The castle does not stand as built")


func _halves() -> void:
	var district := await _open({})
	await _saw(district, BEAM, 1.5)
	var beam := district.actor(BEAM)
	var whole: int = beam.initial_solid_count
	_check(beam.solid_count() == 0 and _fallen(district, BEAM) > whole * 0.8, "Half of a beam hangs on its own end")
	_check(district.stats().failed == 0, "A release was refused")
	var pose: Transform3D = district._graph.built_as(BEAM)[0]
	for i in 150:
		await physics_frame
	for body in _bodies(district, BEAM):
		var center: Vector3 = body.center_of_mass
		_check((pose * center).y - (body.global_transform * center).y > 1.0, "A half was let go and did not fall")
	var saved: Dictionary = JSON.parse_string(JSON.stringify(district.snapshot(), "", true, true))
	var fallen := _fallen(district, BEAM)
	district.free()
	district = await _open(saved)
	_check(district.actor(BEAM).solid_count() == 0 and _fallen(district, BEAM) == fallen, "The save changed the halves")
	district.free()


# One end stays where its weight lies over its own pier.
func _stub() -> void:
	var district := await _open({})
	await _saw(district, "CaveGate", -1.6)
	var gate := district.actor("CaveGate")
	var fallen := _fallen(district, "CaveGate")
	_check(gate.solid_count() > 0 and fallen > gate.solid_count(), "Only the long part of the gate must fall")
	district.free()


func _topple(district: District, id: String) -> void:
	var pier := district.actor(id)
	var box: AABB = pier.source_mesh.get_aabb()
	_check(pier.stroke(0, pier.to_global(box.get_center()), Vector3(box.size.x, 0.6, box.size.z), 1), "Cut rejected: " + id)
	await _idle(district)


func _pier() -> void:
	var district := await _open({})
	district.debris.lifetime = 1.0
	await _topple(district, "Pier2")
	for id in ["Span1", "Span2"]:
		_check(district.actor(id).solid_count() == 0 and _fallen(district, id) > 0, id + " still counts as standing")
	for i in 240:
		await physics_frame
	# The two lean on each other, the capital that lay between them is rubble.
	_check(not _bodies(district, "Span1").is_empty() and not _bodies(district, "Span2").is_empty(), "A jammed span vanished")
	_check(_bodies(district, "Capital2").is_empty(), "Rubble must expire")
	_check(not district._graph.is_gone("Capital3"), "The span took the capital under its other end along")
	await _topple(district, "Pier1")
	_check(not district._graph.is_gone("Span0"), "The bank holds Span0")
	await _saw(district, "Span0", 0.0)
	var span := district.actor("Span0")
	_check(span.solid_count() > 0 and _fallen(district, "Span0") > 0, "Only the half in the bank must stay")
	_check(district.stats().failed == 0, "A release was refused")
	district.free()


# With the pool full a beam out of balance waits for bodies.
func _room() -> void:
	var district := await _open({})
	await _topple(district, "Pier2")
	var pool := district.debris
	var room: int = pool.max_bodies
	pool.max_bodies = pool.active_count() + district.actor(BEAM).max_fragments - 1
	await _saw(district, BEAM, 1.5)
	for i in 30:
		await physics_frame
	_check(district.actor(BEAM).solid_count() > 0 and _fallen(district, BEAM) == 0, "The beam must wait for room")
	pool.max_bodies = room
	for i in 30:
		await physics_frame
	await _idle(district)
	_check(district.actor(BEAM).solid_count() == 0 and _fallen(district, BEAM) > 0, "The beam did not fall with room again")
	_check(district.stats().failed == 0, "A release was refused")
	district.free()


func _built_in() -> void:
	var district := await _open({})
	for id in ["WallLanding", "RavenStairs", "EastStair", "BeaconSeat"]:
		var part := district.actor(id)
		var box: AABB = part.source_mesh.get_aabb()
		# Shallow enough not to cut the narrowest through.
		var nick := minf(0.3, box.size.x * 0.25)
		_check(part.stroke(0, part.to_global(box.end - box.size * Vector3(0.5, 0, 0.5)), Vector3.ONE * nick), "Nick rejected: " + id)
		await _idle(district)
		_check(part.solid_count() > 0.6 * part.initial_solid_count, id + " fell though it is built that way")
	district.free()


func _run() -> void:
	create_timer(50).timeout.connect(func(): quit(2))
	for yard: bool in [false, true]:
		var district := await _open({}, yard)
		_intact(district)
		district.free()
	await _halves()
	await _stub()
	await _pier()
	await _room()
	await _built_in()
	if not failed:
		print("BALANCE PASS")
	quit(int(failed))
