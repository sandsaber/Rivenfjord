extends "res://tools/gallery.gd"
## One release library, three independent policies, identical occupied input.
const MODES := ["oblique","compact","voronoi"]
const CASES := ["star","slashes","beam"]
const FRAMES := 180
const PITCH := 0.09375
const SIZE := Vector3(6.375,4.5,1.5)
const CENTER := Vector3(0,3.75,0)
const PALETTE := ["f3aa52","5595ae","d65e42","75b599","e1ca85","8c7597","cb8049","4b8190"]
var eye := Camera3D.new()
var original: ArrayMesh
var template: RivenVolume
var current: RivenVolume
var slab: StaticBody3D
var moving: Array[RigidBody3D] = []
var finish: StandardMaterial3D
var core_finish: StandardMaterial3D


func _prepare() -> bool:
	actor.free()
	pool.free()
	var sky := Atmosphere.new()
	add_child(sky)
	sky.setup(true)
	var generator := VoxelGeneratorFjord.new()
	generator.seed = 731
	castle.position = Vector3(69,-25,19)
	add_child(castle)
	castle.setup(generator)
	add_child(eye)
	var quay := StaticBody3D.new()
	add_child(quay)
	_box(quay,Vector3(0,.45,0),Vector3(17,2.1,13),"granite")
	_shape(quay,Vector3(17,2.1,13),Vector3(0,.45,0))
	for x in [-4.3,4.3]:
		_box(quay,Vector3(x,3.35,-.65),Vector3(.44,3.7,.54),"oak")
		_box(quay,Vector3(x,1.88,-.65),Vector3(.88,.76,.98),"pale")
		_box(quay,Vector3(x,5.25,-.65),Vector3(.68,.21,.76),"copper")
	original = castle._solids.box(SIZE)
	template = RivenVolume.new()
	return template.prepare(original,Vector3.ONE,PITCH,2,false,false,true) and template.poll()==1


func _contour(kind: String, stroke: int) -> PackedVector3Array:
	var polygon := PackedVector3Array()
	if kind == "star":
		for i in 10:
			var a := i*PI/5.
			var r := 1.97 if i%2==0 else .96
			polygon.append(Vector3(sin(a)*r,cos(a)*r,0))
	elif kind == "slashes":
		# Two displaced, inclined blade sweeps with pointed ends.
		var rot := Basis(Vector3.UP,.23)*Basis(Vector3.BACK,.29)
		for p in [Vector2(-2.78,0),Vector2(-1.6,-.36),Vector2(1.95,-.26),
				Vector2(2.78,.08),Vector2(-1.5,.4)]:
			polygon.append(rot*Vector3(p.x,p.y+(.68 if stroke==0 else -.68),0))
	else:
		for p in [Vector2(-3.6,.68),Vector2(-1.2,-.44),Vector2(-.33,.33),
				Vector2(.89,-.61),Vector2(3.6,.54)]:
			polygon.append(Vector3(p.x,p.y,0))
		for i in range(4,-1,-1):
			polygon.append(polygon[i]-Vector3.UP*.68)
	return polygon


func _reset(kind: String) -> bool:
	current = template.fork_edit()
	if not current.set_mode(0 if kind == "beam" else 1) or not current.set_simplify_cuts(trial!="oblique"):
		return false
	current.set_adaptive_support(true)
	finish = castle._finish.paint.oak if kind=="beam" else castle._finish.paint.pale
	core_finish = castle._finish.paint.wood_core if kind=="beam" else castle.stone_core()
	if film:
		slab = StaticBody3D.new()
		slab.position = CENTER
		add_child(slab)
		var view := MeshInstance3D.new()
		view.mesh = original
		view.material_override = finish
		slab.add_child(view)
	return true


func _read(v: RivenVolume, body: Node3D, tint: int, row: Dictionary, exterior: HashingContext) -> void:
	var paint := finish
	if film and tint >= 0:
		paint = finish.duplicate()
		paint.albedo_color = Color(PALETTE[tint%PALETTE.size()])
	while v.tiles_left()>0:
		for tile in v.take_tiles(64):
			var mesh: ArrayMesh = tile.mesh
			if not mesh:
				continue
			var view: MeshInstance3D
			if film:
				view = MeshInstance3D.new()
				view.mesh = mesh
				body.add_child(view)
			for i in mesh.get_surface_count():
				var n := mesh.surface_get_array_len(i)/3
				row.triangles += n
				var inside: bool = tile.slots[i] == -1
				if inside:
					row.interior += n
				else:
					exterior.update(var_to_bytes([tile.coord,tile.slots[i],mesh.surface_get_arrays(i)]))
				if film:
					view.set_surface_override_material(i,core_finish if inside else paint)
			if film and body == slab:
				var collider := CollisionShape3D.new()
				collider.shape = mesh.create_trimesh_shape()
				slab.add_child(collider)


