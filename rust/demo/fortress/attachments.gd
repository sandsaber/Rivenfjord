extends RefCounted
## Assign the original trim to the nearest surviving solid in the same model
## frame. This also works after the bodies have moved or been streamed back in.


static func reset(source: MeshInstance3D) -> void:
	for node in source.get_children():
		if node.has_meta("original"):
			node.mesh = node.get_meta("original")
		if node.has_meta("original") or node.has_meta("pin"):
			node.visible = true


static func _owners(points: PackedVector3Array, fields: Array) -> PackedInt32Array:
	var owner := PackedInt32Array()
	owner.resize(points.size())
	owner.fill(-1)
	var best := PackedFloat32Array()
	best.resize(points.size())
	best.fill(INF)
	for i in fields.size():
		var distances: PackedFloat32Array = fields[i].attachment_distances(points)
		for j in distances.size():
			if distances[j] < best[j]:
				best[j] = distances[j]
				owner[j] = i
	return owner


static func _split(trim: MeshInstance3D, fields: Array, holders: Array[Node3D]) -> void:
	var owners := _owners(trim.get_meta("points"), fields)
	var ends: PackedInt32Array = trim.get_meta("ends")
	var original: ArrayMesh = trim.get_meta("original")
	# Share packed vertex channels, but never replace the original index
	# channel when a holder receives just part of the trim.
	var arrays: Array = original.get_meta("joinery_arrays").duplicate()
	var indices: PackedInt32Array = arrays[Mesh.ARRAY_INDEX]
	var groups := {}
	var first := 0
	for i in owners.size():
		var id := owners[i]
		if id >= 0:
			if not groups.has(id):
				groups[id] = PackedInt32Array()
			groups[id].append_array(indices.slice(first, ends[i]))
		first = ends[i]
	trim.visible = groups.has(0)
	for id: int in groups:
		var mesh := original
		if groups[id].size() != indices.size():
			arrays[Mesh.ARRAY_INDEX] = groups[id]
			mesh = ArrayMesh.new()
			mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
		if id == 0:
			trim.mesh = mesh
		else:
			var piece := MeshInstance3D.new()
			piece.mesh = mesh
			piece.material_override = trim.material_override
			holders[id].add_child(piece)


static func attach(actor, bodies: Array) -> void:
	var source: MeshInstance3D = actor.source_mesh
	reset(source)
	if bodies.size() == 1 and actor.solid_count() == 0 and bodies[0].volume.matches_source():
		# A whole undamaged roof can keep its exact source and its pennant.
		var intact := source.duplicate(0) as MeshInstance3D
		intact.transform = Transform3D.IDENTITY
		intact.layers = 1
		intact.visible = true
		bodies[0].set_detail(intact, true)
		return
	if source.get_child_count() == 0:
		return
	var fields := [actor.volume]
	var holders: Array[Node3D] = [source]
	for body in bodies:
		fields.append(body.volume)
		holders.append(Node3D.new())
	for node in source.get_children():
		if node.has_meta("original"):
			_split(node, fields, holders)
		elif node.has_meta("pin"):
			var id := _owners(PackedVector3Array([node.get_meta("pin")]), fields)[0]
			node.visible = id == 0
			if id > 0:
				var copy := node.duplicate(0) as Node3D
				copy.visible = true
				holders[id].add_child(copy)
	for i in bodies.size():
		var holder := holders[i + 1]
		if holder.get_child_count() == 0:
			holder.free()
			bodies[i].set_detail(null)
		else:
			bodies[i].set_detail(holder)
