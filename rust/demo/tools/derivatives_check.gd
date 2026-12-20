extends SceneTree
## Compare the staged worker result with the original body publication path.

const BUDGET := 12
const SUBSTRATE := 2
const DENSITY := 1600.0
const PITCH := 0.125
const SKIN := 0.08

var broken := false


func _initialize() -> void:
	_run.call_deferred()


func _check(ok: bool, message: String) -> void:
	if not ok:
		push_error(message)
		broken = true


func _wait(field: RivenVolume) -> bool:
	var status := field.poll_wait(50000)
	while status == 0:
		await process_frame
		status = field.poll_wait(50000)
	_check(status == 1, field.error_message())
	return status == 1


func _drain(field: RivenVolume) -> void:
	while field.tiles_left():
		field.take_tiles(8)


func _indices(arrays: Array) -> PackedInt32Array:
	return arrays[Mesh.ARRAY_INDEX] if arrays[Mesh.ARRAY_INDEX] is PackedInt32Array else PackedInt32Array()


func _surface_matches(indexed: Array, legacy: Array) -> bool:
	var indices := _indices(indexed)
	if not _indices(legacy).is_empty():
		return false
	var count: int = legacy[Mesh.ARRAY_VERTEX].size()
	var unique: int = indexed[Mesh.ARRAY_VERTEX].size()
	if count != (unique if indices.is_empty() else indices.size()):
		return false
	for channel in [Mesh.ARRAY_VERTEX, Mesh.ARRAY_NORMAL, Mesh.ARRAY_TANGENT,
			Mesh.ARRAY_COLOR, Mesh.ARRAY_TEX_UV, Mesh.ARRAY_TEX_UV2]:
		var a = indexed[channel]
		var b = legacy[channel]
		if a == null or b == null:
			if a != b:
				return false
			continue
		if a.size() == 0 and b.size() == 0:
			continue
		var stride := 4 if channel == Mesh.ARRAY_TANGENT else 1
		if a.size() != unique * stride or b.size() != count * stride:
			return false
		for i in count:
			var j := i if indices.is_empty() else indices[i]
			for c in stride:
				if a[j * stride + c] != b[i * stride + c]:
					return false
	return true


func _mesh_bytes(mesh: ArrayMesh) -> int:
	var bytes := 0
	for s in mesh.get_surface_count():
		var arrays := mesh.surface_get_arrays(s)
		var has_uv2: bool = arrays[Mesh.ARRAY_TEX_UV2] is PackedVector2Array and not arrays[Mesh.ARRAY_TEX_UV2].is_empty()
		var stride := 72 if has_uv2 else 64
		bytes += arrays[Mesh.ARRAY_VERTEX].size() * stride + _indices(arrays).size() * 4
	return bytes


func _compare_tiles(indexed: RivenVolume, legacy: RivenVolume, reduce := false) -> Dictionary:
	var welded := false
	var reduced := false
	_check(indexed.tiles_left() == legacy.tiles_left(), "Visual indexing changed tile count")
	while indexed.tiles_left() and legacy.tiles_left():
		var before := RivenVolume.worker_stats()
		var actual: Dictionary = indexed.take_tiles(1, true, true)[0] if reduce else indexed.take_tiles(1, true)[0]
		var middle := RivenVolume.worker_stats()
		var expected: Dictionary = legacy.take_tiles(1, true, true)[0] if reduce else legacy.take_tiles(1, true)[0]
		var after := RivenVolume.worker_stats()
		_check(actual.coord == expected.coord and actual.slots == expected.slots, "Visual indexing changed slots")
		var a: ArrayMesh = actual.mesh
		var b: ArrayMesh = expected.mesh
		if not a or not b:
			_check(a == b, "Visual indexing changed empty tile")
			continue
		_check(a.get_surface_count() == b.get_surface_count() and a.get_faces() == b.get_faces(),
			"Visual indexing changed expanded triangle positions or order")
		_check(actual.faces == expected.faces, "Static faces changed with visual indexing")
		if reduce:
			reduced = reduced or actual.faces.size() < a.get_faces().size()
		else:
			# The engine can quantize visual positions on upload. The raw
			# static faces already match the original publication exactly.
			_check(actual.faces.size() == a.get_faces().size(),
				"Default collision skipped original triangles")
		for s in mini(a.get_surface_count(), b.get_surface_count()):
			var arrays := a.surface_get_arrays(s)
			welded = welded or not _indices(arrays).is_empty()
			_check(_surface_matches(arrays, b.surface_get_arrays(s)),
				"Expanded UV, UV2, color, normal, tangent or position differs")
		_check(middle.taken_mesh_bytes - before.taken_mesh_bytes == _mesh_bytes(a)
			and after.taken_mesh_bytes - middle.taken_mesh_bytes == _mesh_bytes(b),
			"Indexed or original publication bytes differ from worker ledger")
	_drain(indexed)
	_drain(legacy)
	return {"welded": welded, "reduced": reduced}


