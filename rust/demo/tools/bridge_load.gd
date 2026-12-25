extends "res://tools/tower_storage.gd"
## Compare the same crossing on an intact seat, a notch and its saved field.
const Structure = preload("res://fortress/structure.gd")
const ROUTES := ["intact", "notched", "reload", "light"]
const CHECKPOINT := "user://span-bearing.bin"
const RESTORE_TICK := 110
const DEAD_DENSITY := 1600.
const CART_KG := 10000.
const SPEED := 8.5 / 3.
const DECK := Vector3(-85, 28, -60)
const MEMBERS := ["Span1", "Rail1_-1", "Rail1_1"]

class Field extends Node3D:
	var volume: RivenVolume

	func substrate() -> int:
		return 1

var structure := Structure.new()
var parts := {}
var inputs := {}
var capital: Field
var wheels: Array[Node3D] = []
var stones: Array[RigidBody3D] = []
var bearing_block: StaticBody3D


func _field(id: String) -> Field:
	var node := Field.new()
	add_child(node)
	node.global_transform = parts[id].global_transform
	node.volume = RivenVolume.new()
	if not node.volume.prepare(parts[id].mesh, Vector3.ONE, .25, 2, true, false) or node.volume.poll() != 1:
		node.free()
		return null
	return node


func _notch() -> bool:
	capital = _field("Capital2")
	if not capital:
		return false
	var v := capital.volume
	if v.edit(0, 1, Vector3(-1.35, .5, 0), Vector3(1, .54, 3), Vector3.ZERO, 1, null) <= 0:
		return false
	for side in [-1, 1]:
		if v.edit(0, 1, Vector3(-.9, .5, side * 2.25), Vector3(.9, .54, 1), Vector3.ZERO, 1, null) <= 0:
			return false
	var changes := {"Capital2": capital}
	return structure.stage_preview(changes, 0) and structure.preview_groups(changes).is_empty() \
		and structure.commit_preview(changes)


func _restore_seat() -> bool:
	var saved := FileAccess.open(CHECKPOINT, FileAccess.WRITE)
	if not saved:
		return false
	saved.store_32(tick)
	saved.store_buffer(capital.volume.delta())
	saved.close()
	capital.free()
	structure.clear()
	capital = _field("Capital2")
	var file := FileAccess.open(CHECKPOINT, FileAccess.READ)
	if not file or not capital or file.get_32() != tick:
		return false
	var data := file.get_buffer(file.get_length() - file.get_position())
	file.close()
	DirAccess.remove_absolute(ProjectSettings.globalize_path(CHECKPOINT))
	if not capital.volume.restore_delta(data):
		return false
	structure.update_contacts("Capital2", capital)
	if not structure.span_reactions(inputs, Vector4.ZERO).is_empty():
		return false
	var restored := structure.span_inputs("Span1", DEAD_DENSITY)
	if restored.is_empty() or inputs.seats != restored.seats or inputs.loads != restored.loads:
		return false
	inputs = restored
	return true


func _carriage() -> void:
	cargo = RigidBody3D.new()
	cargo.freeze = true
	cargo.mass = CART_KG * (.5 if trial == "light" else 1.)
	add_child(cargo)
	_shape(cargo, Vector3(2.6, 2.24, 1.94))
	_box(cargo, Vector3(0, -.26, 0), Vector3(2.72, .24, 1.72), "tar")
	for x in [-.94, .94]:
		for side in [-1, 1]:
			var wheel := Node3D.new()
			cargo.add_child(wheel)
			wheel.position = Vector3(x, -.61, side * .94)
			wheels.append(wheel)
			var rim := MeshInstance3D.new()
			var cylinder := CylinderMesh.new()
			cylinder.top_radius = .51
			cylinder.bottom_radius = .51
			cylinder.height = .16
			rim.mesh = cylinder
			rim.rotation.x = PI * .5
			rim.material_override = castle._finish.paint.iron
			wheel.add_child(rim)
			for i in 4:
				var spoke := _box(wheel, Vector3(0, 0, side * .1), Vector3(.9, .085, .06), "oak")
				spoke.rotation.z = PI * i / 4.
			_box(wheel, Vector3(0, 0, side * .14), Vector3(.25, .25, .08), "copper")
	for level in (2 if trial == "light" else 3):
		for x in [-.61, .61]:
			_box(cargo, Vector3(x, .05 + level * .41, 0), Vector3(1.19, .39, 1.5), "pale")
	for x in [-1.23, 0., 1.23]:
		_box(cargo, Vector3(x, .52, 0), Vector3(.09, 1.33, 1.62), "copper")
	for side in [-1, 1]:
		_box(cargo, Vector3(0, .13, side * .84), Vector3(2.72, .42, .11), "cedar")
		_box(cargo, Vector3(0, .32, side * .86), Vector3(2.8, .075, .14), "copper")


