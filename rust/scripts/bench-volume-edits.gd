extends SceneTree
## Run once per headless process. Exclude preparation, one warmup cycle and
## validation. Use the same synchronous CPU path and brush sizes on both grids.
const OUTPUT := "user://volume-edits.json"
const CYCLES := 8
const SPLITS := 5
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


func _prepare(box_size: Vector3) -> RivenVolume:
	var box := BoxMesh.new()
	box.size = box_size
	var field := RivenVolume.new()
	if not field.prepare(box, Vector3.ONE, PITCH, MARGIN, false, false) or field.poll() != 1:
		push_error(field.error_message())
		return null
	return field


func _measure(box_size: Vector3) -> Dictionary:
	var field := _prepare(box_size)
	if not field:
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


func _split(base: RivenVolume, span: Vector3) -> Dictionary:
	var parent := base.fork_edit()
	var start := Time.get_ticks_usec()
	var stroke := parent.edit(0, 1, Vector3.ZERO, Vector3(span.x, 0.38, span.z), Vector3.ZERO, 1, null)
	var cut_us := Time.get_ticks_usec() - start
	var solids := parent.solid_count()
	if stroke <= 0 or solids >= base.solid_count():
		return {}
	# Only the bottom is grounded. The cut across the middle releases the top.
	start = Time.get_ticks_usec()
	if not parent.rebuild(false, 4, 1, 1, []) or parent.poll() != 1:
		return {}
	var split_us := Time.get_ticks_usec() - start
	var parts := parent.take_fragments()
	if parts.size() != 1:
		return {}
	var child: RivenVolume = parts[0]
	if child.solid_count() + parent.solid_count() != solids or child.solid_count() == 0:
		return {}
	start = Time.get_ticks_usec()
	var shapes := child.mass_boxes(24)
	var mass_us := Time.get_ticks_usec() - start
	if shapes.boxes.is_empty() or shapes.boxes.size() > 24 or not shapes.center.is_finite():
		return {}
	start = Time.get_ticks_usec()
	var wall := parent.delta()
	var piece := child.delta()
	var encoded_us := Time.get_ticks_usec() - start
	start = Time.get_ticks_usec()
	var reloaded := base.fork_delta(wall)
	var fragment := base.fork_delta(piece)
	var loaded_us := Time.get_ticks_usec() - start
	if not reloaded or not fragment or reloaded.delta() != wall or fragment.delta() != piece:
		return {}
	if fragment.mass_boxes(24) != shapes:
		return {}
	# Exercise a dense edit separately, without meshing or a support pass.
	var bulk := base.fork_edit()
	start = Time.get_ticks_usec()
	var removed := bulk.edit(0, 1, Vector3.ZERO, span, Vector3.ZERO, 1, null)
	var whole_us := Time.get_ticks_usec() - start
	if removed <= 0 or bulk.solid_count() != 0:
		return {}
	return {"cut_us":cut_us, "split_us":split_us, "mass_us":mass_us, "encoded_us":encoded_us,
		"loaded_us":loaded_us, "whole_us":whole_us, "cells":removed, "stroke":stroke, "solids":solids,
		"shapes":shapes.boxes.size(), "wall_sha256":_sha256(wall), "piece_sha256":_sha256(piece),
		"collider_sha256":_sha256(var_to_bytes(shapes)), "bulk_sha256":_sha256(bulk.delta())}


func _measure_split(span: Vector3) -> Dictionary:
	var base := _prepare(span)
	if not base:
		return {}
	var size: Vector3i = base.stats().size
	var rows: Array[Dictionary] = []
	for cycle in range(-1, SPLITS):
		var row := _split(base, span)
		if row.is_empty():
			push_error("Split failed on %s at cycle %d" % [size, cycle])
			return {}
		if cycle >= 0:
			row.cycle = cycle
			rows.append(row)
	return {"box":[span.x, span.y, span.z], "grid":[size.x, size.y, size.z],
		"samples":size.x * size.y * size.z, "initial_solid":base.solid_count(), "rows":rows}


func _measure_remesh(span: Vector3) -> Dictionary:
	var field := _prepare(span)
	if not field:
		return {}
	var size: Vector3i = field.stats().size
	var initial := field.solid_count()
	if field.edit(0, 0, Vector3(0, 0, span.z * 0.5), Vector3.ONE * 0.8, Vector3.ZERO, 1, null) <= 0:
		return {}
	var rows: Array[Dictionary] = []
	for cycle in range(-1, SPLITS):
		for mode in 2:
			if not field.set_mode(mode):
				return {}
			field.invalidate_all()
			var dirty: int = field.stats().dirty
			var start := Time.get_ticks_usec()
			if not field.rebuild(false, -1, 0, 0, []) or field.poll() != 1:
				return {}
			var rebuilt := Time.get_ticks_usec()
			var tiles := field.take_tiles(dirty, true)
			var drained := Time.get_ticks_usec()
			var row := _check_tiles(tiles, 0)
			if row.is_empty() or tiles.size() != dirty or field.tiles_left() or field.stats().dirty:
				return {}
			if cycle >= 0:
				row.merge({"mode":mode, "cycle":cycle, "solid":field.solid_count(),
					"rebuild_us":rebuilt - start, "drain_us":drained - rebuilt})
				rows.append(row)
	return {"box":[span.x, span.y, span.z], "grid":[size.x, size.y, size.z],
		"samples":size.x * size.y * size.z, "initial_solid":initial, "rows":rows}


func _run() -> void:
	var cases: Array[Dictionary] = []
	var split := OS.get_cmdline_user_args().has("--split")
	var remesh := OS.get_cmdline_user_args().has("--remesh")
	if split and remesh:
		quit(2)
		return
	var scenario := "split" if split else ("remesh" if remesh else "local")
	# EastReturn curtain wall in the citadel, then a larger solid.
	for box in [Vector3(6, 6, 3), Vector3.ONE * (36.0 if scenario == "local" else 20.0)]:
		var result: Dictionary
		match scenario:
			"split": result = _measure_split(box)
			"remesh": result = _measure_remesh(box)
			_: result = _measure(box)
		if result.is_empty():
			quit(1)
			return
		cases.append(result)
	var file := FileAccess.open(OUTPUT, FileAccess.WRITE)
	if not file:
		quit(1)
		return
	var report := {"godot":Engine.get_version_info().string,
		"cpu":OS.get_processor_name(), "headless":true, "pitch":PITCH, "margin":MARGIN,
		"scenario":scenario, "cycles":CYCLES if scenario == "local" else SPLITS, "cases":cases}
	if scenario == "local":
		report.merge({"radii":RADII, "material":MATERIAL})
	file.store_string(JSON.stringify(report, "", true, true))
	file.close()
	print("VOLUME EDITS PASS ", ProjectSettings.globalize_path(OUTPUT))
	quit()
