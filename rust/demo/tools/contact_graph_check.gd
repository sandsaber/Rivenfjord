extends SceneTree
## Contact queries use the committed fields of each endpoint, while a
## proposed publication sees all its candidate fields together.
const Structure = preload("res://fortress/structure.gd")
const Citadel = preload("res://fortress/citadel.gd")
const Body = preload("res://addons/rivenfjord/debris_body.gd")
const Debris = preload("res://addons/rivenfjord/debris.gd")

class Candidate extends Node3D:
	var volume: RivenVolume

	func substrate() -> int:
		return 1

var pieces := {}
var graph := Structure.new()
var failures := 0


func _check(ok: bool, label: String) -> void:
	if not ok:
		failures += 1
		push_error(label)
	else:
		print("PASS ", label)


func _initialize() -> void:
	_run.call_deferred()


func _piece(id: String, p: Vector3, parents: Array[String]) -> void:
	var node := MeshInstance3D.new()
	var mesh := BoxMesh.new()
	mesh.size = Vector3.ONE * 2
	node.mesh = mesh
	root.add_child(node)
	node.global_position = p
	if parents.is_empty():
		node.set_meta("foundation", true)
	else:
		node.set_meta("supports", PackedStringArray(parents))
	pieces[id] = node


func _volume(id: String) -> RivenVolume:
	var volume := RivenVolume.new()
	if not volume.prepare(pieces[id].mesh, Vector3.ONE, 0.25, 2, false, false) or volume.poll() != 1:
		_check(false, "prepare " + id)
		return null
	return volume


func _cut(id: String) -> Candidate:
	var candidate := Candidate.new()
	root.add_child(candidate)
	candidate.global_transform = pieces[id].global_transform
	candidate.volume = _volume(id)
	if not candidate.volume or candidate.volume.edit(0, 1, Vector3.UP, Vector3(1.5, 0.5, 1.5),
			Vector3.ZERO, 1, null) <= 0:
		_check(false, "cut contact " + id)
		return null
	return candidate


func _batch(id: String, impact: bool, depth: int) -> Debris.Batch:
	var volume := _volume(id)
	if not volume:
		return null
	var body := Body.new()
	root.add_child(body)
	body.global_transform = pieces[id].global_transform
	body.source_id = id
	body.generation = depth
	body.volume = volume
	var batch := Debris.Batch.new()
	batch.bodies.append(body)
	batch.jobs.append({"impact_hull": impact})
	return batch


func _cold_citadel() -> void:
	var citadel := Citadel.new()
	root.add_child(citadel)
	citadel.setup(VoxelGeneratorFjord.new())
	var sources := {}
	var materials := {}
	var names := ["stone", "wood", "brick", "concrete", "metal", "glass"]
	for child in citadel.get_children():
		if child.has_meta("destructible"):
			var id := String(child.name)
			sources[id] = child
			materials[id] = 1 + names.find(child.get_meta("destructible"))
	var cold := Structure.new()
	var start := Time.get_ticks_usec()
	cold.build(sources, materials)
	print("Cold graph ms=", (Time.get_ticks_usec() - start) * 0.001,
		" actors=", sources.size(), " links=", cold._links.size())
	_check(not sources.is_empty() and not cold._surviving_links().is_empty()
		and cold.unsupported_groups().is_empty(), "intact citadel has a load path to every actor")
	var unbaked := true
	for entry in cold._cold.values():
		unbaked = unbaked and entry[0] != null and not entry[0].is_ready()
	_check(unbaked, "cold contact graph needs no volume bakes")
	var independent := cold.release_sets(["Pier1", "RavenBase", "Pier2", "NorthFoot1"])
	_check(independent.size() == 3, "independent roots have separate publication sets")
	var paired := false
	for group in independent:
		if "Pier1" in group.roots:
			paired = "Pier2" in group.roots and group.affected.has("Span1") and group.roots.size() == 2
	_check(paired, "a shared span has exactly one decision")
	_check(cold.release_sets(["Pier0", "Pier2", "Pier1"]).size() == 1, "overlap is transitive")
	_check(cold.release_sets(["Raven", "RavenBase"]).size() == 1, "direct edits on dependent and root share a plan")
	citadel.free()