func _abutments() -> void:
	var fixed := StaticBody3D.new()
	add_child(fixed)
	for id in ["Pier1", "Pier2", "Capital1", "Capital2"]:
		var part: MeshInstance3D = parts[id]
		var bounds := part.global_transform * part.get_aabb()
		if id == "Capital2" and trial != "intact":
			part.hide()
			var p := part.global_position
			for block in [[Vector3(0,-.205,0), Vector3(3.35,.34,5)],
					[Vector3(.8375,.17,0), Vector3(1.675,.41,5)]]:
				_box(fixed, p + block[0], block[1], "pale")
				_shape(fixed, block[1], p + block[0])
			bearing_block = StaticBody3D.new()
			add_child(bearing_block)
			_box(bearing_block, p + Vector3(-.175,.17,0), Vector3(.35,.41,2.5), "brick")
			_shape(bearing_block, Vector3(.35,.41,2.5), p + Vector3(-.175,.17,0))
		else:
			_shape(fixed, bounds.size, bounds.get_center())
	for side in [-1, 1]:
		_shape(fixed, Vector3(10, .8, 4), DECK + Vector3(side * 10., -.4, 0))


# Partition the authored arch along its polygon edges. Each trapezoid
# becomes one convex body at failure, with the rail above it still attached.
func _arch_blocks() -> void:
	var contour := PackedVector2Array([Vector2(-5, -4.75)])
	for i in 17:
		var theta := PI * i / 16.
		contour.append(Vector2(-3.8 * cos(theta), 3.8 * sin(theta) - 4.75))
	contour.append(Vector2(5, -4.75))
	for i in contour.size() - 1:
		var a := contour[i]
		var b := contour[i+1]
		var width := b.x - a.x
		var middle := (a.x+b.x) * .5
		var profile := PackedVector2Array([a, b, Vector2(b.x, 0), Vector2(a.x, 0)])
		var piece := RigidBody3D.new()
		piece.freeze = true
		piece.position = DECK + Vector3.RIGHT * middle
		add_child(piece)
		var block := MeshInstance3D.new()
		block.mesh = castle._solids.extrude(profile, 4.)
		block.material_override = castle._finish.paint.granite
		block.position.x = -middle
		piece.add_child(block)
		var hull := CollisionShape3D.new()
		hull.shape = block.mesh.create_convex_shape()
		hull.position = block.position
		piece.add_child(hull)
		piece.mass = (block.mesh.get_meta("solid_m3") + width * 1.06) * DEAD_DENSITY
		for side in [-1, 1]:
			var p := Vector3(0, .5, 1.73 * side)
			_box(piece, p, Vector3(width, 1, .53), "pale")
			_shape(piece, Vector3(width, 1, .53), p)
			_box(piece, p + Vector3.UP * .52, Vector3(width, .18, .63), "tar")
		stones.append(piece)
	for id in MEMBERS:
		parts[id].hide()


func _release() -> bool:
	# Crushing the last narrow ledge leaves a single off-centre support.
	# Retire the falling span and its rails together in the committed graph.
	if capital.volume.edit(0, 1, Vector3(-.2,.5,0), Vector3(.25,.54,1.5), Vector3.ZERO, 1, null) <= 0:
		return false
	var changes := {"Capital2": capital}
	if not structure.stage_preview(changes, 0):
		return false
	var contact_lost := false
	for key in structure._preview.patches:
		var edge: Dictionary = structure._links[key]
		if structure.ids[edge.to] == "Span1":
			contact_lost = structure._preview.patches[key].is_empty()
	if not contact_lost or not structure.preview_releases(changes).is_empty():
		return false
	for id in MEMBERS:
		var node := _field(id)
		if not node or node.volume.edit(0, 1, Vector3.ZERO, Vector3.ONE * 12., Vector3.ZERO, 1, null) <= 0 \
				or node.volume.solid_count() != 0:
			return false
		changes[id] = node
	if not structure.stage_preview(changes, 0) or not structure.commit_preview(changes):
		return false
	if not structure.waves().is_empty() or not structure.span_inputs("Span1", DEAD_DENSITY).is_empty():
		return false
	bearing_block.free()
	for piece in stones:
		piece.freeze = false
	cargo.freeze = false
	cargo.linear_velocity = Vector3.RIGHT * SPEED
	report.released = tick
	return true


