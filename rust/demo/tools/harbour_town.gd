extends Node3D
## Harbour city around the live castle. Build the lots once, independently
## of camera hardware, and keep the layout identical across detail levels.
const Art = preload("res://tools/town_art.gd")
const TYPES := 12
const STEP := 9
const ORIGIN := Vector2i(-133,-122)
const UP := Vector3.UP
const TERRACE_CAP := .18
const QUAY_CAP := .34
const QUAY_LIP := .12
var _lots := {}
var _poses: Array[Transform3D] = []
var _kinds := PackedInt32Array()
var _groups: Array[MultiMesh] = []
var mobile_district := false
var support_trial := false
var repeat_cuts := false
var _bays := {}
var _deck: MeshInstance3D
var _fragments := {}
var _ruins := {}
var _previous := Vector3.INF
var _near := 0.
var _material := StandardMaterial3D.new()
var _street := Art.new()
var _signature := PackedInt32Array()
var markets := 0
var towers := 0
var _districts := {"ridge":0,"south":0,"quays":0,"west":0}


func _cell(x: float, z: float) -> Vector2i:
	return Vector2i(roundi((x-ORIGIN.x)/STEP),roundi((z-ORIGIN.y)/STEP))


func reserved(x: float, z: float) -> bool:
	return _lots.has(_cell(x,z)) or (x >= -27 and x < 21 and z >= -96 and z < -25) \
		or (x >= -63 and x < -31 and z > -129 and z < -116) \
		or (x >= -62 and x <= -49 and z >= -104 and z <= -80)


func _building(pos: Vector3, yaw: float, kind: int, district: String) -> void:
	_poses.append(Transform3D(Basis(UP,yaw),pos))
	_kinds.append(kind)
	_districts[district] += 1
	_signature.append_array(PackedInt32Array([roundi(pos.x*100),roundi(pos.y*100),roundi(pos.z*100),roundi(yaw*100),kind]))


