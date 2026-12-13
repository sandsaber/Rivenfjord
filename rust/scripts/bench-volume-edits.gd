extends SceneTree
## Run once per headless process. Exclude preparation, one warmup cycle and
## validation. Use the same synchronous CPU path and brush sizes on both grids.
const OUTPUT := "user://volume-edits.json"
const CYCLES := 8
const PITCH := 0.25
const MARGIN := 2
const OPERATIONS := ["cut", "build", "restore"]
const RADII := [0.8, 0.6, 1.4]
const MATERIAL := 3


func _initialize() -> void:
	if DisplayServer.get_name() != "headless":
		quit(2)
		return
	_run.call_deferred()


func _sha256(data: PackedByteArray) -> String:
	var ctx := HashingContext.new()
	ctx.start(HashingContext.HASH_SHA256)
	ctx.update(data)
	return ctx.finish().hex_encode()


func _check_tiles(tiles: Array, op: int) -> Dictionary:
	var geometry := PackedByteArray()
	var vertices := 0
	var painted := false
	for tile in tiles:
		var slots: PackedInt32Array = tile.slots
		geometry.append_array(var_to_bytes([tile.coord, slots]))
		if not tile.mesh:
			if not slots.is_empty():
				return {}
			continue
		var faces: PackedVector3Array = tile.faces
		if faces.is_empty() or faces.size() % 3 or tile.mesh.get_surface_count() != slots.size():
			return {}
		painted = painted or slots.has(-1 - MATERIAL)
		vertices += faces.size()
		geometry.append_array(faces.to_byte_array())
	if vertices == 0 or painted != (op == 1):
		return {}
	return {"tiles":tiles.size(), "vertices":vertices, "mesh_sha256":_sha256(geometry)}


func _stroke(field: RivenVolume, op: int, center: Vector3, previous: PackedByteArray) -> Dictionary:
	var extent: Vector3 = Vector3.ONE * RADII[op]
	var dirty_before: int = field.stats().dirty
	var start := Time.get_ticks_usec()
	var rollback := field.fork_edit()
	var changed := field.edit(op, 0, center, extent, Vector3.ZERO, MATERIAL, null)
	var fork_edit_us := Time.get_ticks_usec() - start
	var dirty: int = field.stats().dirty
	if not rollback or changed <= 0 or dirty_before != 0 or dirty <= 0:
		return {}

	# Keep the rollback alive through publication. Request CPU faces to verify
	# positions without mesh readback or constructing a collision body.
	start = Time.get_ticks_usec()
	if not field.rebuild(false, -1, 0, 0, []) or field.poll() != 1:
		return {}
	var tiles := field.take_tiles(dirty, true)
	var fragments := field.take_fragments()
	var rebuild_drain_us := Time.get_ticks_usec() - start
	start = Time.get_ticks_usec()
	var delta := field.delta()
	var delta_us := Time.get_ticks_usec() - start
	start = Time.get_ticks_usec()
	var restored := rollback.fork_delta(delta)
	var fork_delta_us := Time.get_ticks_usec() - start

	if tiles.size() != dirty or field.tiles_left() or not fragments.is_empty() or field.stats().dirty:
		return {}
	if rollback.delta() != previous or delta.is_empty() or delta == previous:
		return {}
	var solid := field.solid_count()
	if not restored or restored.delta() != delta or restored.solid_count() != solid:
		return {}
	var row := _check_tiles(tiles, op)
	if row.is_empty():
		return {}
	row.merge({"operation":OPERATIONS[op], "changed":changed, "solid":solid,
		"delta_bytes":delta.size(), "delta_sha256":_sha256(delta),
		"fork_edit_us":fork_edit_us, "rebuild_drain_us":rebuild_drain_us,
		"delta_us":delta_us, "fork_delta_us":fork_delta_us, "delta":delta})
	return row


func _measure(box_size: Vector3) -> Dictionary:
	var box := BoxMesh.new()
	box.size = box_size
	var field := RivenVolume.new()
	if not field.prepare(box, Vector3.ONE, PITCH, MARGIN, false, false) or field.poll() != 1:
		push_error(field.error_message())
		return {}
	var size: Vector3i = field.stats().size
	var baseline := field.delta()
	var initial := field.solid_count()
	var previous := baseline
	var rows: Array[Dictionary] = []
	var totals := {"fork_edit_us":0, "rebuild_drain_us":0, "delta_us":0, "fork_delta_us":0}
	for cycle in range(-1, CYCLES):
		var center := Vector3(0.5 if cycle % 2 == 0 else -0.5, 0, box_size.z * 0.5)
		for op in OPERATIONS.size():
			var row := _stroke(field, op, center, previous)
			if row.is_empty():
				push_error("%s cycle %d %s failed. %s" % [size, cycle, OPERATIONS[op], field.error_message()])
				return {}
			previous = row.delta
			row.erase("delta")
			if cycle >= 0:
				row.cycle = cycle
				rows.append(row)
				for key in totals:
					totals[key] += row[key]
		if previous != baseline or field.solid_count() != initial:
			push_error("Restore did not recover the original field")
			return {}
	return {"box":[box_size.x, box_size.y, box_size.z], "grid":[size.x, size.y, size.z],
		"samples":size.x * size.y * size.z, "initial_solid":initial, "totals":totals, "rows":rows}


func _run() -> void:
	var cases: Array[Dictionary] = []
	# EastReturn curtain wall in the citadel, then a 154³ grid.
	for box in [Vector3(6, 6, 3), Vector3(36, 36, 36)]:
		var result := _measure(box)
		if result.is_empty():
			quit(1)
			return
		cases.append(result)
	var file := FileAccess.open(OUTPUT, FileAccess.WRITE)
	if not file:
		quit(1)
		return
	file.store_string(JSON.stringify({"godot":Engine.get_version_info().string,
		"cpu":OS.get_processor_name(), "headless":true, "pitch":PITCH, "margin":MARGIN,
		"cycles":CYCLES, "radii":RADII, "material":MATERIAL, "cases":cases}, "", true, true))
	file.close()
	print("VOLUME EDITS PASS ", ProjectSettings.globalize_path(OUTPUT))
	quit()
