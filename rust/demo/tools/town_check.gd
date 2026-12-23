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


func _impact(town: Town) -> void:
	var replica := preload("res://tools/castle_replica.gd").new()
	replica.town_kinds = town._kinds
	var data := PackedByteArray([6,0,0,0,1,1,1,110,14,5,0,0,0])
	data.resize(13+14*28)
	for i in 14:
		data.encode_float(13+i*28+24,1.)
	var lots := {}
	check(replica._town(data,6,lots),"valid impact")
	replica.ruins = lots
	check(not replica._town(data.slice(0,-1),6,{}),"truncated pose")
	check(not replica._town(PackedByteArray([9,0,0,0,0,0,0]),9,{}),"lost ruin")
	data.encode_float(13,INF)
	check(not replica._town(data,6,{}),"non-finite rubble")
	data.encode_float(13,0.)
	data[7] = 126
	check(not replica._town(data,6,{}),"unknown house")
	replica.chain = true
	data[7] = 110
	data.insert(13,255)
	data.insert(14,255)
	check(replica._town(data,6,{}),"valid direct source")
	data[13] = 109
	data[14] = 2
	replica.ruins = {}
	check(not replica._town(data,6,{}),"missing parent")
	data[13] = 110
	check(not replica._town(data,6,{}),"self impact")
	check(not replica._town(data.slice(0,14),6,{}),"truncated lineage")
	var delta := PackedByteArray([9,0,0,0,129,1,1,0,0])
	var expanded := replica._expand_town(delta,data)
	check(expanded.size() == data.size() and expanded[0] == 9 and expanded[4] == 1,"settled delta")
	check(replica._expand_town(delta,PackedByteArray()).is_empty(),"missing base")
	delta[7] = 4
	check(replica._expand_town(delta,data).is_empty(),"missing changed block")
	var eye := Vector3(-12,33,-19)
	for broken in [true,false]:
		town.present([[6,{},lots if broken else {}]],6.)
		town.update_detail(eye)
		check(town._ruins.has(110) == broken,"ruin visibility")
		if town._groups.is_empty():
			check(town.get_child(111).visible != broken,"full house visibility")
		else:
			var count := 0
			for batch in town._groups:
				count += batch.visible_instance_count
			check(count == 126-int(broken),"batched house visibility")


func _support(town: Town) -> void:
	var replica := preload("res://tools/castle_replica.gd").new()
	replica.town_kinds = town._kinds
	replica.chain = true
	replica.sections = true
	var packet := PackedByteArray([0,0,0,0,1,1,1,113,10,145,1,0,0,255,255,64])
	packet.encode_u32(0,720)
	packet.resize(16+10*28)
	for i in 10:
		packet.encode_float(16+i*28+24,1.)
	check(not replica._town(packet,720,{}),"old codec accepted a missing deck")
	replica.support_trial = true
	var lots := {}
	check(replica._town(packet,720,lots),"removed deck")
	replica.ruins = lots
	packet[15] = 0
	check(not replica._town(packet,720,{}),"deck reappeared without recovery")
	town.present([[720,{},lots]],720.)
	check(not town._deck.visible,"removed deck still visible")
	town.present([[600,{},{}]],600.)
	check(town._deck.visible,"deck missing after rollback")


func _repeat(town: Town) -> void:
	var replica := preload("res://tools/castle_replica.gd").new()
	replica.town_kinds = town._kinds
	replica.chain = true
	replica.sections = true
	replica.support_trial = true
	replica.repeat_cuts = true
	var packet := PackedByteArray([0,0,0,0,1,1,1,113,10,145,1,0,0,255,255,32])
	packet.encode_u32(0,720)
	packet.resize(16+10*28)
	for i in 10:
		packet.encode_float(16+i*28+24,1.)
	var first := {}
	check(replica._town(packet,720,first),"first half")
	replica.ruins = first
	town.present([[720,{},first]],720.)
	check(town.deck_at(Vector3(-5,2.15,-41),first) == Vector2i(113,0),"pick remaining half")
	check(town.deck_at(Vector3(0,2.15,-41),first).x < 0,"pick removed half")
	check(town.deck_at(Vector3(0,2.15,-50),first).x < 0,"fish market is not a bay")
	packet[15] = 16
	check(not replica._town(packet,720,{}),"cut swapped sides")
	packet[15] = 48
	var both := {}
	check(replica._town(packet,720,both),"second half")
	town.present([[720,{},both]],720.)
	check(not town._bays[113][0].visible and not town._bays[113][1].visible,"missing halves")
	town.present([[710,{},first]],710.)
	check(town._bays[113][0].visible and not town._bays[113][1].visible,"partial rollback")
	town.present([[600,{},{}]],600.)
	check(town._bays[113][0].visible and town._bays[113][1].visible,"full rollback")