func _terraces(field: VoxelGeneratorFjord) -> void:
	for row in range(-1,18):
		for col in range(-1,13):
			var key := Vector2i(col,row)
			var site := ORIGIN+key*STEP
			var x := site.x
			var z := site.y
			# Leave the ramparts, bridge, gallery, cave and cabin clear.
			if (x >= -61 and x <= -34 and z == -122) or (x >= -61 and x <= -48 and z >= -104 and z <= -77) \
					or (x >= -78 and x <= -29 and z >= -77 and z <= -34) \
					or (x >= -117 and x <= -74 and z >= -66 and z <= -32) \
					or (x > -33 and z < -25) or (x > -18 and z > -26) \
					or (absf(x+40)<8 and absf(z+25)<8):
				continue
			var low := INF
			var high := -INF
			for dx in [-3.6,0.,3.6]:
				for dz in [-3.6,0.,3.6]:
					var y := field.height_at(x+dx,z+dz)
					low = minf(low,y)
					high = maxf(high,y)
			if high < 2. or high > 45. or high-low > 10.5 or low < -1.5:
				continue
			var seed_id := posmod(col*67+row*23+col*row*13,197)
			if seed_id%18 == 3 and site != Vector2i(-97,-95):
				continue
			var top := ceilf(high*2.)*.5+.15
			var base := floorf(low)-3.
			var p := Vector3(x,top,z)
			_lots[key] = p
			# Only the paving reaches the walking plane. Coplanar stone flickers
			# through the lighter cap as the camera moves.
			var height := top-base-TERRACE_CAP
			_street.box(p-UP*(TERRACE_CAP+height*.5),Vector3(8.96,height,8.96),Art.STONE.darkened(.13))
			_street.box(p-UP*(TERRACE_CAP*.5),Vector3(9.,TERRACE_CAP,9.),Color("b69b7a"))
			# Pale coping and buttresses break up the downhill retaining walls.
			for side in [-1,1]:
				for axis in [Vector3.RIGHT,Vector3.BACK]:
					var normal: Vector3 = side*axis
					var outside := p+normal*4.5
					if field.height_at(outside.x,outside.z) < top-2.:
						if field.height_at(outside.x,outside.z) < top-4.:
							_street.arcade(outside,normal)
						for corner in [-1,1]:
							var offset: Vector3 = normal.cross(UP)*(corner*3.84)
							_street.box(outside+offset-UP*(TERRACE_CAP+height*.5),Vector3(.43,height,.43),Color("74696a"))
						_street.box(outside-UP*.46,Vector3(8.9,.3,8.9)-normal.abs()*8.6,Art.LIME)
			if site in [Vector2i(-124,-59),Vector2i(-61,4),Vector2i(-97,-95)]:
				towers += 1
				_street.belfry(p,false)
			elif seed_id%13 == 2:
				_market(p)
			else:
				var yaw := (col%2)*PI + (PI*.5 if x < -85 else 0.)
				var district := "south" if z > -34 else ("ridge" if z < -68 else "west")
				_building(p,yaw,seed_id%TYPES,district)
	# Step the kerbs between neighbouring terrace heights.
	for key in _lots:
		var p: Vector3 = _lots[key]
		for step in [Vector2i.RIGHT,Vector2i.DOWN]:
			if not _lots.has(key+step):
				continue
			var other: Vector3 = _lots[key+step]
			var rise := other.y-p.y
			if absf(rise)<.25:
				continue
			var direction := Vector3(step.x,0,step.y)*signf(rise)
			var landing := (other+p)*.5+UP*absf(rise)*.5
			if absf(rise) > 1.8:
				_street.box(landing+UP*.23,Vector3(8.,.46,8.)-direction.abs()*7.68,Art.LIME)
			else:
				for i in 4:
					var step_height := absf(rise)*(i+1)*.2
					_street.box(landing-direction*(1.125-.31*i)-UP*(absf(rise)-step_height*.5),
						Vector3(1.7,step_height,1.7)-direction.abs()*1.38,Art.STONE)


func _market(p: Vector3) -> void:
	markets += 1
	for side in [-1,1]:
		var center := p+Vector3(2.35*side,0,0)
		_street.box(center+UP*.51,Vector3(2.8,1.,3.5),Art.OAK)
		for edge in [-1,1]:
			_street.box(center+Vector3(0,1.32,1.64*edge),Vector3(.16,2.64,.16),Art.BEAM)
		for i in 6:
			_street.box(center+Vector3(0,2.5,i*.62-1.55),Vector3(3.2,.19,.63),
				Art.LIME if i%2 else (Art.RED if side>0 else Art.COPPER))


func _slab(art: Art, x: float, z: float, width: float, length: float, height: float) -> void:
	var stone_top := height-QUAY_CAP
	art.box(Vector3(x,(stone_top-4.)*.5,z),Vector3(width,stone_top+4.,length),Art.STONE.darkened(.26))
	art.box(Vector3(x,height-QUAY_CAP*.5,z),Vector3(width+2.*QUAY_LIP,QUAY_CAP,length),Art.LIME)


func _quay(x: float, z: float, width: float, length: float, height: float) -> void:
	# The removable bay spans z = -46 to -38. Leave the pilings standing.
	if repeat_cuts and z == -54.:
		_slab(_street,x,-70.75,width,1.5,height)
		_slab(_street,x,-37.25,width,1.5,height)
		if x == -3.:
			_slab(_street,x,-50.,width,8.,height)
	elif support_trial and x == -3. and z == -54.:
		_slab(_street,x,-58.75,width,25.5,height)
		_slab(_street,x,-37.25,width,1.5,height)
	else:
		_slab(_street,x,z,width,length,height)
	for side in [-1,1]:
		for i in range(0,int(length),4):
			_street.box(Vector3(x+side*width*.5,height*.5,z-length*.5+i+.65),Vector3(.4,height+1.,.4),Art.BEAM)


