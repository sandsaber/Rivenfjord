extends "../film.gd"
## Export an offscreen viewer asset. Static scenery is baked at fixed
## viewpoints. Only the server can supply the moving geometry's world poses.
const VIEWS := [
	[0, Vector3(-12, 57, -8), Vector3(-45, 37, -44), 57.],
	[267, Vector3(-39, 50, -2), Vector3(-33, 35, -44), 55.],
	[432, Vector3(-4, 37, -4), Vector3(-21, 21, -44), 57.],
	[522, Vector3(3, 26, -16), Vector3(-13, 1, -48), 53.],
]
var paint := {}
var vertices := PackedFloat32Array()
var digits := false


func _draw() -> void:
	if not digits:
		return
	overlay.draw_rect(Rect2(Vector2.ZERO, root.get_visible_rect().size), Color.BLACK)
	for i in 10:
		overlay.draw_string(world.hud.bold, Vector2(i*64, 49), str(i), HORIZONTAL_ALIGNMENT_CENTER, 64, 42, Color.WHITE)
	overlay.draw_string(world.hud.bold, Vector2(0, 123), "Galaxy A16    /    JOLT", HORIZONTAL_ALIGNMENT_LEFT, -1, 38, Color.WHITE)
	overlay.draw_string(world.hud.bold, Vector2(0, 185), "LIVE    /    60 PARTS", HORIZONTAL_ALIGNMENT_LEFT, -1, 32, Color.WHITE)
	overlay.draw_string(world.hud.bold, Vector2(0, 246), "TICK", HORIZONTAL_ALIGNMENT_LEFT, -1, 38, Color.WHITE)


func _gather(node: Node, origin: Transform3D) -> void:
	if node is Node3D and not node.visible:
		return
	if node is MeshInstance3D and node.mesh:
		var pose: Transform3D = origin * node.global_transform
		for surface in node.mesh.get_surface_count():
			var data: Array = node.mesh.surface_get_arrays(surface)
			var mat: Material = node.get_active_material(surface)
			var tint := Color("ea4825")
			var uv_scale := Vector2.ONE
			var tex: Image
			if mat is BaseMaterial3D:
				tint = mat.albedo_color
				if mat.albedo_texture:
					if not paint.has(mat.albedo_texture):
						paint[mat.albedo_texture] = mat.albedo_texture.get_image()
					tex = paint[mat.albedo_texture]
					uv_scale = Vector2(mat.uv1_scale.x, mat.uv1_scale.y)
			var indices = data[Mesh.ARRAY_INDEX]
			var pts: PackedVector3Array = data[Mesh.ARRAY_VERTEX]
			var count: int = indices.size() if indices != null else pts.size()
			for i in count:
				var k: int = indices[i] if indices != null else i
				var p: Vector3 = pose * pts[k]
				var n: Vector3 = (pose.basis * data[Mesh.ARRAY_NORMAL][k]).normalized() if data[Mesh.ARRAY_NORMAL] != null else Vector3.UP
				var color := tint
				if data[Mesh.ARRAY_COLOR] != null:
					color *= data[Mesh.ARRAY_COLOR][k]
				if tex and data[Mesh.ARRAY_TEX_UV] != null:
					var uv: Vector2 = data[Mesh.ARRAY_TEX_UV][k] * uv_scale
					color *= tex.get_pixel(floori(fposmod(uv.x+.015,1.)*tex.get_width()),floori(fposmod(uv.y+.015,1.)*tex.get_height()))
				vertices.append_array(PackedFloat32Array([p.x,p.y,p.z,n.x,n.y,n.z,color.r,color.g,color.b]))
	for child in node.get_children():
		_gather(child, origin)


func _image(file: FileAccess) -> void:
	await RenderingServer.frame_post_draw
	var image := root.get_texture().get_image()
	image.convert(Image.FORMAT_RGBA8)
	file.store_32(image.get_width())
	file.store_32(image.get_height())
	file.store_buffer(image.get_data())


func _run() -> void:
	var args := OS.get_cmdline_user_args()
	var bytes := FileAccess.get_file_as_bytes(args[0].path_join("restart.visual.json"))
	var art: Dictionary = JSON.parse_string(bytes.get_string_from_utf8())
	var scene: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(args[0].path_join("ready.json")))
	if not await _setup_district(art, scene):
		return
	var file := FileAccess.open(args[1], FileAccess.WRITE)
	var crc := preload("res://tools/castle_replica.gd").new().checksum(bytes)
	file.store_32(crc)
	file.store_32(art.sources.size())
	for host in scene.bodies:
		var index := 0
		for member in host.members:
			var model: Node3D = models[int(host.key.id)][index][0]
			index += 1
			vertices.clear()
			_gather(model, model.global_transform.affine_inverse())
			if not vertices.size() or vertices.size() % 27:
				push_error("Missing mesh " + str(member.key.id))
				world.stop(1)
				return
			file.store_32(int(member.key.id))
			file.store_32(vertices.size()/9)
			file.store_buffer(vertices.to_byte_array())
			model.visible = false
	file.store_32(VIEWS.size())
	for view in VIEWS:
		file.store_32(view[0])
		world.explorer.camera.fov = view[3]
		world.explorer.place(view[1], view[2])
		for i in 60:
			await process_frame
		var camera: Camera3D = world.explorer.camera
		var vp := camera.get_camera_projection() * Projection(camera.global_transform.affine_inverse())
		for col in 4:
			for row in 4:
				file.store_float(vp[col][row])
		await _image(file)
	digits = true
	overlay.queue_redraw()
	await process_frame
	await _image(file)
	print("BAKED ", file.get_position(), " bytes for ", art.sources.size(), " members, no live poses")
	file.close()
	world.stop(0)
