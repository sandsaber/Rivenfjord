extends "res://tools/shift_lab.gd"
## Shared capture driver for the unmodified D10 and E1 native libraries.
const TRIALS := ["mine", "castle", "town"]
const CUT_TIMES := [30, 66, 102, 138]
const Stage = preload("res://tools/room_stage.gd")
const Bake = preload("res://tools/room_bake.gd")
const Structure = preload("res://fortress/structure.gd")
const Citadel = preload("res://fortress/citadel.gd")
var stage: Stage
var tower := {}
var structure: Structure
var gone := {}
var roof_body: RigidBody3D
var roof_start := Vector3.ZERO
var removed := PackedInt32Array()


func _start() -> void:
	var request := await _request()
	if request.x < 0:
		return
	var trial: String = TRIALS[request.x]
	report = {"platform": OS.get_name(), "trial": trial, "events": [], "drop": [], "failed": false}
	Engine.max_physics_steps_per_frame = 1
	if trial == "mine":
		setup()
		report.failed = not _sync(46, false)
	elif trial == "town":
		camera.free()
		var bake := Bake.new()
		if not bake.bake():
			get_tree().quit(2)
			return
		stage = Stage.new()
		add_child(stage)
		stage.setup(bake)
	else:
		_castle()
	for i in 6:
		await get_tree().physics_frame
	for t in 240:
		await get_tree().physics_frame
		var cut := CUT_TIMES.find(t)
		var drop := 0.
		match trial:
			"mine":
				if t % 2 == 0:
					_mine_step(t, cut)
				drop = 3.2 - last[3]*.001
			"castle":
				if cut >= 0:
					_break_post(cut)
				var target := Vector3(-68., 38., -66.)
				var angle := -.78 + .98*smoothstep(0., 210., t)
				camera.position = target + Vector3(23.*sin(angle), 3.2, -23.*cos(angle))
				camera.look_at(target)
				drop = roof_start.y - roof_body.position.y
			"town":
				if cut >= 0:
					removed.append(cut)
					var waves := RivenVolume.support_waves(5, PackedInt32Array([0,1,2,3]),
							PackedInt32Array([0,4,1,4,2,4,3,4]), removed)
					var detached: bool = waves.size() == 1 and waves[0] == PackedInt32Array([4])
					stage.release(cut, detached)
					report.events.append([cut, int(detached)])
				stage.view(roundi(t*1.86))
				drop = -stage.upper.position.y
		if t % 2 == 0:
			report.drop.append(roundi(1000.*drop))
			if request.y == 1:
				if OS.get_name() == "macOS":
					RenderingServer.force_draw(false, 1./60.)
				else:
					await RenderingServer.frame_post_draw
				_send(t, get_viewport().get_texture().get_image().save_jpg_to_buffer(.94))
	if trial == "mine":
		report.snapshot = Store.digest(mine)
	_send(-1, JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	get_tree().quit(int(report.failed))


func _mine_step(t: int, cut: int) -> void:
	# Two half-width cuts per post. One surviving column pair still holds.
	if cut >= 0:
		var x: int = [3, 4, 11, 12][cut]
		var count := mine.dig(Vector3i(x,1,47), Vector3i(x+1,9,49))
		report.events.append([count, clock+1])
		if not _publish():
			report.failed = true
	if not _step():
		report.failed = true
		return
	_display()
	report.release = last[2]
	camera.position = Vector3(3.2+.65*sin(t*.022), 1.65, 13.45+.35*smoothstep(0.,138.,t))
	camera.look_at(Vector3(3.2, 2.35-1.10*smoothstep(138.,190.,t), 19.2))


func _castle() -> void:
	var sky := preload("res://art/atmosphere.gd").new()
	add_child(sky)
	sky.setup(true)
	var citadel := Citadel.new()
	add_child(citadel)
	citadel.setup(VoxelGeneratorFjord.new())
	var materials := {}
	var names := ["stone", "wood", "brick", "concrete", "metal", "glass"]
	for child in citadel.get_children():
		if child.has_meta("destructible"):
			var id := String(child.name)
			tower[id] = child
			materials[id] = 1 + names.find(child.get_meta("destructible"))
	structure = Structure.new()
	structure.build(tower, materials)
	report.nodes = structure.ids.size()
	report.links = structure._surviving_links().size()/2
	report.failed = not structure.waves().is_empty()
	add_child(camera)
	camera.current = true
	camera.fov = 51.
	# Keep the real roof and spire together. Simple proxy shapes isolate
	# the release decision from subsequent fracture and contact damage.
	var deck := StaticBody3D.new()
	add_child(deck)
	deck.position = Vector3(-68., 33.83, -66.)
	_box(deck, Vector3(7., .4, 7.))
	roof_start = Vector3(-68., 38.23, -66.)
	roof_body = RigidBody3D.new()
	roof_body.freeze = true
	add_child(roof_body)
	roof_body.position = roof_start
	_box(roof_body, Vector3(6., .4, 6.))
	for id in ["RavenEaves", "RavenSpire"]:
		tower[id].reparent(roof_body)


func _box(body: PhysicsBody3D, size: Vector3) -> void:
	var shape := BoxShape3D.new()
	shape.size = size
	var collider := CollisionShape3D.new()
	collider.shape = shape
	body.add_child(collider)


func _break_post(index: int) -> void:
	var id := "RavenStave%d" % index
	gone[id] = true
	tower[id].visible = false
	var waves := structure._waves_for(structure._surviving_links(), gone)
	var labels := []
	for wave: PackedInt32Array in waves:
		var group := []
		for member in wave:
			group.append(structure.ids[member])
		labels.append(group)
	report.events.append(labels)
	if not waves.is_empty():
		roof_body.freeze = false