func _visual_index_check() -> void:
	var box := BoxMesh.new()
	box.size = Vector3(4.0, 3.0, 1.0)
	var arrays := box.surface_get_arrays(0)
	var uv2 := PackedVector2Array()
	var colors := PackedColorArray()
	for uv: Vector2 in arrays[Mesh.ARRAY_TEX_UV]:
		uv2.append(uv * 0.5 + Vector2(0.1, 0.2))
		colors.append(Color(uv.x, uv.y, 0.6, 1.0))
	arrays[Mesh.ARRAY_TEX_UV2] = uv2
	arrays[Mesh.ARRAY_COLOR] = colors
	var source := ArrayMesh.new()
	source.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	var base := RivenVolume.new()
	if not base.prepare(source, Vector3.ONE, PITCH, 3, false, false):
		_check(false, base.error_message())
		return
	for mode in 2:
		for reduce in [false, true]:
			var field := base.fork_edit()
			_check(field.set_mode(mode), "Visual fixture mode rejected")
			field.invalidate_all()
			_check(field.edit(0, 0, Vector3(0.7, 0.0, 0.5), Vector3.ONE * 0.35,
				Vector3.ZERO, 1, null) > 0, "Visual fixture cut did not change")
			var legacy := field.fork_edit()
			_check(field.stage_publication(false, BUDGET, SUBSTRATE, DENSITY, SKIN)
				and field.rebuild(true, -1, 0, 0, []), "Indexed rebuild rejected")
			_check(legacy.rebuild(false, -1, 0, 0, []), "Legacy rebuild rejected")
			if not await _wait(field):
				return
			var result := _compare_tiles(field, legacy, reduce)
			_check(result.welded, "Staged worker did not index visual attributes")
			_check(not reduce or result.reduced, "Opt-in planar collision did not simplify")


func _body(field: RivenVolume, impact: bool, budget := BUDGET, substrate := SUBSTRATE,
		density := DENSITY, clearance := SKIN) -> Dictionary:
	var skin := minf(clearance, field.actual_pitch() * 0.32)
	if field.matches_source():
		skin = minf(skin, field.actual_pitch() * 0.20)
	return field.mass_boxes(budget, impact, substrate, density, skin)


func _compare(optimized: RivenVolume, reference: RivenVolume, impact: bool) -> void:
	var archive := optimized.delta()
	var expected := Marshalls.raw_to_base64(archive)
	_check(optimized.delta_base64() == expected and optimized.delta_base64() == expected,
		"Staged and repeated transport encoding differ from Godot")
	_check(reference.delta_base64() == expected and optimized.delta() == archive,
		"Encoding changed the ordinary field or binary API")
	_check(archive == reference.delta(), "Worker archive differs from the original archive")
	_check(optimized.matches_source() == reference.matches_source(), "Source match differs")
	_check(optimized.solid_count() == reference.solid_count(), "Solid samples differ")
	_check(_body(optimized, impact) == _body(reference, impact), "Worker body properties differ")
	# Any different request must still resolve the caller's exact inputs.
	_check(_body(optimized, not impact, 5, 1, 1200.0, 0.01)
		== _body(reference, not impact, 5, 1, 1200.0, 0.01), "Different body inputs reused stale data")
	_check(_body(optimized, impact, BUDGET, SUBSTRATE, 1500.0)
		== _body(reference, impact, BUDGET, SUBSTRATE, 1500.0), "Different density reused stale data")
	_check(_body(optimized, impact, BUDGET, SUBSTRATE, DENSITY, 0.01)
		== _body(reference, impact, BUDGET, SUBSTRATE, DENSITY, 0.01), "Different skin reused stale data")
	var restored := optimized.fork_delta(archive)
	_check(restored != null and not restored.stats().publication_derivatives, "Restore retained stale derivatives")
	if restored:
		_check(restored.delta() == archive and _body(restored, impact) == _body(reference, impact),
			"Derivative archive cannot restore the same body")