func _harbour() -> void:
	# Three long quays, a fish market and the lantern island flank a shipping lane.
	for x in [-20.,-3.,14.]:
		_quay(x,-54,11.,35.,2.15)
		for i in 4:
			var p := Vector3(x,2.15,-66.+8.*i)
			if x == -3 and i == 2:
				_market(p)
			else:
				_building(p,PI*.5 if x<0 else -PI*.5,(i*5+int(x)+24)%TYPES,"quays")
		for i in 3:
			if not repeat_cuts or (x == -3. and i == 2):
				_street.box(Vector3(x+4.,2.75,-66.+8.*i),Vector3(1.3,1.2,1.3),Art.OAK)
	# Join the castle landing to the merchants and the southern road.
	_street.box(Vector3(-21,1.56,-73.25),Vector3(2.6,.38,4.),Art.OAK)
	for i in 5:
		_street.box(Vector3(-21,1.67+i*.1,-73.7+i*.49),Vector3(2.6,.2,.51),Art.OAK)
	_quay(-20.,-32.,11.,9.,2.15)
	_market(Vector3(-20.,2.15,-32.))
	_street.box(Vector3(-19.,2.88,-27.),Vector3(3.2,.36,9.),Art.OAK,Basis(Vector3.RIGHT,-.21))
	# Crossings stop at the edge of each quay.
	for x in [-11.5,5.5]:
		for z in [-68.,-39.]:
			_street.box(Vector3(x,1.92,z),Vector3(6.-2.*QUAY_LIP,.46,3.2),Art.OAK)
			for side in [-1,1]:
				_street.box(Vector3(x,2.59,z+1.5*side),Vector3(6.,.82,.15),Art.BEAM)
	_quay(-11.,-86.,26.,12.,6.15)
	for i in 3:
		_building(Vector3(-19.+8*i,6.15,-86.),PI,(5*i+2)%TYPES,"quays")
	_street.box(Vector3(-15.,4.,-76.5),Vector3(2.6,.36,9.54),Art.OAK,Basis(Vector3.RIGHT,.48))
	for side in [-1,1]:
		_street.box(Vector3(-15.+1.3*side,4.55,-76.5),Vector3(.16,.66,9.54),Art.BEAM,Basis(Vector3.RIGHT,.48))
	_quay(-34.,-99.,9.,10.,2.)
	towers += 1
	_street.belfry(Vector3(-34,2,-99),true)
	_quay(-55.,-92.,11.,22.,2.8)
	_street.box(Vector3(-61.,2.28,-91.),Vector3(2.,.38,29.),Art.OAK)
	_street.box(Vector3(-55.,2.56,-82.),Vector3(6.,.38,8.),Art.OAK)
	_quay(-48.,-123.,27.,10.,3.2)
	for i in 3:
		_building(Vector3(-56.+i*8.,3.2,-123.),0.,9-i,"quays")
	for i in 2:
		_building(Vector3(-55.,2.8,-97.+9.*i),PI*.5,4+i,"quays")
	for i in 4:
		var x: float = [-41.,-49.,-30.,-11.][i]
		_street.boat(Vector3(x,0.,[-102.,-112.,-86.,-109.][i]),.25+i*.61,Art.RED if i%2 else Art.COPPER)
	for x in [-11.5,5.5]:
		_street.boat(Vector3(x,0.,-58.),0.,Art.RED if x<0 else Art.COPPER)


func _mesh(mesh: Mesh, pose: Transform3D) -> void:
	var model := MeshInstance3D.new()
	model.mesh = mesh
	model.material_override = _material
	model.transform = pose
	add_child(model)