func _cut(kind: String, stroke: int) -> Dictionary:
	var points := _contour(kind,stroke)
	var site_seed := 731+stroke if trial=="voronoi" else -1
	var before := current.solid_count()
	var pieces := 8 if kind=="star" else 6
	# Republish all tiles so totals include the complete surviving wall.
	current.invalidate_all()
	var start := Time.get_ticks_usec()
	if not current.rebuild_slice(points,1.12,pieces,false,4,8,4,[],site_seed) or current.poll()!=1:
		_error("Slice failed "+current.error_message())
		return {}
	var us := Time.get_ticks_usec()-start
	var released := current.take_fragments()
	var count: int = current.stats().impact_pieces
	var row := {"case":kind,"stroke":stroke,"us":us,"before":before,"wall":current.solid_count(),
		"triangles":0,"interior":0,"pieces":count,"sizes":[],"fragments":[],
		"parent":current.delta_base64().sha256_text()}
	if film:
		slab.free()
		slab = StaticBody3D.new()
		slab.collision_layer = 2
		slab.collision_mask = 0
		slab.position = CENTER
		add_child(slab)
	var exterior := HashingContext.new()
	exterior.start(HashingContext.HASH_SHA256)
	_read(current,slab,-1,row,exterior)
	for i in released.size():
		var part: RivenVolume = released[i]
		var body: RigidBody3D
		row.sizes.append(part.solid_count())
		row.fragments.append(part.delta_base64().sha256_text())
		if film:
			body = RigidBody3D.new()
			body.freeze = true
			body.collision_layer = 4
			body.collision_mask = 1
			body.position = CENTER
			body.mass = part.solid_count()*PITCH*PITCH*PITCH*400.
			body.center_of_mass_mode = RigidBody3D.CENTER_OF_MASS_MODE_CUSTOM
			var props := part.mass_boxes(128)
			body.center_of_mass = props.center
			body.inertia = props.inertia*body.mass
			for box: AABB in props.boxes:
				_shape(body,box.size,box.get_center())
			add_child(body)
			moving.append(body)
			body.set_meta("loose",i>=count)
		_read(part,body,i if i<count else -1,row,exterior)
	row["exterior"] = exterior.finish().hex_encode()
	return row


func _launch() -> void:
	for body in moving:
		if not body.freeze:
			continue
		var p := body.center_of_mass
		body.freeze = false
		body.sleeping = false
		if body.get_meta("loose"):
			body.collision_mask = 3
			body.linear_velocity = Vector3(.15,0,.35)
		else:
			# The cut has zero kerf. Give pieces a common extraction
			# interval before enabling contacts with the slab and siblings.
			body.linear_velocity = Vector3(p.x*.62,1.35+p.y*.46,4.65+p.x*.18)
			body.angular_velocity = Vector3(p.y*.77,p.x*.8,-p.x*.52)


func _run() -> void:
	var port := int(OS.get_environment("RV_GALLERY_PORT")) if OS.has_environment("RV_GALLERY_PORT") else 42910
	if socket.connect_to_host("127.0.0.1",port)!=OK:
		get_tree().quit(2)
		return
	var until := Time.get_ticks_msec()+10000
	while socket.get_status()!=StreamPeerTCP.STATUS_CONNECTED or socket.get_available_bytes()<2:
		socket.poll()
		if Time.get_ticks_msec()>until:
			get_tree().quit(2)
			return
		OS.delay_msec(1)
	trial = MODES[socket.get_u8()]
	film = socket.get_u8()==1
	report = {"platform":OS.get_name(),"trial":trial,"runs":[],"errors":[]}
	if not _prepare():
		_error("Preparation failed "+template.error_message())
		get_tree().quit(2)
		return
	await get_tree().process_frame
	report["solver"] = get_world_3d().direct_space_state.get_class()
	for repeat in (1 if film else 6):
		var run := []
		for k in CASES.size():
			var kind: String = CASES[k]
			if not _reset(kind):
				_error("Reset failed")
				break
			if film:
				for i in FRAMES:
					var f := smoothstep(0.,175.,i)
					eye.position = CENTER + Vector3(2.4-4.8*f,1.25+f,10.6+f)
					eye.fov = 32.
					eye.look_at(CENTER+Vector3(0,-.17,.7))
					if i==30 or (i==104 and kind=="slashes"):
						run.append(_cut(kind,int(i>30)))
					if i==54 or (i==124 and kind=="slashes"):
						_launch()
					for body in moving:
						if not body.freeze and body.collision_mask==1 and body.position.z>2.:
							body.collision_mask = 7
					if i%2==0:
						await RenderingServer.frame_post_draw
						_send(k*FRAMES+i,get_viewport().get_texture().get_image().save_jpg_to_buffer(.94))
					await get_tree().process_frame
				var escaped := 0
				for body in moving:
					if body.position.z>1.5:
						escaped += 1
					body.free()
				if escaped < 2:
					_error("No measurable fragment motion")
				moving.clear()
				slab.free()
			else:
				run.append(_cut(kind,0))
				if kind=="slashes":
					run.append(_cut(kind,1))
		report.runs.append(run)
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	get_tree().quit(int(not report.errors.is_empty()))
