extends "res://tools/rollout_lab.gd"
## Replay the existing sea gate as 24-cell add-on tiles, then run Underflow.
const TRIALS := ["reference", "default"]
const SIDE := Vector3i(64, 64, 64)
const PITCH := 0.2
const FILM_GATE := 132


class Gate extends "res://addons/rivenfjord/destructible.gd":
	var reference := false

	func _build_pair(voxels: VoxelBuffer) -> Dictionary:
		if not reference:
			return super._build_pair(voxels)
		var geometry := _mesher.build_mesh(voxels, [], {})
		if not geometry or geometry.get_surface_count() == 0:
			return {}
		var shape := ConcavePolygonShape3D.new()
		shape.set_faces(Transform3D.IDENTITY.scaled(Vector3.ONE * _pitch) * geometry.get_faces())
		return {"mesh": geometry, "shape": shape}

	func verify() -> String:
		var hash_ctx := HashingContext.new()
		hash_ctx.start(HashingContext.HASH_SHA256)
		for origin in _visuals:
			var visual := _visuals[origin]
			var collider := _colliders[origin]
			if visual.position != collider.position:
				return ""
			if not visual.mesh:
				if collider.shape:
					return ""
				continue
			var triangles := Transform3D.IDENTITY.scaled(visual.scale) * visual.mesh.get_faces()
			if not collider.shape or collider.shape.get_faces() != triangles:
				return ""
			hash_ctx.update(var_to_bytes(origin))
			hash_ctx.update(triangles.to_byte_array())
		return hash_ctx.finish().hex_encode()


class Cascade extends "res://tools/levels_lab.gd":
	func _ready() -> void:
		pass

	func _send(index: int, data: PackedByteArray) -> void:
		super._send(index + 2 * FILM_GATE, data)


var gate := Gate.new()


func _gate_step(i: int) -> void:
	gate._buffer = states[i]
	# Rebuild the bounding box of the edit, including faces across seams.
	if i >= 1 and i <= 5:
		gate._rebuild(Vector3i(32-3*i, 0, 33), Vector3i(32+3*i, 3*i+2, 38))
	elif i >= 6 and i <= 9:
		var w := (i-5)*3
		gate._rebuild(Vector3i(32-w, 0, 26), Vector3i(32+w, 27, 39))
	elif i == 10:
		gate._rebuild(Vector3i(0, 6, 20), Vector3i(20, 60, 44))
	else:
		gate._rebuild(Vector3i.ZERO, SIDE)


func _gate_run(reference: bool, audit: bool, film: bool) -> Array:
	gate.reference = reference
	var rows := []
	for frame in (FILM_GATE if film else TICKS.size()):
		var t: int = frame * 3 if film else TICKS[frame]
		stage.view(t)
		var step := TICKS.find(t)
		var start := Time.get_ticks_usec()
		var cost := 0
		if step >= 0:
			_gate_step(step)
			cost = Time.get_ticks_usec() - start
			if audit:
				rows.append(gate.verify())
		if OS.get_name() == "macOS":
			RenderingServer.force_draw(false, 1./60.)
		if film:
			if OS.get_name() != "macOS":
				await RenderingServer.frame_post_draw
			_send(2*frame, get_viewport().get_texture().get_image().save_jpg_to_buffer(.94))
		await get_tree().process_frame
		if not audit and not film:
			rows.append([cost, Time.get_ticks_usec() - start])
	return rows


func _water_run(reference: bool) -> Array:
	var water := RivenMineLevels.new()
	var start := Time.get_ticks_usec()
	var result := PackedInt64Array()
	for t in range(1, 601):
		if t == 30 or t == 72:
			water.strike(0, Vector2i(6,8), Vector2i(3,2))
		if t == 243 or t == 285:
			water.strike(1, Vector2i(23,8), Vector2i(3,2))
		result = water.advance(t-1, reference)
	return [Time.get_ticks_usec()-start, Array(result)]


func _start() -> void:
	var request := await _request()
	if request.x < 0:
		return
	var film := request.y == 1
	_setup()
	display.get_parent().free()
	add_child(gate)
	gate._install_grid(states[0], SIDE, Vector3i.ZERO, Vector3(-6.4,0,-6.4),
			PITCH, meshers[1].palette, 1, {}, 1)
	report.trial = TRIALS[request.x]
	report.platform = OS.get_name()
	report.solver = get_world_3d().direct_space_state.get_class()
	report.faces = await _gate_run(true, true, false)
	if report.faces != await _gate_run(false, true, false):
		report.failed = true
	if film:
		await _gate_run(request.x == 0, false, true)
	else:
		for i in 2:
			_water_run(i == 0)
		for group in 6:
			var pair := []
			for j in 2:
				var reference := (group + request.x + j) % 2 == 0
				var frames := await _gate_run(reference, false, false)
				pair.append([int(reference), frames, _water_run(reference)])
				await get_tree().process_frame
			report.groups.append(pair)
	gate.free()
	stage.free()
	await get_tree().process_frame
	var cave := Cascade.new()
	cave.socket = socket
	cave.updates.dense_steps = request.x == 0
	add_child(cave)
	if not await cave._run(1, film):
		report.failed = true
	report.cascade = cave.report
	_send(-1, JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	get_tree().quit(int(report.failed))