func build(field: VoxelGeneratorFjord, optimized: bool, low: bool) -> Dictionary:
	var start := Time.get_ticks_usec()
	_material.vertex_color_use_as_albedo = true
	_material.vertex_color_is_srgb = true
	_material.roughness = .86
	_terraces(field)
	_harbour()
	_mesh(_street.finish(),Transform3D.IDENTITY)
	var models: Array[ArrayMesh] = []
	for kind in TYPES:
		models.append(Art.new().house(kind,true))
	# A16 benefits from batching. High keeps individual meshes and
	# frustum culling down to the last house, even on the opposite ridge.
	if optimized and low:
		_near = 33. if mobile_district else 43.
		for i in TYPES*2:
			var batch := MultiMesh.new()
			batch.transform_format = MultiMesh.TRANSFORM_3D
			batch.mesh = models[i] if i<TYPES else Art.new().house(i-TYPES,false)
			batch.instance_count = _kinds.count(i%TYPES)
			batch.visible_instance_count = 0
			var node := MultiMeshInstance3D.new()
			node.multimesh = batch
			node.material_override = _material
			if i >= TYPES:
				node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
			add_child(node)
			_groups.append(batch)
		update_detail(Vector3.ZERO)
	else:
		for i in _poses.size():
			_mesh(models[_kinds[i]],_poses[i])
	if repeat_cuts:
		for lot in range(107,118):
			var center := _poses[lot].origin
			_bays[lot] = []
			for side in 2:
				var art := Art.new()
				var part_width := 5.5+QUAY_LIP
				var x := center.x+(side-.5)*part_width
				art.box(Vector3(x,(center.y-QUAY_CAP-4.)*.5,center.z),Vector3(5.5,center.y-QUAY_CAP+4.,8.),Art.STONE.darkened(.26))
				art.box(Vector3(x,center.y-QUAY_CAP*.5,center.z),Vector3(part_width,QUAY_CAP,8.),Art.LIME)
				if side == 1 and center.z < -42.:
					art.box(center+Vector3(4.,.6,0),Vector3(1.3,1.2,1.3),Art.OAK)
				_mesh(art.finish(),Transform3D.IDENTITY)
				_bays[lot].append(get_child(-1))
	elif support_trial:
		var slab := Art.new()
		_slab(slab,-3.,-42.,11.,8.,2.15)
		_mesh(slab.finish(),Transform3D.IDENTITY)
		_deck = get_child(-1)
	return {"houses":_poses.size(), "districts":_districts, "plots":_lots.size(),
		"markets":markets, "towers":towers, "boats":6,
		"layout":hash(_signature), "groups":get_child_count(), "near":_near,
		"build_ms":snappedf((Time.get_ticks_usec()-start)*.001,.1)}


## Make the streets and the houses solid. The houses of one kind share a shape.
func make_solid(layer: int) -> void:
	var body := StaticBody3D.new()
	body.collision_layer = layer
	body.collision_mask = 0
	add_child(body)
	var shapes: Array[Shape3D] = []
	for kind in TYPES:
		shapes.append(Art.new().house(kind, false).create_trimesh_shape())
	_solid(body, get_child(0).mesh.create_trimesh_shape(), Transform3D.IDENTITY)
	for i in _poses.size():
		_solid(body, shapes[_kinds[i]], _poses[i])


func _solid(body: StaticBody3D, shape: Shape3D, pose: Transform3D) -> void:
	var collider := CollisionShape3D.new()
	collider.shape = shape
	collider.transform = pose
	body.add_child(collider)


func update_detail(eye: Vector3) -> void:
	if _groups.is_empty() or _previous.distance_squared_to(eye)<16.:
		return
	_previous = eye
	var counts := PackedInt32Array()
	counts.resize(_groups.size())
	for i in _poses.size():
		if _ruins.has(i):
			continue
		var pose := _poses[i]
		var far := eye.distance_squared_to(pose.origin+UP*4.) > _near*_near
		var index := _kinds[i]+(TYPES if far else 0)
		_groups[index].set_instance_transform(counts[index],pose)
		counts[index] += 1
	for i in counts.size():
		_groups[i].visible_instance_count = counts[i]