func _rooms(town: Town) -> void:
	var replica := preload("res://tools/castle_replica.gd").new()
	replica.town_kinds = town._kinds
	replica.chain = true
	replica.sections = true
	replica.rooms = true
	var pose := town._poses[117]
	for side in 4:
		var direction: Vector3 = [Vector3.FORWARD,Vector3.LEFT,Vector3.BACK,Vector3.RIGHT][side]
		var start := pose*(direction*3.75+Vector3.UP)
		check(town.wall_at(start,pose.basis*(-direction),{}) == Vector2i(117,side),"rotated wall pick")
	var packet := PackedByteArray([6,0,0,0,1,1,1,117,5,5,0,0,0,254,1,11])
	packet.resize(16+5*28)
	for i in 5:
		packet.encode_float(16+i*28+24,1.)
	var first := {}
	check(replica._town(packet,6,first),"supported room")
	replica.ruins = first
	packet[15] = 15
	check(not replica._town(packet,6,{}),"restored bearing without rollback")
	packet[15] = 0
	var free := {}
	check(replica._town(packet,6,free),"room release")
	town.present([[6,{},free]],6.)
	check(town._ruins[117].size()==5,"one upper mesh")
	var mesh: ArrayMesh = town._ruins[117][4].mesh
	check(mesh.get_aabb().size.y>4. and mesh.get_aabb().position.y>2.5,"upper floor bounds")
	town.present([[0,{},{}]],0.)
	check(town._ruins.is_empty(),"intact house after rewind")


# Count the actual triangles at walking height. An offset sample avoids the
# diagonal shared by the two triangles making up each rectangular cap.
func _check_paving(mesh: ArrayMesh, sample: Vector3, location: String) -> void:
	var faces := mesh.get_faces()
	var point := Vector2(sample.x,sample.z)
	var hits := 0
	for i in range(0,faces.size(),3):
		var a := faces[i]
		var b := faces[i+1]
		var c := faces[i+2]
		if absf(a.y-sample.y) > .001 or absf(b.y-sample.y) > .001 or absf(c.y-sample.y) > .001:
			continue
		if Geometry2D.point_is_inside_triangle(point,Vector2(a.x,a.z),Vector2(b.x,b.z),Vector2(c.x,c.z)):
			hits += 1
	check(hits == 1,location+" has "+str(hits)+" overlapping paving faces")


func _initialize() -> void:
	_member_mesh()
	var field := VoxelGeneratorFjord.new()
	field.seed = 731
	var reference := Town.new()
	var full := reference.build(field,false,false)
	var streets: ArrayMesh = reference.get_child(0).mesh
	_check_paving(streets,Vector3(-16.3,2.15,-61.1),"quay")
	_check_paving(streets,reference._lots.values()[0]+Vector3(3.2,0,1.1),"terrace")
	var plan := FileAccess.get_file_as_string(ProjectSettings.globalize_path("res://../voxel-jolt/src/town_sites.json"))
	check(plan.strip_edges().to_utf8_buffer() == reference.plan_bytes(),"outdated Jolt layout")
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
		town.mobile_district = low
		var stats := town.build(field,true,low)
		if low:
			check(stats.near == 33.,"district detail radius")
			check(town._fragment(1,1,true) == town._fragment(1,1,true),"fragment cache")
			check(town._fragment(1,1,true) != town._fragment(1,1,false),"split geometry collision")
		check(stats.layout == full.layout and town._poses == reference._poses,"changed layout")
		_impact(town)
		_rooms(town)
		var trial := Town.new()
		trial.support_trial = true
		var trial_stats := trial.build(field,true,low)
		check(trial_stats.layout == full.layout and trial_stats.groups == stats.groups+1,"support bay layout")
		_support(trial)
		trial.free()
		var repeated := Town.new()
		repeated.repeat_cuts = true
		var repeat_stats := repeated.build(field,true,low)
		check(repeat_stats.layout == full.layout and repeat_stats.groups == stats.groups+22,"all quay halves")
		_repeat(repeated)
		repeated.free()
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
