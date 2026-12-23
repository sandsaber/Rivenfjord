extends "res://tools/punch_lab.gd"
## Match the same meshes, transforms and camera in every timing window.
const ORDER := ["012","120","201","210","021","102"]
const WARM := 8
const SAMPLES := 16


func _run() -> void:
	policies = ["raw","deferred","adaptive","gpu"]
	upload_budget_us = 1500
	await super._run()


# Exercise the non-preemptive boundary on both sides of the first
# publication. The two drains must deliver identical replacements.
func _drain_probe(budget: int) -> Array:
	var probe := template.fork_edit()
	if not probe.set_mode(1) or not probe.rebuild_slice(_contour("star",0),1.12,8,false,4,8,4,[],731):
		return []
	probe.take_fragments()
	while probe.tiles_left() > 0:
		probe.take_tiles(64,false,false,true,true)
	if not probe.reduce_cuts(4,-1).failed:
		return []
	var result := []
	var deadline := Time.get_ticks_msec()+10000
	while Time.get_ticks_msec()<deadline:
		var step := probe.reduce_cuts(64,budget)
		if step.failed or (budget == 1 and step.tiles.size()>1):
			return []
		for tile in step.tiles:
			result.append(tile.coord)
		if step.done:
			return result
		OS.delay_usec(500)
	return []


func _run_trials() -> void:
	if trial != "gpu":
		await super._run_trials()
		if trial == "adaptive" and not film:
			var control := _drain_probe(0)
			if control.size() < 2 or control != _drain_probe(1):
				_error("Time budget lost or reordered tiles")
		return
	var viewport := get_viewport()
	var rid := viewport.get_viewport_rid()
	RenderingServer.viewport_set_measure_render_time(rid,true)
	# Window.size on Android reports the display, including letterboxing.
	var target := viewport.get_texture()
	report["viewport"] = [target.get_width(),target.get_height()]
	report["windows"] = []
	eye.fov = 34.
	eye.position = CENTER + Vector3(2.9,1.3,10.6)
	eye.look_at(CENTER + Vector3(0,0,.7))
	for side in [1,4]:
		var panels := []
		for policy in policies.slice(0,3):
			trial = policy
			panels.append(_panel(side))
		panels[0].visible = true
		for i in 36:
			await RenderingServer.frame_post_draw
		for block in 12:
			var order: String = ORDER[block%ORDER.size()]
			for slot in 3:
				var chosen := int(order[slot])
				for j in 3:
					panels[j].visible = j == chosen
				for i in WARM:
					await RenderingServer.frame_post_draw
				var times := []
				for i in SAMPLES:
					await RenderingServer.frame_post_draw
					times.append(RenderingServer.viewport_get_measured_render_time_gpu(rid))
				var primitives := viewport.get_render_info(Viewport.RENDER_INFO_TYPE_VISIBLE,
						Viewport.RENDER_INFO_PRIMITIVES_IN_FRAME)
				report.windows.append({"copies":side*side,"block":block,"slot":slot,
					"policy":policies[chosen],"gpu":times,"primitives":primitives})
		for panel in panels:
			panel.free()
	RenderingServer.viewport_set_measure_render_time(rid,false)
	trial = "gpu"


func _panel(side: int) -> Node3D:
	var root := Node3D.new()
	root.visible = false
	add_child(root)
	if not _reset("star") or not current.set_simplify_cuts(false):
		_error("Failed to prepare GPU case")
		return root
	var row := _strike_profile("star",0,30)
	var deadline := Time.get_ticks_msec()+10000
	while not queue.is_empty() and Time.get_ticks_msec()<deadline:
		_pump()
		if not queue.is_empty():
			OS.delay_usec(500)
	# Pull pieces forward to expose the interior. Replicate the entire
	# assembly with shared mesh resources for the dense view.
	var part := 0
	for v in surfaces:
		var offset := Vector3.ZERO
		if part > 0:
			offset = Vector3.BACK*(1.55+.21*(part%4))
		for view in surfaces[v].values():
			var mesh: Mesh = view.mesh
			for i in mesh.get_surface_count():
				mesh.surface_set_material(i,view.get_surface_override_material(i))
			if side == 1:
				var single := MeshInstance3D.new()
				single.mesh = mesh
				single.position = CENTER+offset
				root.add_child(single)
			else:
				var batch := MultiMesh.new()
				batch.transform_format = MultiMesh.TRANSFORM_3D
				batch.mesh = mesh
				batch.instance_count = side*side
				for i in batch.instance_count:
					var centre := (side-1)*.5
					var shift := Vector3((i%side-centre)*6.55,(i/side-centre)*4.65,0)
					batch.set_instance_transform(i,Transform3D(Basis.IDENTITY.scaled(Vector3.ONE/side),
							CENTER+(offset+shift)/side))
				var copies := MultiMeshInstance3D.new()
				copies.multimesh = batch
				root.add_child(copies)
		part += 1
	_finish_case([row])
	report.runs.append([row])
	return root