func _incremental(f: Candidate, g: Candidate) -> void:
	var changes := {"G": g, "F": f}
	var initial_loads := graph.carried(1.0)
	var initial_states := graph._states.duplicate()
	var initial_patches := []
	for edge in graph._links:
		initial_patches.append(edge.patches)
	var ready := false
	var yields := 0
	var unchanged := true
	for step in 16:
		ready = graph.stage_preview(changes, 1)
		unchanged = unchanged and graph.unsupported_groups().is_empty() \
			and graph.carried(1.0) == initial_loads and graph._states == initial_states
		for i in graph._links.size():
			unchanged = unchanged and is_same(graph._links[i].patches, initial_patches[i])
		if ready:
			break
		unchanged = unchanged and not graph.preview_ready(changes)
		yields += 1
	_check(ready and yields >= 2, "tiny preview budget yields and makes progress")
	_check(unchanged, "partial and ready previews leave every committed link and field intact")
	if not ready:
		return
	_check(graph.preview_ready(changes) and not graph.preview_ready({"F": f})
		and graph.preview_ready(changes), "preflight is ready only for the exact root set")
	var measured: Dictionary = graph._preview.patches.duplicate()
	var groups := graph.preview_groups(changes)
	_check(groups == [["A", "B"], ["C", "D"]], "incremental preview contains all waves")
	groups[0].clear()
	_check(graph.preview_groups(changes) == [["A", "B"], ["C", "D"]], "cached groups are isolated from callers")
	_check(graph.commit_preview(changes), "commit ready preview")
	var reused := true
	for link in measured:
		reused = reused and is_same(graph._links[link].patches, measured[link])
	_check(reused and graph.unsupported_groups() == [["A", "B"], ["C", "D"]],
		"commit installs the exact measured patches and both root states")
	_check(is_equal_approx(graph._relative_masses[graph._index["F"]], f.volume.relative_mass(1))
		and is_equal_approx(graph._relative_masses[graph._index["G"]], g.volume.relative_mass(1)),
		"commit installs both measured root masses")
	_check(graph._preview == null and not graph.preview_ready(changes) and not graph.commit_preview(changes),
		"a preview can be committed once")
	graph.clear()
	graph.stage_preview(changes, 1)
	graph.discard_preview()
	_check(not graph.commit_preview(changes) and graph.unsupported_groups().is_empty(), "discard partial preview")
	_check(graph.stage_preview(changes, 0), "restage full preview")
	_check(not graph.commit_preview({"F": f}) and graph.unsupported_groups().is_empty(), "reject different root set")
	_check(graph.stage_preview(changes, 0), "stage before a second cut")
	_check(f.volume.edit(0, 1, -Vector3.UP * 0.5, Vector3.ONE * 0.3,
		Vector3.ZERO, 1, null) > 0, "change a staged field revision")
	_check(not graph.preview_ready(changes) and not graph.commit_preview(changes)
		and graph.unsupported_groups().is_empty(), "reject stale field revision")
	_check(graph.stage_preview(changes, 0), "restage after second cut")
	graph.update_contacts("F", f)
	_check(not graph.commit_preview(changes) and graph.unsupported_ids() == ["A", "B"],
		"ordinary publication discards preview")
	_check(graph.stage_preview({"G": g}, 0), "stage before reset")
	graph.clear()
	_check(not graph.commit_preview({"G": g}) and graph.unsupported_groups().is_empty(), "clear discards preview")
	_check(graph.stage_preview(changes, 0), "stage before rebuild")
	graph.build(pieces)
	_check(not graph.commit_preview(changes) and graph.unsupported_groups().is_empty(), "build discards preview")
	var gone := _cut("G")
	if gone:
		_check(gone.volume.edit(0, 1, Vector3.ZERO, Vector3.ONE * 3, Vector3.ZERO, 1, null) > 0
			and gone.volume.solid_count() == 0, "remove a complete source")
		_check(graph.stage_preview({"G": gone}, 0) and not graph.is_gone("G"),
			"preview keeps removed flag private")
		_check(graph.commit_preview({"G": gone}) and graph.is_gone("G") and graph.unsupported_ids() == ["C", "D"],
			"commit removes the root from support and from falling groups")
		graph.clear()
	var freed := _cut("G")
	if freed:
		var doomed := {"G": freed}
		_check(graph.stage_preview(doomed, 0), "stage actor before free")
		freed.free()
		_check(not graph.commit_preview(doomed) and graph.unsupported_groups().is_empty(), "free invalidates preview")


func _parallel_patches() -> void:
	var post := Candidate.new()
	root.add_child(post)
	post.volume = _volume("F")
	var changes := {"F": post}
	var initial := graph.contact_revision()
	var top := Vector3.UP
	var strip := Vector3(.35, .5, 1.5)
	var side := Vector3(.8, .5, 1.5)
	_check(post.volume.edit(0, 1, top, strip, Vector3.ZERO, 1, null) > 0
		and graph.stage_preview(changes, 0, initial) and graph.commit_preview(changes)
		and graph._links[0].patches.size() == 2, "one joint has two separated bearings")
	var both := graph.contact_revision()
	_check(post.volume.edit(0, 1, top - Vector3.RIGHT * .6, side, Vector3.ZERO, 1, null) > 0
		and graph.stage_preview(changes, 0, both) and graph.preview_releases(changes).is_empty()
		and graph.commit_preview(changes) and graph._links[0].patches.size() == 1
		and graph.waves().is_empty(), "one remaining patch still holds both storeys")
	var last := graph.contact_revision()
	_check(post.volume.edit(0, 1, top + Vector3.RIGHT * .6, side, Vector3.ZERO, 1, null) > 0
		and graph.stage_preview(changes, 0, last)
		and not graph.stage_preview(changes, 0, both) and graph.preview_ready(changes),
		"stale patch revision cannot replace a current preview")
	var expected := [PackedInt32Array([1]), PackedInt32Array([2])]
	_check(graph.preview_releases(changes) == expected and graph.commit_preview(changes)
		and graph._links[0].patches.is_empty() and not graph.is_gone("F"),
		"the last patch releases two waves while both endpoints survive")
	_check(graph.stage_preview(changes, 0) and graph.preview_releases(changes).is_empty()
		and graph.preview_groups(changes) == [["A", "B"]], "retry preserves pending work without new releases")
	graph.clear()
	_check(not graph.stage_preview(changes, 0, initial) and graph.waves().is_empty(),
		"reset invalidates the first revision despite identical contacts")
	post.free()


