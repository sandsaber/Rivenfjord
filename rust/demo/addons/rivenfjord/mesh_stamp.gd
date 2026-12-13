extends RefCounted
## Sample a closed, clockwise Godot triangle mesh on a regular grid.
## The returned cell indices are relative to the mesh's local origin.
## All triangle surfaces must form one consistently wound solid.
## Thin features need to contain a cell center to survive voxelization.
static func occupied_cells(mesh: Mesh, pitch: float) -> Array[Vector3i]:
	var cells: Array[Vector3i] = []
	if not mesh or mesh.get_surface_count() == 0 or not is_finite(pitch) or pitch <= 0.0:
		return cells
	var bounds := mesh.get_aabb()
	var low := (bounds.position / pitch).floor()
	var high := (bounds.end / pitch).ceil()
	# Refuse invalid or excessively distant cell coordinates before integer conversion.
	if not low.is_finite() or not high.is_finite() or not bounds.has_volume():
		return cells
	var extent := low.abs().max(high.abs())
	if extent[extent.max_axis_index()] > 1048576.0:
		return cells
	var start := Vector3i(low)
	var size := Vector3i(high) - start
	var longest := size[size.max_axis_index()]
	# Two samples per cell plus the default 25% margin on both sides.
	if size[size.min_axis_index()] < 1 or longest * 3 > 256:
		return cells
	# VoxelMeshSDF reads the first surface. Merge the triangles before baking
	# so a material seam cannot turn a closed model into an open one.
	if mesh is ArrayMesh:
		for surface in mesh.get_surface_count():
			if mesh.surface_get_primitive_type(surface) != Mesh.PRIMITIVE_TRIANGLES:
				return cells
	if mesh.get_surface_count() > 1:
		var faces := mesh.get_faces()
		if faces.is_empty():
			return cells
		var arrays := []
		arrays.resize(Mesh.ARRAY_MAX)
		arrays[Mesh.ARRAY_VERTEX] = faces
		var combined := ArrayMesh.new()
		combined.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
		mesh = combined
	var stamp := VoxelMeshSDF.new()
	stamp.mesh = mesh
	stamp.cell_count = longest * 3
	# Flood correction can invert the inside of a thin, closed panel.
	stamp.boundary_sign_fix_enabled = false
	stamp.bake()
	if not stamp.is_baked():
		return cells

	# do_mesh samples at integer coordinates. Translate by half a cell to
	# classify voxel centers and leave the interpolation to the Rust tool.
	var field := VoxelBuffer.new()
	field.create(size.x, size.y, size.z)
	var tool := field.get_voxel_tool()
	tool.channel = VoxelBuffer.CHANNEL_SDF
	tool.mode = tool.MODE_SET
	tool.do_mesh(stamp, Transform3D(Basis.from_scale(Vector3.ONE / pitch),
			-Vector3(start) - Vector3.ONE * 0.5))
	for z in size.z:
		for x in size.x:
			for y in size.y:
				if field.get_voxel_f(x, y, z, VoxelBuffer.CHANNEL_SDF) < 0:
					cells.append(start + Vector3i(x, y, z))
	return cells