func _release(base: RivenVolume, kind: int) -> void:
	var field := base.fork_edit()
	if kind == 1:
		# A nick preserves connectivity while changing the surface.
		_check(field.edit(0, 0, Vector3(1.0, 0.0, 0.5), Vector3.ONE * 0.35,
			Vector3.ZERO, 1, null) > 0, "Partial fixture did not change")
	elif kind in [2, 3]:
		# A cut across the center frees two separate islands.
		_check(field.edit(0, 1, Vector3.ZERO, Vector3(0.35, 2.0, 2.0),
			Vector3.ZERO, 1, null) > 0, "Multiple-island fixture did not change")
	var reference := field.fork_edit()
	# Retain the left island in one case; in another, request the normal
	# generated visual for an otherwise whole unchanged release.
	var anchors: Array = [AABB(Vector3(-2.0, -2.0, -2.0), Vector3(1.5, 4.0, 4.0))] if kind == 3 else []
	_check(field.stage_publication(kind != 4, BUDGET, SUBSTRATE, DENSITY, SKIN), "Staging rejected")
	_check(field.rebuild(true, 0, 8, 1, anchors), "Release rejected")
	_check(field.delta_base64().is_empty(), "A worker result was exposed before polling")
	_check(reference.rebuild(false, 0, 8, 1, anchors), "Reference release rejected")
	if not await _wait(field):
		return
	_check(field.stats().publication_derivatives and not field.stats().publication_mass,
		"Parent publication derivatives unavailable")
	var branch := field.fork_edit()
	var encoded := Marshalls.raw_to_base64(reference.delta())
	_check(branch != null and branch.delta_base64() == encoded and field.delta_base64() == encoded,
		"Parent transport encoding changed")
	_check(branch.set_mode(1) and branch.delta_base64() != encoded
		and branch.delta_base64() == Marshalls.raw_to_base64(branch.delta())
		and field.delta_base64() == encoded, "Mode change reused a sibling's transport buffer")
	_check(not reference.stats().publication_derivatives, "Unconfigured rebuild staged work")
	_check(field.delta() == reference.delta() and field.solid_count() == reference.solid_count(),
		"Parent release state differs")
	_check((field.solid_count() > 0) == (kind == 3), "Expected support retention differs")
	_check(field.tiles_left() == reference.tiles_left(), "Parent mesh publication changed")
	_compare_tiles(field, reference)
	var parts := field.take_fragments()
	var originals := reference.take_fragments()
	_check(parts.size() == originals.size() and parts.size() == (2 if kind == 2 else 1),
		"Unexpected release split")
	for i in mini(parts.size(), originals.size()):
		var part: RivenVolume = parts[i]
		_check(part.stats().publication_derivatives and part.stats().publication_mass,
			"Missing fragment derivatives")
		_compare(part, originals[i], false)
		if kind == 0:
			_check(field.solid_count() == 0 and part.matches_source()
				and part.tiles_left() == 0 and part.stats().dirty > 0 and originals[i].tiles_left() > 0,
				"Whole authored piece generated unused tiles or cannot regenerate them")
			var edited := part.fork_edit()
			_check(edited.stats().publication_derivatives and edited.delta() == part.delta(),
				"Unchanged branch lost its exact derivatives")
			_check(edited.edit(0, 0, Vector3.ZERO, Vector3.ONE * 0.35, Vector3.ZERO, 1, null) > 0,
				"Authored fragment not editable")
			_check(not edited.stats().publication_derivatives and not edited.matches_source()
				and part.matches_source(), "Edit reused stale data or changed its source branch")
			_check(edited.delta_base64() == Marshalls.raw_to_base64(edited.delta())
				and edited.delta_base64() != part.delta_base64(), "Edited fragment retained old text")
			_check(edited.rebuild(false, -1, 0, 0, []) and edited.tiles_left() > 0,
				"First edit did not regenerate authored tiles")
			_drain(edited)
			var remoded := part.fork_edit()
			_check(remoded.set_mode(1) and not remoded.stats().publication_derivatives
				and remoded.delta() != part.delta(), "Mode change reused old archive")
			var restored := part.fork_edit()
			_check(restored.restore_delta(part.delta()) and not restored.stats().publication_derivatives
				and restored.delta() == part.delta(), "Restore reused stale derivatives")
			_drain(originals[i])
		else:
			_check(part.tiles_left() == originals[i].tiles_left() and part.tiles_left() > 0,
				"Changed or partial fragment skipped tiles")
			_compare_tiles(part, originals[i])