func _source_cache() -> void:
	var mesh: Mesh = pieces.F.mesh
	var source := graph.preparation_source(mesh, Vector3.ONE, "F")
	_check(source != null and not source.is_ready(), "contact input has no eager voxel field")
	_check(not graph.preparation_source(mesh, Vector3.ONE * 2, "F")
		and not graph.preparation_source(pieces.A.mesh, Vector3.ONE, "F"), "reject a different scale or resource")
	var field := source.fork_preparation(0.25, 2, false, true)
	_check(field != null, "dispatch immutable geometry")
	if not field:
		return
	var status := field.poll_wait(50000)
	while status == 0:
		await process_frame
		status = field.poll_wait(50000)
	var direct := _volume("F")
	_check(status == 1 and direct and direct.stats().cache_hit and field.prepared_data() == direct.prepared_data()
		and field.delta() == direct.delta(), "prepared field and archive match direct extraction")
	_check(not source.is_ready() and not field.fork_preparation(0.25, 2, false, false),
		"only an immutable contact input can start a bake")
	mesh.emit_changed()
	_check(not graph.preparation_source(mesh, Vector3.ONE, "F"), "a changed mesh invalidates its bake input")
	graph.build(pieces)


func _run() -> void:
	print("Backend ", root.world_3d.direct_space_state.get_class())
	_piece("F", Vector3.ZERO, [])
	_piece("A", Vector3.UP * 2, ["F"])
	_piece("B", Vector3.UP * 4, ["A"])
	_piece("G", Vector3.RIGHT * 6, [])
	_piece("C", Vector3(6, 2, 0), ["G"])
	_piece("D", Vector3(6, 4, 0), ["C"])
	graph.build(pieces)
	await _source_cache()
	_parallel_patches()
	_check(graph.unsupported_groups().is_empty(), "initial supports")
	var f := _cut("F")
	var g := _cut("G")
	if not f or not g:
		quit(1)
		return
	_incremental(f, g)
	var candidate := graph.preview_groups({"G": g, "F": f})
	_check(candidate == [["A", "B"], ["C", "D"]], "preview all waves in stable groups")
	_check(graph.unsupported_groups().is_empty(), "preview restores committed state")
	graph.update_contacts("F", f)
	_check(graph.unsupported_ids() == ["A", "B"], "flattened committed group")
	var old := graph.carried(1.0)
	_check(f.volume.edit(2, 1, Vector3.UP, Vector3.ONE * 2, Vector3.ZERO, 1, null) > 0, "repair anchor")
	_check(graph.preview_groups({"F": f}).is_empty(), "repair preview restores contact")
	_check(graph.unsupported_ids() == ["A", "B"] and graph.carried(1.0) == old, "repair preview does not leak")
	graph.update_contacts("F", f)
	_check(graph.unsupported_groups().is_empty(), "committed repair")
	var a := _batch("A", false, 1)
	var b := _batch("B", false, 1)
	var c := _batch("C", false, 0)
	var d := _batch("D", true, 0)
	if not a or not b or not c or not d:
		quit(1)
		return
	var groups := graph.body_groups({"D": d, "C": c, "B": b, "A": a})
	_check(groups.size() == 1 and groups[0] == [a.bodies[0], b.bodies[0]],
		"gravity children join even on secondary release, impact children stay independent")
	_check(a.jobs[0].joints == PackedInt32Array([1]) and b.jobs[0].joints.is_empty()
		and not d.jobs[0].has("joints"), "only measured bonds reach the corresponding member jobs")
	_check(a.bodies[0].volume.edit(0, 1, Vector3.UP, Vector3(1.5, 0.5, 1.5),
		Vector3.ZERO, 1, null) > 0, "cut detached joint")
	_check(graph.body_groups({"A": a, "B": b}).is_empty(), "severed bodies stay independent")
	_check(not a.jobs[0].has("joints") and not b.jobs[0].has("joints"), "replanning removes stale bonds")
	graph.clear()
	_check(graph.unsupported_groups().is_empty(), "clear restores source graph")
	_cold_citadel()
	print("CONTACT_GRAPH_FAILURES ", failures)
	quit(int(failures > 0))
