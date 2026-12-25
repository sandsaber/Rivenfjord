extends "res://tools/portability.gd"
## Keep every post in the graph. The last missing interface frees the roof.
const ROUTES := ["full", "restore"]
const SAVE := "user://contact-replay.bin"
var posts := {}
var dynamic := false
var previous: RefCounted

class Post extends Node3D:
	var volume: RivenVolume

	func substrate() -> int:
		return 2


func _post(id: String) -> Post:
	var part: MeshInstance3D = tower[id]
	var post := Post.new()
	add_child(post)
	post.global_transform = structure._cold[id][1]
	post.volume = RivenVolume.new()
	if not post.volume.prepare(part.mesh, Vector3.ONE, Structure.CONTACT_PITCH, 2, true, false) \
			or post.volume.poll() != 1:
		post.free()
		return null
	return post


func _restore() -> bool:
	var file := FileAccess.open(SAVE, FileAccess.WRITE)
	if not file:
		return false
	for id in posts:
		var data: PackedByteArray = posts[id].volume.delta()
		file.store_32(data.size())
		file.store_buffer(data)
	file.close()
	var old := structure.contact_revision()
	structure.clear()
	file = FileAccess.open(SAVE, FileAccess.READ)
	if not file:
		return false
	for id in posts:
		var next := _post(id)
		var data := file.get_buffer(file.get_32())
		if not next or data.is_empty() or not next.volume.restore_delta(data):
			return false
		posts[id].free()
		posts[id] = next
		structure.update_contacts(id, next)
	file.close()
	DirAccess.remove_absolute(ProjectSettings.globalize_path(SAVE))
	return not structure.stage_preview(posts, 0, old) and structure.waves().is_empty() \
		and structure._surviving_links().size() == 394


func _cut_post(index: int) -> bool:
	var id := "RavenStave%d" % index
	var post := _post(id)
	if not post:
		return false
	var count := post.volume.edit(0, 1, Vector3(0, 1, 0), Vector3(1, 1.5, 1),
		Vector3.ZERO, 2, null)
	if count <= 0 or post.volume.solid_count() <= 0:
		return false
	var changes := {id: post}
	var waves: Array
	var measured: int
	if dynamic:
		var current := structure.contact_revision()
		if previous and structure.stage_preview(changes, 0, previous):
			return false
		if not structure.stage_preview(changes, 0, current):
			return false
		measured = structure._preview.patches.size()
		waves = structure.preview_releases(changes)
		var groups := structure.preview_groups(changes)
		if groups != ([["RavenEaves", "RavenSpire"]] if index == 3 else []):
			return false
		if not structure.commit_preview(changes) or structure.contact_revision() == current:
			return false
		previous = current
		if not structure.stage_preview(changes, 0) or not structure.preview_releases(changes).is_empty():
			return false
		structure.discard_preview()
	else:
		structure._install(id, post)
		for edge in structure._links:
			structure._measure(edge)
		measured = structure._links.size()
		waves = structure.waves()
	posts[id] = post
	var labels := []
	for wave: PackedInt32Array in waves:
		var names := []
		for member in wave:
			names.append(structure.ids[member])
		labels.append(names)
	var links := structure._surviving_links()
	var active := []
	for edge in structure._links:
		if not edge.patches.is_empty():
			active.append([edge.from, edge.to])
		elif not edge.original.is_empty():
			if structure.ids[edge.to] != "RavenEaves" or not posts.has(structure.ids[edge.from]):
				return false
	report.contacts.append(active)
	report.events.append([id, links.size()/2, measured, post.volume.solid_count(), labels])
	if not structure._removed.is_empty() or structure.waves() != waves:
		return false
	# Draw the surviving 1.5 m of timber and catch the falling proxy at its top.
	var timber: MeshInstance3D = tower[id]
	timber.scale.y = .375
	timber.position.y -= 1.25
	var stump := StaticBody3D.new()
	add_child(stump)
	stump.position = timber.global_position
	_box(stump, Vector3(.65, 1.5, .65))
	if not waves.is_empty():
		roof_body.freeze = false
	return true


func _start() -> void:
	var request := await _request()
	if request.x < 0:
		return
	dynamic = request.x == 1
	report = {"platform": OS.get_name(), "trial": ROUTES[request.x],
		"events": [], "contacts": [], "drop": [], "failed": false, "restored": false}
	Engine.max_physics_steps_per_frame = 1
	_castle()
	for i in 6:
		await get_tree().physics_frame
	for t in 240:
		await get_tree().physics_frame
		var cut := CUT_TIMES.find(t)
		if t == 84 and dynamic:
			report.restored = _restore()
			if not report.restored:
				report.failed = true
		if cut >= 0 and not _cut_post(cut):
			report.failed = true
		var target := Vector3(-68., 38.7, -66.)
		var angle := -.86 + 1.26*smoothstep(0., 224., t)
		camera.position = target + Vector3(21.*sin(angle), 1.8, -21.*cos(angle))
		camera.look_at(target)
		if t % 2 == 0:
			report.drop.append(roundi(1000.*(roof_start.y - roof_body.position.y)))
			if request.y == 1:
				if OS.get_name() == "macOS":
					RenderingServer.force_draw(false, 1./60.)
				else:
					await RenderingServer.frame_post_draw
				_send(t, get_viewport().get_texture().get_image().save_jpg_to_buffer(.94))
	_send(-1, JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	get_tree().quit(int(report.failed))