static func view(camera: Camera3D, explorer, tick: float) -> void:
	var t := clampf(tick/780.,0.,1.)
	var angle := lerpf(-1.39,1.68,t)
	var span := 102.-25.*sin(PI*t)
	var eye := Vector3(-56.+cos(angle)*span,94.-66.*sin(PI*t),-55.+sin(angle)*span)
	var focus := Vector3(-56.+15.*sin(PI*t),16.+1.*sin(PI*t),-56.)
	camera.fov = 61.
	camera.near = .15
	explorer.place(eye,focus)


func plan_bytes() -> PackedByteArray:
	return JSON.stringify(Array(_signature)).to_utf8_buffer()


func _fragment(kind: int, index: int, split: bool) -> ArrayMesh:
	if not mobile_district:
		return Art.new().fragment(kind,index,split)
	var key := Vector3i(kind,index,int(split))
	if not _fragments.has(key):
		_fragments[key] = Art.new().fragment(kind,index,split)
	return _fragments[key]


func wall_at(origin: Vector3, ray: Vector3, ruins: Dictionary) -> Vector2i:
	var best := INF
	var result := Vector2i(-1,-1)
	for lot in _poses.size():
		if ruins.has(lot) and not ruins[lot].room:
			continue
		var mask: int = ruins[lot].bearing if ruins.has(lot) else 15
		var local := _poses[lot].affine_inverse()
		var start := local*origin
		var direction := local.basis*ray
		var w := 2.45+.18*(_kinds[lot]%4)
		var d := 2.8+.17*(_kinds[lot]%3)
		for index in 4:
			if not (mask & (1<<index)):
				continue
			var side := -1. if index<2 else 1.
			var half := Vector3(w,1.275,.15) if index%2==0 else Vector3(.15,1.275,d-.33)
			var center := UP*1.275+side*(Vector3.BACK*(d-.16) if index%2==0 else Vector3.RIGHT*(w-.16))
			var hit = AABB(center-half,2.*half).intersects_ray(start,direction)
			if hit != null and start.distance_squared_to(hit)<best:
				best = start.distance_squared_to(hit)
				result = Vector2i(lot,index)
	return result


func deck_at(point: Vector3, ruins: Dictionary) -> Vector2i:
	for lot in _bays:
		if not ruins.has(lot):
			continue
		var delta: Vector3 = point-_poses[lot].origin
		if absf(delta.x) <= 5.5 and delta.z >= -4. and delta.z < 4.:
			var side := int(delta.x >= 0.)
			if not (ruins[lot].cut_mask & (1<<side)):
				return Vector2i(lot,side)
	return Vector2i(-1,-1)


