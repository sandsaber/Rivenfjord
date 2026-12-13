extends RefCounted
## Sample a closed, clockwise Godot triangle mesh on a regular grid.
## The returned cell indices are relative to the mesh's local origin.
## Provide one surface, up to 85 cells along the longest axis. Thin features
## need to contain a cell center to survive voxelization.
static func occupied_cells(mesh: Mesh, pitch: float) -> Array[Vector3i]:
	var cells: Array[Vector3i] = []
	if not mesh or mesh.get_surface_count() != 1 or not is_finite(pitch) or pitch <= 0.0:
		return cells

	var bounds := mesh.get_aabb()
	var start := Vector3i((bounds.position / pitch).floor())
	var end := Vector3i((bounds.end / pitch).ceil())
	var size := end - start
	var longest := size[size.max_axis_index()]
	# Two SDF samples per cell, plus the default 25% margin on both sides.
	# Keep this interactive example within the engine's 256-sample bake limit.
	if size[size.min_axis_index()] < 1 or longest * 3 > 256:
		return cells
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
