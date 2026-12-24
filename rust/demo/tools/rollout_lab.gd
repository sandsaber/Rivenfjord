extends Node3D
## Hold the scene and input order fixed. Only the engine defaults change.
const Trace = preload("res://tools/selection_trace.gd")
const Stage = preload("res://tools/selection_stage.gd")
const Vein = preload("res://mine/vein.gd")
const MODES := ["scalar","default"]
const TICKS := [0,42,72,102,132,162,192,222,252,282,312,354]
const STEPS := 396
var socket := StreamPeerTCP.new()
var report := {"failed":false,"groups":[],"frames":[],"counts":[]}
var stage := Stage.new()
var display := MeshInstance3D.new()
var shape := CollisionShape3D.new()
var meshers: Array[VoxelMesherCubes] = []
var states: Array[VoxelBuffer] = []
var plate := RivenVolume.new()


func _ready() -> void:
	_start.call_deferred()


func _setup() -> void:
	add_child(stage)
	stage.setup()
	var body := StaticBody3D.new()
	add_child(body)
	body.add_child(shape)
	body.add_child(display)
	body.position = Vector3(-6.4,0,-6.4)
	display.scale = Vector3.ONE*.2
	shape.scale = display.scale
	var palette := VoxelColorPalette.new()
	var colors := ["00000000","595572","897888","e8caa0","fff0bb","24868c","ffb82e","ce473b","382c46","9b563b"]
	for i in colors.size():
		palette.set_color(i,Color(colors[i]))
	var mat := ShaderMaterial.new()
	mat.shader = preload("res://tools/journal_wall.gdshader")
	for index in 3:
		var m := VoxelMesherCubes.new()
		m.set_palette(palette)
		m.set_color_mode(VoxelMesherCubes.COLOR_MESHER_PALETTE)
		m.set_material_by_index(0,mat)
		if index!=1:
			m.set_packed_face_masks(index==2)
		meshers.append(m)
	var a := PackedByteArray()
	a.resize(64*64*64)
	# Two coastal beacons and a raised drawbridge over a sea gate.
	for x in [9,54]:
		for y in 49:
			var radius := 8 if y<5 or y in [16,17,31,32,39,40] else 7
			if y>=41:
				radius = 8-(y-41)
			for dx in range(-radius,radius+1):
				for dz in range(-radius,radius+1):
					var d := dx*dx+dz*dz
					if d>radius*radius or (y<33 and d<(radius-2)*(radius-2)):
						continue
					var color := 3 if (y/5)%2==0 else 7
					if radius==8 or y<6:
						color = 1
					if y>32:
						color = 5 if y>=39 else (8 if dx%4==0 or dz%4==0 else 6)
					elif y%9<3 and dx==0 and dz>0:
						color = 8
					a[((32+dz)*64+x+dx)*64+y] = color
		Trace.box(a,Vector3i(x,49,32),Vector3i(1,6,1),8)
		Trace.box(a,Vector3i(x+1,52,32),Vector3i(6,3,1),5)
	for x in range(15,49):
		var low := maxi(0,roundi(18.-pow((x-31.5)/4.,2.)))
		Trace.box(a,Vector3i(x,low,28),Vector3i(1,22-low,9),2 if x%4==0 else 3)
		for z in [27,37]:
			Trace.box(a,Vector3i(x,21,z),Vector3i(1,2,1),1)
			if x%3!=0:
				Trace.box(a,Vector3i(x,23,z),Vector3i(1,2,1),3)
	Trace.box(a,Vector3i(16,0,34),Vector3i(32,19,2),9)
	for y in [3,12,16]:
		Trace.box(a,Vector3i(16,y,36),Vector3i(32,1,1),8)
	var intact := a.duplicate()
	for i in TICKS.size():
		if i>=1 and i<=5:
			Trace.box(a,Vector3i(32-3*i,0,33),Vector3i(6*i,3*i+2,5),0)
		if i>=6 and i<=9:
			var w := (i-5)*3
			Trace.box(a,Vector3i(32-w,0,26),Vector3i(2*w,27,13),0)
		if i==10:
			Trace.box(a,Vector3i(0,6,20),Vector3i(20,54,24),0)
		if i==11:
			a = intact
		states.append(_padded(a,64))