func _bridge_setup() -> bool:
	actor.free()
	pool.free()
	var sky := Atmosphere.new()
	add_child(sky)
	sky.setup(true)
	var field := VoxelGeneratorFjord.new()
	field.seed = 731
	add_child(castle)
	castle.setup(field)
	_terrain(field, sky)
	var terrain := get_child(-1) as MeshInstance3D
	terrain.create_trimesh_collision()
	add_child(camera)
	camera.current = true
	camera.fov = 43.
	var materials := {}
	var names := ["stone","wood","brick","concrete","metal","glass"]
	for child in castle.get_children():
		if child.has_meta("destructible"):
			parts[child.name] = child
			materials[child.name] = 1 + names.find(child.get_meta("destructible"))
	structure.build(parts, materials)
	if trial != "intact" and not _notch():
		return false
	inputs = structure.span_inputs("Span1", DEAD_DENSITY)
	if inputs.is_empty() or inputs.supports != PackedStringArray(["Capital1", "Capital2"]):
		return false
	report.seats = []
	report.loads = []
	for v in inputs.seats:
		report.seats.append([v.x, v.z, v.w])
	for v in inputs.loads:
		report.loads.append([v.x, v.z, v.w])
	_abutments()
	_arch_blocks()
	_carriage()
	report.cargo_kg = cargo.mass
	report.pieces = stones.size()
	return true


func _crossing() -> bool:
	if tick == RESTORE_TICK and trial == "reload":
		report.restored = _restore_seat()
		if not report.restored:
			return false
	if report.released >= 0:
		return true
	var travelled := clampf((tick - 24.) / 60., 0., 3.) * SPEED
	cargo.position = DECK + Vector3(-4.25 + travelled, 1.12, 0)
	for wheel in wheels:
		wheel.rotation.z = -travelled / .51
	var point := cargo.position
	var result := structure.span_reactions(inputs, Vector4(point.x, point.y, point.z, cargo.mass))
	if result.is_empty():
		return false
	report.steps.append([tick, cargo.position.x, result.forces_n[0], result.forces_n[1],
		result.pressure_pa[0], result.pressure_pa[1], result.unbalanced_nm])
	if result.overloaded != Vector2i.ZERO:
		return result.overloaded == Vector2i(0, 1) and result.unbalanced_nm > 0. and _release()
	return true


func _bridge_view(t: int) -> void:
	var move := smoothstep(0., 220., t)
	var down := smoothstep(165., 278., t)
	var focus := DECK + Vector3(-1.2 + 2.4 * move, -.95 - 4.75 * down, 0)
	camera.position = focus + Vector3(-7. + 10. * move, 10.2 - 3.5 * move + down * 2., 11.6 + 4. * down)
	camera.look_at(focus)


func _bridge_connect() -> bool:
	var port := int(OS.get_environment("RV_GALLERY_PORT")) if OS.has_environment("RV_GALLERY_PORT") else 42910
	if socket.connect_to_host("127.0.0.1", port) != OK:
		get_tree().quit(2)
		return false
	var until := Time.get_ticks_msec() + 12000
	while socket.get_status() != StreamPeerTCP.STATUS_CONNECTED or socket.get_available_bytes() < 2:
		socket.poll()
		if Time.get_ticks_msec() > until:
			get_tree().quit(2)
			return false
		await get_tree().process_frame
	return true


func _run() -> void:
	if not await _bridge_connect():
		return
	trial = ROUTES[socket.get_u8()]
	film = socket.get_u8() == 1
	Engine.max_physics_steps_per_frame = 1
	report = {"platform": OS.get_name(), "trial": trial, "restored": false,
		"steps": [], "drop": [], "released": -1, "errors": []}
	if not _bridge_setup():
		push_error("Bridge assembly failed")
		get_tree().quit(2)
		return
	for t in 300:
		await get_tree().physics_frame
		tick = t
		if not _crossing():
			push_error("Invalid bridge state at tick %d" % tick)
			get_tree().quit(2)
			return
		_bridge_view(t)
		report.drop.append(roundi((DECK.y - stones[9].position.y) * 1000.))
		if film and t % 2 == 0:
			if OS.get_name() == "macOS":
				RenderingServer.force_draw(false, 1./60.)
			else:
				await RenderingServer.frame_post_draw
			_send(t, get_viewport().get_texture().get_image().save_jpg_to_buffer(.94))
	_send(-1, JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	get_tree().quit(int(not report.errors.is_empty()))
