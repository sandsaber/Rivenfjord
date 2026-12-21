extends RefCounted
## Build the released parts once from their authored district records.
## Movement belongs to the stream or recording that supplies the poses.


static func restore(world, visual: Dictionary, deadline: int) -> Dictionary:
	var fort = world.fortress
	var root := world.get_tree().root as Window
	fort.cascading = false
	fort.debris.chain_depth = 0
	if not fort.restore(visual.save):
		push_error("Restore rejected")
		return {}
	while fort.is_busy() and Time.get_ticks_msec() < deadline:
		await world.get_tree().process_frame
	fort.process_mode = Node.PROCESS_MODE_DISABLED
	var nodes := {}
	for body in fort.debris.members():
		var model := Node3D.new()
		model.physics_interpolation_mode = Node.PHYSICS_INTERPOLATION_MODE_OFF
		root.add_child(model)
		for tile in body._tiles.values():
			if tile.visible:
				model.add_child(tile.duplicate(0))
		if is_instance_valid(body._detail):
			model.add_child(body._detail.duplicate(0))
		body.visible = false
		if body._model:
			body._model.visible = false
		if not model.get_child_count() or nodes.has(body.source_id):
			push_error("Invalid visual " + body.source_id)
			return {}
		nodes[body.source_id] = model
	if nodes.size() != visual.sources.size() or fort.is_busy():
		push_error("Incomplete scenery %d of %d" % [nodes.size(), visual.sources.size()])
		return {}
	return nodes