func _padded(data: PackedByteArray, n: int) -> VoxelBuffer:
	var padded := PackedByteArray()
	var side := n+2
	padded.resize(side*side*side)
	for z in n:
		for x in n:
			var dst := ((z+1)*side+x+1)*side+1
			var src := (z*n+x)*n
			for i in n:
				padded[dst+i] = data[src+i]
	var cells := VoxelBuffer.new()
	cells.create(side,side,side)
	if not cells.set_channel_from_byte_array(VoxelBuffer.CHANNEL_COLOR,padded):
		report.failed = true
	return cells


func _audit(cells: VoxelBuffer) -> int:
	var ref := meshers[0].build_mesh_with_collision(cells)
	if ref.is_empty():
		report.failed = true
		return 0
	var faces: PackedVector3Array = ref.shape.get_faces()
	for i in [1,2]:
		var out := meshers[i].build_mesh_with_collision(cells)
		if out.is_empty() or ref.mesh.get_surface_count()!=out.mesh.get_surface_count() or faces!=out.shape.get_faces():
			report.failed = true
			return 0
		for j in ref.mesh.get_surface_count():
			if ref.mesh.surface_get_arrays(j)!=out.mesh.surface_get_arrays(j) or ref.mesh.surface_get_material(j)!=out.mesh.surface_get_material(j):
				report.failed = true
	return faces.size()/6


func _build(index: int, step: int) -> int:
	var start := Time.get_ticks_usec()
	var out := meshers[index].build_mesh_with_collision(states[step])
	if out.is_empty():
		report.failed = true
		return 0
	display.mesh = out.mesh
	shape.shape = out.shape
	return Time.get_ticks_usec()-start


func _publish(index: int) -> Array:
	var times := []
	stage.view(0)
	_build(index,0)
	await get_tree().process_frame
	for i in states.size():
		stage.view(TICKS[i])
		var start := Time.get_ticks_usec()
		var cost := _build(index,i)
		if OS.get_name()=="macOS":
			RenderingServer.force_draw(false,1./60.)
		await get_tree().process_frame
		times.append([cost,Time.get_ticks_usec()-start])
	return times


func _film(index: int) -> void:
	for tick in STEPS:
		var step := TICKS.find(tick)
		if step>=0:
			_build(index,step)
			report.frames.append([tick,display.mesh.get_surface_count(),shape.shape.get_faces().size()/6])
		stage.view(tick)
		if tick%3==0:
			if OS.get_name()=="macOS":
				await get_tree().process_frame
				RenderingServer.force_draw(false,1./60.)
			else:
				await RenderingServer.frame_post_draw
			_send(2*(tick/3),get_viewport().get_texture().get_image().save_jpg_to_buffer(.94))
		await get_tree().process_frame


func _grains(index: int, kind: int, audit: bool) -> Array:
	var bed := RivenGrains.new()
	var control := RivenGrains.new()
	var seed_value := 15071+kind
	if not bed.release_pile(64,seed_value,index==2,kind,6,17,10):
		report.failed = true
		return []
	if audit:
		control.release_pile(64,seed_value,false,kind,6,17,10)
	var start := Time.get_ticks_usec()
	var asleep := 0
	var wake := 0
	for tick in 240:
		if tick==120:
			asleep = Time.get_ticks_usec()
		if tick==200:
			wake = Time.get_ticks_usec()
			if not bed.set_rock(Vector3i(30,10,30),Vector3i(4,1,4),false):
				report.failed = true
			if audit:
				control.set_rock(Vector3i(30,10,30),Vector3i(4,1,4),false)
		var r := bed.step(false) if index==0 else bed.step()
		if tick==200 and r[0]!=16:
			report.failed = true
		if tick==150 and (r[0]!=0 or (index!=0 and r[1]!=0)):
			report.failed = true
		if audit:
			var ref := control.step(false)
			if not control.same_cells(bed) or r[0]!=ref[0] or r[3]!=ref[3]:
				report.failed = true
	return [asleep-start,wake-asleep,Time.get_ticks_usec()-wake]


func _mass(index: int, audit: bool) -> Array:
	var v := plate.fork_edit()
	var start := Time.get_ticks_usec()
	var scanned := 0
	var bytes := 0
	for i in 12:
		if i%3==1:
			if v.edit(0,1,Vector3(-1.5+i*.25,.5,.5),Vector3.ONE*.15,Vector3.ZERO,1,null)<=0:
				report.failed = true
		var m := v.mass_frame(1,1800.,false) if index==0 else v.mass_frame(1,1800.)
		if m.is_empty():
			report.failed = true
			return []
		scanned += m.scanned
		bytes = m.cache_bytes
		if audit:
			var ref := v.mass_frame(1,1800.,false)
			for key in ["mass_kg","center","tensor","axes","principal"]:
				if m[key]!=ref[key]:
					report.failed = true
	return [Time.get_ticks_usec()-start,scanned,bytes]