func _impact(base: RivenVolume) -> void:
	var field := base.fork_edit()
	var reference := base.fork_edit()
	_check(field.stage_publication(true, BUDGET, SUBSTRATE, DENSITY, SKIN), "Impact staging rejected")
	_check(field.rebuild_impact(Vector3.BACK, Vector3.FORWARD, 0.6, 4, true, 0, 8, 1, []),
		"Staged impact rejected")
	_check(reference.rebuild_impact(Vector3.BACK, Vector3.FORWARD, 0.6, 4, false, 0, 8, 1, []),
		"Reference impact rejected")
	if not await _wait(field):
		return
	var strikes: int = field.stats().impact_pieces
	_check(strikes > 0 and strikes == reference.stats().impact_pieces, "Impact pieces differ")
	_check(field.delta() == reference.delta(), "Impact changed parent archive")
	_compare_tiles(field, reference)
	var parts := field.take_fragments()
	var originals := reference.take_fragments()
	_check(parts.size() == originals.size() and parts.size() > strikes, "Missing released impact supports")
	for i in mini(parts.size(), originals.size()):
		var part: RivenVolume = parts[i]
		_check(part.stats().publication_mass, "Impact fragment missing derivatives")
		_compare(part, originals[i], i < strikes)
		_check(part.tiles_left() == originals[i].tiles_left() and part.tiles_left() > 0,
			"Impact skipped fragment tiles")
		_compare_tiles(part, originals[i])


func _moving_edit(base: RivenVolume, slots: int) -> void:
	var field := base.fork_edit()
	_check(field.edit(0, 1, Vector3(0.35, 0, 0), Vector3(0.25, 2, 2),
		Vector3.ZERO, 1, null) > 0, "Moving fixture did not split")
	var reference := field.fork_edit()
	_check(field.stage_publication(false, BUDGET, SUBSTRATE, DENSITY, SKIN)
		and field.rebuild(true, 64, slots, 1, []), "Moving publication rejected")
	_check(reference.rebuild(false, 64, slots, 1, []), "Moving reference rejected")
	if not await _wait(field):
		return
	_check(field.stats().publication_mass, "Moving parent missing worker derivatives")
	_compare(field, reference, false)
	_compare_tiles(field, reference)
	var children := field.take_fragments()
	var originals := reference.take_fragments()
	_check(children.size() == originals.size() and children.size() == mini(1, slots),
		"Unexpected number of moving children")
	for i in mini(children.size(), originals.size()):
		_check(children[i].stats().publication_mass, "Moving child missing worker derivatives")
		_compare(children[i], originals[i], false)
		_compare_tiles(children[i], originals[i])


func _run() -> void:
	create_timer(30).timeout.connect(func(): quit(2))
	_check(RivenVolume.new().delta_base64().is_empty(), "An unprepared volume exported data")
	var box := BoxMesh.new()
	box.size = Vector3(3.0, 2.0, 1.0)
	var base := RivenVolume.new()
	if not base.prepare(box, Vector3.ONE, PITCH, 3, false, false):
		push_error(base.error_message())
		quit(1)
		return
	for kind in 5:
		await _release(base, kind)
	for slots in [0, 8]:
		await _moving_edit(base, slots)
	await _impact(base)
	await _visual_index_check()
	var invalid := base.fork_edit()
	_check(invalid.stage_publication(false, BUDGET, SUBSTRATE, DENSITY, SKIN)
		and not invalid.rebuild(true, -2, 0, 0, [])
		and invalid.rebuild(false, -1, 0, 0, [])
		and not invalid.stats().publication_derivatives, "Failed attempt retained staging")
	_drain(invalid)
	_check(RivenVolume.worker_stats().pending_mesh_bytes == 0, "Pending mesh bytes leaked")
	if not broken:
		print("DERIVATIVES PASS")
	quit(int(broken))
