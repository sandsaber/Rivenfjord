extends RefCounted
## Build the released parts once from their authored district records.
## Movement belongs to the stream or recording that supplies the poses.


static func restore(world, visual: Dictionary, deadline: int, merge_tiles := false) -> Dictionary:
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
	var surfaces := Vector2i.ZERO
	var started := Time.get_ticks_usec()
	for body in fort.debris.members():
		var model := Node3D.new()
		model.physics_interpolation_mode = Node.PHYSICS_INTERPOLATION_MODE_OFF
		root.add_child(model)
		if merge_tiles:
			surfaces += _merge_tiles(model,body._tiles.values())
		else:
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
	if merge_tiles:
		print("CASTLE MERGE ",JSON.stringify({"before":surfaces.x,"after":surfaces.y,
			"ms":snappedf((Time.get_ticks_usec()-started)*.001,.1)}))
	return nodes


# A server split reassigns whole members, never individual mesh tiles.
# Bake one member at a time and preserve tile bounds for the click test.
static func _merge_tiles(model: Node3D, tiles: Array) -> Vector2i:
	var groups := {}
	var boxes: Array[AABB] = []
	var count := 0
	for tile: MeshInstance3D in tiles:
		if not tile.visible:
			continue
		if tile.transform != Transform3D.IDENTITY:
			model.add_child(tile.duplicate(0))
			continue
		boxes.append(tile.get_aabb())
		var source := tile.mesh as ArrayMesh
		for i in source.get_surface_count():
			var material := tile.get_active_material(i)
			var key := [material,source.surface_get_format(i)]
			if not groups.has(key):
				var surface := SurfaceTool.new()
				surface.begin(Mesh.PRIMITIVE_TRIANGLES)
				surface.set_material(material)
				groups[key] = surface
			groups[key].append_from(source,i,Transform3D.IDENTITY)
			count += 1
	if groups.is_empty():
		return Vector2i.ZERO
	var joined := ArrayMesh.new()
	for surface: SurfaceTool in groups.values():
		surface.commit(joined)
	var merged := MeshInstance3D.new()
	merged.set_meta("pick_boxes",boxes)
	merged.mesh = joined
	model.add_child(merged)
	return Vector2i(count,joined.get_surface_count())
