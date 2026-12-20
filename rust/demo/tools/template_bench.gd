extends SceneTree
## Run in a fresh headless process. Measure reusable initial fields, never
## precomputed damage, active transforms, ground or load-bearing contacts.
const Citadel = preload("res://fortress/citadel.gd")
const Structure = preload("res://fortress/structure.gd")
const Workload = preload("res://tools/coast_bench.gd")


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	var field := VoxelGeneratorFjord.new()
	field.seed = 731
	var castle := Citadel.new()
	root.add_child(castle)
	castle.setup(field)
	var pieces := {}
	var trim_bytes := 0
	for child in castle.get_children():
		if child.has_meta("destructible"):
			pieces[String(child.name)] = child
			for trim in child.get_children():
				if trim.has_meta("original"):
					var original: ArrayMesh = trim.get_meta("original")
					for channel in original.get_meta("joinery_arrays"):
						if channel != null:
							trim_bytes += channel.to_byte_array().size()
	var graph := Structure.new()
	graph.build(pieces)
	var order := Workload.SUPPORTS.duplicate()
	for id in pieces:
		if id not in order:
			order.append(id)
	var records := {}
	var report := {"joinery_channel_bytes": trim_bytes}
	var unique := {}
	var sample_bytes := 0
	var packed_bytes := 0
	var hits := 0
	for phase in ["prepare", "reuse", "load"]:
		var phase_us := 0
		for id: String in order:
			var part: MeshInstance3D = pieces[id]
			var scale := part.global_basis.get_scale()
			var snapshot := graph.preparation_source(part.mesh, scale, id)
			var volume: RivenVolume
			var start := Time.get_ticks_usec()
			if phase == "load":
				volume = RivenVolume.new()
				if not volume.load_prepared(part.mesh, scale, records[id]):
					push_error(volume.error_message())
					quit(1)
					return
			else:
				volume = snapshot.fork_preparation(0.25, 2, true, false)
			if not volume or volume.poll() != 1:
				push_error("Template failed for " + id)
				quit(1)
				return
			phase_us += Time.get_ticks_usec() - start
			var data := volume.prepared_data()
			if phase == "prepare":
				hits += int(volume.stats().cache_hit)
				records[id] = data
				if not unique.has(data):
					unique[data] = true
					var size: Vector3i = volume.stats().size
					sample_bytes += 2 * size.x * size.y * size.z
					packed_bytes += data.size()
			elif data != records[id] or (phase == "reuse" and not volume.stats().cache_hit):
				push_error("Missing or different template for " + id)
				quit(1)
				return
			if id == Workload.SUPPORTS[-1] or id == order[-1]:
				var key := "supports" if id == Workload.SUPPORTS[-1] else "all"
				if phase == "prepare":
					report[key] = {"parts": records.size(), "distinct_records": unique.size(),
						"packed_bytes": packed_bytes, "sample_bytes": sample_bytes, "hits": hits}
				report[key][phase + "_us"] = phase_us
	print("TEMPLATE_BENCH ", JSON.stringify(report))
	castle.queue_free()
	await process_frame
	quit(0)
