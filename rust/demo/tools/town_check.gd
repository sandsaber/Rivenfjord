extends SceneTree
## Layout and LOD regression. The headless driver cannot read GPU poses,
## so compare the planned transforms and the counts in both detail bands.
const Town = preload("res://tools/harbour_town.gd")
var failed := false


func check(ok: bool, message: String) -> void:
	if not ok:
		printerr("TOWN FAIL ",message)
		failed = true


func _member_mesh() -> void:
	var model := Node3D.new()
	var tiles := []
	var paint := StandardMaterial3D.new()
	var other := StandardMaterial3D.new()
	for i in 3:
		var tile := MeshInstance3D.new()
		var surface := SurfaceTool.new()
		surface.begin(Mesh.PRIMITIVE_TRIANGLES)
		surface.set_material(paint if i < 2 else other)
		for point in [Vector3.ZERO,Vector3.UP,Vector3.RIGHT]:
			surface.set_normal(Vector3.BACK)
			surface.set_uv(Vector2(point.x,point.y))
			surface.add_vertex(point+Vector3.RIGHT*i*3.)
		tile.mesh = surface.commit()
		tiles.append(tile)
	var merged := preload("res://tools/castle_models.gd")._merge_tiles(model,tiles)
	check(merged == Vector2i(3,2),"material grouping")
	var mesh: ArrayMesh = model.get_child(0).mesh
	check(mesh.surface_get_material(0) == paint and mesh.surface_get_material(1) == other,"material changed")
	check(mesh.surface_get_array_len(0) == 6 and mesh.surface_get_array_len(1) == 3,"missing triangle")
	check(mesh.surface_get_arrays(0)[Mesh.ARRAY_TEX_UV].size() == 6,"lost UVs")
	var bounds: Array = model.get_child(0).get_meta("pick_boxes")
	check(bounds.size() == 3 and not bounds.any(func(b): return b.has_point(Vector3(2,.1,0))),"pick gap")
	model.free()
	for tile in tiles:
		tile.free()


func _initialize() -> void:
	_member_mesh()
	var field := VoxelGeneratorFjord.new()
	field.seed = 731
	var reference := Town.new()
	var full := reference.build(field,false,false)
	check(full.houses > 100 and full.groups == full.houses+1,"full house count")
	check(full.towers >= 3 and full.markets > 0 and full.boats == 6,"landmarks")
	for district in full.districts:
		check(full.districts[district] >= 10,"empty district "+district)
	for i in reference._poses.size():
		var p := reference._poses[i].origin
		check(p.is_finite() and p.y > 0.,"invalid site")
		check(reference.reserved(p.x,p.z),"unreserved plot "+str(p))
		for j in i:
			var q := reference._poses[j].origin
			check(absf(p.x-q.x) >= 7.5 or absf(p.z-q.z) >= 7.5,"overlapping houses")
	for low in [true,false]:
		var town := Town.new()
		var stats := town.build(field,true,low)
		check(stats.layout == full.layout and town._poses == reference._poses,"changed layout")
		if not low:
			check(stats.groups == full.groups and town._groups.is_empty(),"high keeps complete facades")
			town.free()
			continue
		check(stats.groups == 2*Town.TYPES+1,"batch count")
		for eye in [Vector3(-19,10,-67),Vector3(-138,44,-105),Vector3(250,220,350)]:
			town.update_detail(eye)
			var near := 0
			for i in Town.TYPES:
				var a := town._groups[i]
				var b := town._groups[i+Town.TYPES]
				near += a.visible_instance_count
				check(a.visible_instance_count+b.visible_instance_count == town._kinds.count(i),"lost instance")
				check(a.mesh.get_aabb().size.y > 5. and b.mesh.get_aabb().size.y > 5.,"empty house")
				check(a.mesh.surface_get_array_index_len(0) > b.mesh.surface_get_array_index_len(0),"no simplification")
			check((near > 0) == (eye.x < 200),"distance selection")
		town.free()
	reference.free()
	print("TOWN ", "FAIL" if failed else "PASS", " ",full)
	quit(int(failed))
