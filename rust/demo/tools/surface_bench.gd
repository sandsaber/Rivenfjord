extends SceneTree
## Synchronous full remesh with fixed input. Keep the edit, Godot uploads
## and output checks outside the interval. Use a fresh release process.
const Citadel = preload("res://fortress/citadel.gd")
const Metrics = preload("res://tools/coast_bench_metrics.gd")
const PARTS := ["Pier1", "Pier2", "RavenBase", "NorthFoot1", "Span1", "NorthWall1",
	"WestStair", "Raven", "Capital1", "HallRear", "GlassL0"]
const TRIALS := 25
const NEG_Y := 4


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	var generator := VoxelGeneratorFjord.new()
	generator.seed = 731
	var castle := Citadel.new()
	root.add_child(castle)
	castle.setup(generator)
	var report := {}
	for id in PARTS:
		var part: MeshInstance3D = castle.get_node(id)
		var row := _measure(part.mesh)
		if row.is_empty():
			push_error("Surface rebuild failed for " + id)
			quit(1)
			return
		report[id] = row
		await process_frame
	print("SURFACE_BENCH ", JSON.stringify(report))
	castle.free()
	quit(0)


func _measure(mesh: Mesh) -> Dictionary:
	var base := RivenVolume.new()
	if not base.prepare(mesh, Vector3.ONE, 0.25, 2, false, false):
		return {}
	var box := mesh.get_aabb()
	var center := box.get_center()
	center.y = box.position.y + box.size.y * 0.23
	var extent := Vector3(box.size.x, minf(0.5, box.size.y * 0.15), box.size.z)
	var times := PackedFloat32Array()
	var counts := []
	for trial in TRIALS + 1:
		var field := base.fork_edit()
		if not field:
			return {}
		field.invalidate_all()
		if field.edit(0, 1, center, extent, Vector3.ZERO, 1, null) <= 0:
			return {}
		var start := Time.get_ticks_usec()
		if not field.rebuild(false, NEG_Y, 4, 12, []):
			return {}
		var elapsed := Time.get_ticks_usec() - start
		var pieces := field.take_fragments()
		pieces.push_front(field)
		var samples := 0
		var vertices := 0
		for piece: RivenVolume in pieces:
			samples += piece.solid_count()
			for tile: Dictionary in piece.take_tiles(piece.tiles_left()):
				var surface: ArrayMesh = tile.mesh
				if surface:
					for i in surface.get_surface_count():
						vertices += surface.surface_get_array_len(i)
			if piece.tiles_left() != 0:
				return {}
		var result := [pieces.size() - 1, samples, vertices]
		if trial == 0:
			counts = result
		elif counts != result:
			return {}
		else:
			times.append(elapsed * 0.001)
	if counts[2] == 0:
		return {}
	return {"counts": counts, "ms": Metrics.quantiles(times)}