func present(frames: Array, clock: float) -> void:
	var first: Dictionary = frames[0][2]
	for lot in _bays:
		var mask: int = first[lot].cut_mask if first.has(lot) else 0
		for side in 2:
			var visible_now := not bool(mask & (1<<side))
			var bay: MeshInstance3D = _bays[lot][side]
			if bay.visible != visible_now:
				bay.visible = visible_now
				print("CASTLE BAY tick=",frames[0][0]," lot=",lot," side=",side," intact=",visible_now)
	if _deck:
		var intact: bool = not first.has(113) or not first[113].removed
		if _deck.visible != intact:
			_deck.visible = intact
			print("CASTLE DECK tick=",frames[0][0]," intact=",intact)
	var last: Dictionary = frames[1][2] if frames.size() > 1 else first
	var blend := 0.
	if frames.size() > 1:
		blend = clampf((clock-frames[0][0])/(frames[1][0]-frames[0][0]),0.,1.)
	# Reconnecting to an earlier checkpoint can restore intact lots.
	for lot in _ruins.keys():
		if not last.has(lot):
			for part in _ruins[lot]:
				part.queue_free()
			_ruins.erase(lot)
			if _groups.is_empty():
				get_child(lot+1).visible = true
			_previous = Vector3.INF
	for lot in last:
		var record: Dictionary = last[lot]
		if clock < record.hit:
			continue
		if not _ruins.has(lot):
			var parts := []
			for i in record.parts.size():
				var kind := _kinds[lot]
				if record.room and i == 4 and record.panel == 1:
					_mesh(Art.new().upper_room(kind),record.parts[i])
				elif record.room and i == record.parts.size()-1:
					_mesh(Art.new().floor_mesh(kind),record.parts[i])
				else:
					_mesh(_fragment(kind,i,record.split),record.parts[i])
				if mobile_district and not record.room:
					# Keep the broad roof shadows. Small wall panels still receive light.
					var count: int = record.parts.size()
					var roof: bool = (i+1)%(count/2) == 0 if record.split else i >= count-2
					if not roof:
						get_child(-1).cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
				parts.append(get_child(-1))
			if _groups.is_empty():
				get_child(lot+1).visible = false
			_ruins[lot] = parts
			_previous = Vector3.INF
			if record.source >= 0 and not record.room:
				print("CASTLE CHAIN source=",record.source," panel=",record.panel," target=",lot," tick=",record.hit)
			print("CASTLE BREAK lot=",lot," tick=",record.hit," panels=",parts.size())
		for i in record.parts.size():
			var pose: Transform3D = record.parts[i]
			if first.has(lot):
				pose = first[lot].parts[i].interpolate_with(pose,blend)
			if record.room and i<4:
				pose.basis = pose.basis.scaled_local(Vector3(1.,2.55/2.32,1.))
			_ruins[lot][i].transform = pose
		if record.room and first.has(lot) and _ruins[lot][0].get_meta("mask",15) != first[lot].bearing:
			_ruins[lot][0].set_meta("mask",first[lot].bearing)
			print("CASTLE ROOM tick=",frames[0][0]," lot=",lot," remaining=",first[lot].bearing)


static func impact_view(camera: Camera3D, explorer, tick: float, chain := false, support := false, repeat := false, rooms := false) -> void:
	var approach := smoothstep(0.,300.,tick)
	var fall := smoothstep(245.,394.,tick)
	var orbit := smoothstep(380.,780.,tick)
	var eye := Vector3(-2,64,18).lerp(Vector3(-12,33,-19),approach)
	eye = eye.lerp(Vector3(-13,22,-24),fall)
	eye = eye.lerp(Vector3(10,30,-35),orbit)
	var focus := Vector3(-41,30,-46).lerp(Vector3(-21,23,-44),approach)
	focus = focus.lerp(Vector3(-16,7,-45),fall).lerp(Vector3(-17,4,-47),orbit)
	if chain:
		var turn := smoothstep(230.,395.,tick)
		var drift := smoothstep(400.,540.,tick)
		var pull := smoothstep(610.,780.,tick)
		eye = eye.lerp(Vector3(1,21,-45.-drift*14.),turn).lerp(Vector3(12,40,-37),pull)
		focus = focus.lerp(Vector3(-20,7,-48.-drift*10.),turn).lerp(Vector3(-20,7,-51),pull)
	if rooms:
		var pass_weight := smoothstep(180.,420.,tick)
		eye = eye.lerp(Vector3(1.5,8.,-34.5),pass_weight)
		focus = focus.lerp(Vector3(14.,5.7,-42.),pass_weight)
	elif repeat:
		var approach_piers := smoothstep(410.,565.,tick)
		eye = eye.lerp(Vector3(-11.,24.,-26.),approach_piers)
		focus = focus.lerp(Vector3(-11.,1.,-42.),approach_piers)
	elif support:
		var pass_weight := smoothstep(478.,640.,tick)
		eye = eye.lerp(Vector3(2.,11.,-32.),pass_weight)
		focus = focus.lerp(Vector3(-3.,1.,-42.),pass_weight)
	camera.fov = 59.
	camera.near = 4.
	explorer.place(eye,focus)
