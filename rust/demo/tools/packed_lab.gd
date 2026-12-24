extends Node3D
## Both paths feed the same material slots, Jolt body and clearance test.
const Stage = preload("res://tools/packed_stage.gd")
const CHANNEL := VoxelBuffer.CHANNEL_COLOR
const TICKS := [0,60,117,138,159,180,201,222,393]
const STEPS := 444
const CASES := ["solid16","solid32","solid64","flat","checker","shards","vault"]
var socket := StreamPeerTCP.new()
var meshers: Array[VoxelMesherCubes] = []
var stage := Stage.new()
var report := {"cases":[],"states":[],"routes":[],"failed":false}


func _ready() -> void:
	_start.call_deferred()


func _setup() -> void:
	var palette := VoxelColorPalette.new()
	var colors := ["00000000","6b6473","837e8e","433c50","9d8873","443e4e","42ddcc","eea137","489cc788"]
	for i in colors.size():
		palette.set_color(i,Color(colors[i]))
	var mat := ShaderMaterial.new()
	mat.shader = preload("res://tools/journal_wall.gdshader")
	var glass := StandardMaterial3D.new()
	glass.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	glass.vertex_color_use_as_albedo = true
	glass.vertex_color_is_srgb = true
	for packed in [false,true]:
		var m := VoxelMesherCubes.new()
		m.set_palette(palette)
		m.set_color_mode(VoxelMesherCubes.COLOR_MESHER_PALETTE)
		m.set_material_by_index(0,mat)
		m.set_material_by_index(1,glass)
		m.set_packed_face_masks(packed)
		meshers.append(m)
	add_child(stage)
	stage.setup()


func _buffer(n: int, data: PackedByteArray) -> VoxelBuffer:
	var cells := VoxelBuffer.new()
	cells.create(n,n,n)
	if not cells.set_channel_from_byte_array(CHANNEL,data):
		report.failed = true
	return cells


func _control(name: String) -> VoxelBuffer:
	var n := 64 if name in ["solid64","flat","checker"] else (32 if name=="solid32" else 16)
	var side := n+2
	var data := PackedByteArray()
	data.resize(side*side*side)
	for z in range(1,n+1):
		for x in range(1,n+1):
			for y in range(1,n+1):
				var color := 1
				if name=="shards":
					color = 0 if (x+y+z)%2 else (8 if x%3==0 else 1)
				elif name in ["flat","checker"] and x>=30 and x<=35 and y>=30 and y<=35:
					if z==n:
						color = 0
					elif z==n-1 and name=="checker":
						color = 1+(x+y)%2
				data[y+side*(x+side*z)] = color
	return _buffer(side,data)


func _vault() -> VoxelBuffer:
	var data := PackedByteArray()
	data.resize(66*66*66)
	for x in 64:
		for y in 53:
			var u := absf(x-31.5)
			var rise := maxf(0.,y-17.)
			var ring := sqrt(u*u+rise*rise)
			var window := absf(u-21.)<4 and y>=15 and y<29-absf(u-21.)
			for z in range(29,36):
				var color := 1+(floori((x+4*(floori(y/4.)%2))/8.)+floori(y/4.))%2
				if y%12==0 or u>28:
					color = 3
				if ring>=12. and ring<16.:
					color = 4 if y%4 else 3
				if u+absf(y-40.)<8.:
					color = 7 if u+absf(y-40.)>=6. else 5
				if u<3. and y>=37 and y<43 and z==34:
					color = 6+(x+y)%2
				if window:
					color = 0 if z!=33 else (3 if absf(u-21.)<1. or y==21 else 8)
				data[y+1+66*(x+1+66*(z+1))] = color
	return _buffer(66,data)


func _edit(cells: VoxelBuffer, step: int) -> void:
	if step==1:
		for x in range(29,35):
			for y in range(37,43):
				cells.set_voxel(0,x+1,y+1,36,CHANNEL)
	elif step>=2 and step<=7:
		var radius := 2*(step-1)
		for x in range(32-radius,32+radius):
			for y in range(0,17+radius):
				if Vector2(x-31.5,maxf(0.,y-17.)).length()<=radius:
					for z in range(29,36):
						cells.set_voxel(0,x+1,y+1,z+1,CHANNEL)