func _palette(index: int, edits: Array, audit: bool) -> Array:
	var grid := RivenEditJournal.new()
	var a := PackedByteArray()
	a.resize(64*64*64)
	if not grid.selection_reset(64,a):
		report.failed = true
	var times := []
	for i in edits.size():
		var r := grid.selection_step(i,edits[i]) if index==1 else grid.selection_step(i,edits[i],0 if index==0 else 3)
		if r.size()!=16:
			report.failed = true
			return []
		times.append(r[11])
		if audit:
			Trace.paint(a,edits[i])
			if not grid.selection_matches(a):
				report.failed = true
	return times


func _measure(trial: int) -> void:
	var vein := Vein.new()
	add_child(vein)
	vein.visible = false
	var shard := PackedByteArray()
	shard.resize(32*32*32)
	for i in shard.size():
		shard[i] = (i+i/32+i/1024)%2
	var shards := _padded(shard,32)
	var edits := []
	for count in [192,2048,27000,45000,192,2048]:
		var batch := PackedInt32Array()
		for i in count:
			batch.append(((i*5+17)<<8)|3)
		edits.append(batch.duplicate())
		for i in count:
			batch[i] &= ~255
		edits.append(batch)
	var panel := BoxMesh.new()
	panel.size = Vector3(4,2,2)
	if not plate.prepare(panel,Vector3.ONE,.0625,0,false,false,true) or plate.poll()!=1:
		report.failed = true
		return
	while plate.tiles_left()>0:
		plate.take_tiles(64)
	for b in states+[vein.cells,shards]:
		report.counts.append(_audit(b))
		await get_tree().process_frame
	for i in 3:
		_grains(i,1,true)
		_grains(i,2,true)
		_mass(i,true)
		_palette(i,edits,true)
		await _publish(i)
	if report.failed:
		return
	var orders := [[0,1,2],[1,2,0],[2,0,1],[2,1,0],[1,0,2],[0,2,1]]
	for j in 6:
		var order: Array = orders[(j+3*trial)%6]
		var runs := [[],[],[]]
		for index in order:
			var costs := []
			for b in [states[3],vein.cells,shards]:
				var repeat := 16 if b==vein.cells else (2 if b==shards else 5)
				var start := Time.get_ticks_usec()
				var count := 0
				for k in repeat:
					count += meshers[index].build_vertex_count(b)
				costs.append([Time.get_ticks_usec()-start,count/repeat])
			await get_tree().process_frame
			var draws := await _publish(index)
			runs[index] = [costs,draws,_grains(index,1,false),_grains(index,2,false),_mass(index,false),_palette(index,edits,false)]
			await get_tree().process_frame
		report.groups.append([order,runs])


func _start() -> void:
	var request := await _request()
	if request.x<0:
		return
	report.trial = MODES[request.x]
	report.platform = OS.get_name()
	_setup()
	if request.y==1:
		await _film(request.x)
	else:
		await _measure(request.x)
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	get_tree().quit(0)


func _send(index: int, data: PackedByteArray) -> void:
	socket.put_32(index)
	socket.put_u32(data.size())
	var status := socket.put_data(data)
	if status!=OK:
		push_error("Capture packet %d failed with %d" % [index,status])
		get_tree().quit(2)


func _request() -> Vector2i:
	var port := int(OS.get_environment("RV_GALLERY_PORT")) if OS.has_environment("RV_GALLERY_PORT") else 42910
	if socket.connect_to_host("127.0.0.1",port)!=OK:
		get_tree().quit(2)
		return Vector2i(-1,0)
	var until := Time.get_ticks_msec()+12000
	while socket.get_status()!=StreamPeerTCP.STATUS_CONNECTED or socket.get_available_bytes()<2:
		socket.poll()
		if Time.get_ticks_msec()>until or socket.get_status()==StreamPeerTCP.STATUS_ERROR:
			get_tree().quit(2)
			return Vector2i(-1,0)
		await get_tree().process_frame
	return Vector2i(socket.get_u8(),socket.get_u8())
