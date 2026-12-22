extends "res://tools/gallery.gd"
## Four editable volumes share one falling host until a joint fails.
const Landing = preload("res://addons/rivenfjord/landing.gd")
const FRAMES := 210
const CASES := ["legacy", "soft", "hard", "timber", "brick", "mortar", "weak"]
const CENTRE := .5
const SPAN := Vector3(8, 1, 2)

class Section extends Node3D:
	var layer := 8
	var material_id: int
	var volume := RivenVolume.new()
	var finish: Material

	func material_for(_slot: int) -> Material:
		return finish

	func release_only() -> bool:
		return false


var material := 2
var gap := 2.25
var joint := Landing.new()
var sources := {}
var pieces := []


func _resolve(id: String) -> Dictionary:
	var source: Section = sources[id]
	return {"volume":source.volume, "materials":source.material_for, "layer":8}


func _span() -> bool:
	actor.free()
	_harbour([CENTRE-3., CENTRE+3.])
	add_child(pool)
	pool.lifetime = 0
	pool.structural_bias = .005
	pool.max_bodies = 4
	pool.failed.connect(_error)
	var batches := []
	var mesh := castle._solids.box(Vector3(2, 1, 2))
	for i in 4:
		var part := Section.new()
		var id := "Block%d" % i
		sources[id] = part
		pool.substrates[id] = material
		part.position = Vector3(CENTRE + i*2 - 3, SOFFIT + .5 + gap, 0)
		part.material_id = material
		part.finish = castle._finish.paint.brick if material == 3 else castle._finish.paint.oak
		add_child(part)
		if not part.volume.prepare(mesh, Vector3.ONE, .125, 1, false, false) or part.volume.poll() != 1:
			return false
		var batch := pool.stage([part.volume.fork_edit()], part, id, 0)
		if not batch:
			return false
		batch.jobs[0].joints = PackedInt32Array([i+1] if i < 3 else [])
		batches.append(batch)
	for batch in batches:
		while not batch.ready() and not batch.cancelled:
			await get_tree().process_frame
		if batch.cancelled:
			return false
		pieces.append(batch.bodies[0])
	if not pool.publish_all(batches, [pieces]):
		return false
	for i in pieces.size():
		var trim := Node3D.new()
		pieces[i].set_detail(trim)
		for edge in [-1, 1]:
			var x: float = edge * .92
			var seam := i if edge > 0 else i-1
			var metal := "iron" if seam == 0 and trial == "weak" else "copper"
			_box(trim, Vector3(x,0,0), Vector3(.105,1.025,2.025), metal)
			for y in [-.31, .31]:
				_box(trim, Vector3(x,y,1.027), Vector3(.064,.064,.035), "iron")
	var strengths := PackedFloat32Array([.15 if trial == "weak" else 1., 1., 1.])
	return joint.attach(pieces[0].assembly, piers, SPAN, material, strengths, trial != "legacy")


func _links() -> Array:
	var links := []
	for i in 3:
		if is_instance_valid(pieces[i].assembly) and pieces[i].assembly == pieces[i+1].assembly:
			links.append(i)
	return links


func _run() -> void:
	var args := OS.get_cmdline_user_args()
	var probe := "--landing-audit" in args
	trial = "hard"
	if probe:
		if socket.connect_to_host("127.0.0.1", 42910) != OK:
			get_tree().quit(2)
			return
		var deadline := Time.get_ticks_msec() + 10000
		while socket.get_status() != StreamPeerTCP.STATUS_CONNECTED or socket.get_available_bytes() < 2:
			socket.poll()
			if Time.get_ticks_msec() > deadline:
				get_tree().quit(2)
				return
			OS.delay_msec(1)
		var index := socket.get_u8()
		if index >= CASES.size():
			get_tree().quit(2)
			return
		trial = CASES[index]
		film = socket.get_u8() == 1
	else:
		for mode in CASES:
			if "--" + mode in args:
				trial = mode
	material = 3 if trial in ["brick", "mortar"] else 2
	if trial in ["mortar","soft"]:
		gap = .03
	elif trial in ["timber","brick","weak"]:
		gap = .35
	if not await _span():
		_error("Landing assembly rejected")
		get_tree().quit(2)
		return
	var first := Engine.get_physics_frames()
	report = {"trial":trial, "gap":gap, "material":material, "platform":OS.get_name(),
		"godot":Engine.get_version_info().string, "solver":get_world_3d().direct_space_state.get_class(),
		"revision":VoxelEngine.get_version_git_hash(), "changes":[], "heights":[], "errors":report.errors}
	var last := []
	report.initial_mass = pieces[0].assembly.mass
	for i in FRAMES:
		var links := _links()
		if last != links:
			report.changes.append([i, links])
			last = links
		var heights := []
		for part in pieces:
			heights.append(part.to_global(part.center_of_mass).y)
		report.heights.append(heights)
		if Engine.get_physics_frames() != first + i:
			_error("Clock drift")
			break
		if film and i % 2 == 0:
			await RenderingServer.frame_post_draw
			_send(i, get_viewport().get_texture().get_image().save_jpg_to_buffer(.9))
		await get_tree().process_frame
	for hit in joint.events:
		hit.tick -= first
	report.events = joint.events
	report.splits = pool.stats().splits
	report.samples = 0
	for part in pool.members():
		report.samples += part.volume.solid_count()
	var saved := pool.snapshot()
	if saved.size() != 4 or not pool.restore(saved, _resolve):
		_error("Cannot restore landing")
	else:
		pieces = pool.members()
		report.restored = _links()
		report.restored_samples = 0
		report.restored_mass = 0.
		for part in pieces:
			report.restored_samples += part.volume.solid_count()
			report.restored_mass += part.mass
		if report.restored != last or report.restored_samples != report.samples \
				or not is_equal_approx(report.restored_mass, report.initial_mass):
			_error("Joint topology changed on reload")
	print("LANDING ", trial, " ", report.changes, " ", joint.events, " ", report.heights[-1])
	if joint.events.is_empty() or report.samples != 8192:
		_error("Missing landing or material")
	if probe:
		_send(-1, JSON.stringify(report).to_utf8_buffer())
		await get_tree().process_frame
	get_tree().quit(int(not report.errors.is_empty()))