func _equal(a: Dictionary,b: Dictionary) -> bool:
	if a.is_empty() or b.is_empty() or a.mesh.get_surface_count()!=b.mesh.get_surface_count():
		return false
	for i in a.mesh.get_surface_count():
		if a.mesh.surface_get_arrays(i)!=b.mesh.surface_get_arrays(i) \
				or a.mesh.surface_get_material(i)!=b.mesh.surface_get_material(i):
			return false
	return a.shape.get_faces()==b.shape.get_faces()


func _audit(cells: VoxelBuffer) -> Array:
	var a := meshers[0].build_mesh_with_collision(cells)
	var b := meshers[1].build_mesh_with_collision(cells)
	if not _equal(a,b):
		report.failed = true
		return []
	var counts := []
	for i in a.mesh.get_surface_count():
		counts.append(a.mesh.surface_get_array_index_len(i)/6)
	return counts


func _time_case(name: String, reverse: bool) -> void:
	var cells := _vault() if name=="vault" else _control(name)
	if name=="vault":
		_edit(cells,1)
		_edit(cells,7)
	var counts := _audit(cells)
	var samples := []
	for k in range(-1,6):
		var pair := [[],[]]
		for index in [1,0] if (k%2==0)==reverse else [0,1]:
			var m := meshers[index]
			var begin := Time.get_ticks_usec()
			var count := m.build_vertex_count(cells)
			var mesh_us := Time.get_ticks_usec()-begin
			begin = Time.get_ticks_usec()
			var out := m.build_mesh_with_collision(cells)
			var pair_us := Time.get_ticks_usec()-begin
			if out.is_empty() or count!=counts.reduce(func(a,b):return a+b,0)*4:
				report.failed = true
			pair[index] = [mesh_us,pair_us]
		if k>=0:
			samples.append(pair)
		await get_tree().process_frame
	report.cases.append([name,counts,samples])


func _route(index: int, film: bool, audit: bool) -> Array:
	var cells := _vault()
	var m := meshers[index]
	var elapsed := 0
	var clear_us := 0
	var intervals := []
	var owner := 0
	var step := 0
	var pairs := []
	var start := 0
	for tick in STEPS if film else TICKS:
		if tick==TICKS[step]:
			var begin := Time.get_ticks_usec()
			if step==1:
				start = begin
			if step==8:
				cells = _vault()
			else:
				_edit(cells,step)
			var out := m.build_mesh_with_collision(cells)
			if out.is_empty():
				report.failed = true
				return []
			stage.surface.mesh = out.mesh
			stage.collider.shape = out.shape
			var busy := Time.get_ticks_usec()-begin
			if step>0 and step<8:
				owner += busy
			await get_tree().physics_frame
			var clear := stage.clear_path()
			if clear!=(step>=4 and step<8):
				report.failed = true
			if step>=1 and step<=7:
				var end := Time.get_ticks_usec()
				intervals.append(end-begin)
				if step==4:
					clear_us = end-begin
				if step==7:
					await RenderingServer.frame_post_draw
					elapsed = Time.get_ticks_usec()-start
			if audit:
				var counts := _audit(cells)
				pairs.append([tick,counts,clear])
			step = mini(step+1,TICKS.size()-1)
		if film:
			stage.view(tick)
			if tick%3==0:
				await RenderingServer.frame_post_draw
				_send(2*(tick/3),get_viewport().get_texture().get_image().save_jpg_to_buffer(.94))
			await get_tree().process_frame
	if audit:
		report.states = pairs
	return [owner,clear_us,elapsed,intervals]


func _start() -> void:
	var request := await _request()
	if request.x<0:
		return
	report.trial = "scalar" if request.x==0 else "packed"
	report.platform = OS.get_name()
	report.solver = get_world_3d().direct_space_state.get_class()
	_setup()
	for i in 4:
		await get_tree().process_frame
	await _route(request.x,request.y==1,true)
	if request.y==0:
		for name in CASES:
			await _time_case(name,request.x==1)
		for k in range(-1,6):
			var pair := [[],[]]
			for i in [0,1] if k%2==request.x else [1,0]:
				pair[i] = await _route(i,false,false)
			if k>=0:
				report.routes.append(pair)
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	get_tree().quit(0)


func _send(index: int, data: PackedByteArray) -> void:
	socket.put_32(index)
	socket.put_u32(data.size())
	if socket.put_data(data)!=OK:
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
