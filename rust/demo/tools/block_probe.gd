extends RefCounted
## Compare the same box request on both native builds. The static source
## keeps triangle contacts wherever a budgeted box would span empty space.
const BUDGET := 256
var compound: StaticBody3D


func measure(parent: RivenVolume, pieces: Array, row: Dictionary) -> void:
	var fields := [parent] + pieces
	var start := Time.get_ticks_usec()
	var shapes := []
	for field in fields:
		shapes.append(field.mass_boxes(BUDGET))
	row["collision_us"] = Time.get_ticks_usec() - start
	row["counts"] = []
	row["blocks"] = []
	var values := []
	for i in fields.size():
		var props: Dictionary = shapes[i]
		row.counts.append(props.boxes.size())
		row.blocks.append(fields[i].stats().get("shared_blocks",-1))
		values.append([props.boxes,props.center,props.inertia])
	var digest := HashingContext.new()
	digest.start(HashingContext.HASH_SHA256)
	digest.update(var_to_bytes(values))
	row["collision"] = digest.finish().hex_encode()


func _static(actor: Node3D, boxes: Array) -> bool:
	if is_instance_valid(compound):
		compound.free()
	var tiles: StaticBody3D = actor.get_node("Tiles")
	tiles.collision_layer = actor.layer
	var pitch: float = actor.volume.actual_pitch()
	var filled := 0
	for box: AABB in boxes:
		var cells := Vector3i((box.size/pitch).round())
		filled += cells.x*cells.y*cells.z
	if filled != actor.solid_count():
		return false
	compound = StaticBody3D.new()
	compound.collision_layer = actor.layer
	compound.collision_mask = 0
	for box: AABB in boxes:
		var id := compound.create_shape_owner(compound)
		var shape := BoxShape3D.new()
		shape.size = box.size
		compound.shape_owner_set_transform(id,Transform3D(Basis.IDENTITY,box.get_center()))
		compound.shape_owner_add_shape(id,shape)
	actor.add_child(compound)
	tiles.collision_layer = 0
	return true


# Count and fingerprint installed shapes, including any contact clearance.
func publish(actor: Node3D, pool: Node3D, row: Dictionary) -> void:
	var props: Dictionary = actor.volume.mass_boxes(BUDGET)
	row["static_boxes"] = props.boxes.size() if _static(actor,props.boxes) else -1
	row["body_boxes"] = []
	row["body_blocks"] = []
	var installed := []
	for body in pool.members():
		var shapes := []
		for owner in body.get_shape_owners():
			for i in body.shape_owner_get_shape_count(owner):
				var box := body.shape_owner_get_shape(owner,i) as BoxShape3D
				if not box:
					push_error("Expected a compound of boxes")
					return
				shapes.append([body.shape_owner_get_transform(owner),box.size])
		installed.append(shapes)
		row.body_boxes.append(shapes.size())
		row.body_blocks.append(body.volume.stats().get("shared_blocks",-1))
	var digest := HashingContext.new()
	digest.start(HashingContext.HASH_SHA256)
	digest.update(var_to_bytes(installed))
	row["installed"] = digest.finish().hex_encode()


# Draw the boxes actually installed on the falling pieces. Their rigid
# bodies carry the lines as they fall. The overlay has no physics shapes.
func reveal(pool: Node3D) -> void:
	var line := StandardMaterial3D.new()
	line.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	line.albedo_color = Color(0.1,2.4,1.9)
	for body in pool.members():
		var mesh := ImmediateMesh.new()
		mesh.surface_begin(Mesh.PRIMITIVE_LINES,line)
		for owner in body.get_shape_owners():
			var pose: Transform3D = body.shape_owner_get_transform(owner)
			for i in body.shape_owner_get_shape_count(owner):
				var shape := body.shape_owner_get_shape(owner,i) as BoxShape3D
				if not shape:
					continue
				var bounds := AABB(-shape.size*.5,shape.size)
				for corner in 8:
					for bit in [1,2,4]:
						if (corner & bit) == 0:
							mesh.surface_add_vertex(pose * bounds.get_endpoint(corner))
							mesh.surface_add_vertex(pose * bounds.get_endpoint(corner | bit))
		mesh.surface_end()
		var view := MeshInstance3D.new()
		view.mesh = mesh
		view.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		body.add_child(view)
