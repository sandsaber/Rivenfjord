extends StaticBody3D
## A 0.2 m rail wall spanning four 16³ regions. Y padding touches two rows.
const ORIGIN := Vector3i(7,-1,14)
const SIZE := Vector3i(18,14,4)
const COLOR := VoxelBuffer.CHANNEL_COLOR
const EXPECTED := [384,1,36,20,0,1]
var cells := VoxelBuffer.new()
var mesher := VoxelMesherCubes.new()
var surface := MeshInstance3D.new()
var collider := CollisionShape3D.new()
var logbook: RivenEditJournal
var commands: Array[PackedInt32Array] = []
var reads := PackedInt32Array()
var mode := ""
var version := 0
var failed := false
var events := []
var last_pair: Dictionary
var trace := []
var recording := false
var writes_us := 0
var rebuild_us := 0


func _ready() -> void:
	var palette := VoxelColorPalette.new()
	var colors := ["00000000","545569","797590","655d72","787185","4b5367","606279","e89633","23dac6"]
	for i in colors.size():
		palette.set_color(i,Color(colors[i]))
	mesher.set_palette(palette)
	mesher.set_color_mode(VoxelMesherCubes.COLOR_MESHER_PALETTE)
	var finish := ShaderMaterial.new()
	finish.shader = preload("res://tools/journal_wall.gdshader")
	surface.material_override = finish
	add_child(surface)
	add_child(collider)
	collision_layer = 4
	for node in [surface,collider]:
		node.position = Vector3(-1.6,0,-.2)
		node.scale = Vector3.ONE*.2
	for x in 2:
		for y in [-1,0]:
			for z in 2:
				reads.append_array(PackedInt32Array([x,y,z,3]))
	var low := [Vector3i(8,0,15),Vector3i(15,2,15),Vector3i(13,0,15),Vector3i(14,0,15),
		Vector3i(14,0,15),Vector3i(15,2,16)]
	var high := [Vector3i(24,12,17),Vector3i(16,3,16),Vector3i(19,6,16),Vector3i(18,5,17),
		Vector3i(18,5,17),Vector3i(16,3,17)]
	for t in 6:
		var rows := PackedInt32Array()
		for x in range(low[t].x,high[t].x):
			for y in range(low[t].y,high[t].y):
				for z in range(low[t].z,high[t].z):
					rows.append_array(PackedInt32Array([x,y,z,_value(t-1,x,y,z),_value(t,x,y,z)]))
		commands.append(rows)


func _value(t: int,x: int,y: int,z: int) -> int:
	if t<0:
		return 0
	if t>=5 and x==15 and y==2 and z==16:
		return 7
	if t>=3 and x>=14 and x<18 and y<5:
		return 0
	if t>=2 and x>=13 and x<19 and y<6 and z==15:
		return 0
	if t>=1 and x==15 and y==2 and z==15:
		return 8
	return 1+(x*17+y*7+z*13+x*y*3)%6


func reset(arm: String, audit: bool) -> void:
	mode = arm
	recording = audit
	cells = VoxelBuffer.new()
	cells.create(SIZE.x,SIZE.y,SIZE.z)
	logbook = RivenEditJournal.new() if mode!="A" else null
	version = 0
	events = []
	trace = []
	writes_us = 0
	rebuild_us = 0
	publish(edit(0))
	writes_us = 0
	rebuild_us = 0


func edit(t: int) -> Dictionary:
	var start := Time.get_ticks_usec()
	var n := logbook.apply_palette(cells,ORIGIN,t,commands[t]) if logbook else RivenEditJournal.apply_untracked(cells,ORIGIN,t,commands[t])
	if n!=EXPECTED[t]:
		failed = true
		return {}
	if n:
		version += 1
	writes_us += Time.get_ticks_usec()-start
	if recording:
		events.append([t,n,version])
	if not n:
		return {}
	return build(t)


func build(t: int) -> Dictionary:
	# The owner takes the read stamps and builds from that exact buffer
	# without yielding. Only the completed pair may wait for publication.
	var start := Time.get_ticks_usec()
	var ticket := logbook.request(0,reads) if mode=="C" else version
	var pair := mesher.build_mesh_with_collision(cells)
	rebuild_us += Time.get_ticks_usec()-start
	if ticket<=0 or pair.is_empty():
		failed = true
	if recording:
		trace.append([t,ticket,version])
	return {"pair":pair,"ticket":ticket,"tick":t}


func publish(job: Dictionary) -> bool:
	if job.is_empty():
		return false
	var accepted: bool = logbook.accept(0,job.ticket) if mode=="C" else job.ticket==version
	if recording:
		trace.append([job.tick,job.ticket,version,accepted])
	if not accepted:
		return false
	last_pair = job.pair
	surface.mesh = last_pair.mesh
	if job.tick!=1:
		collider.shape = last_pair.shape
	return true


func reload_neighbour(t: int) -> void:
	version += 1
	if logbook:
		var neighbour := Vector3i(1,0,1)
		logbook.residency(t,neighbour,false)
		logbook.residency(t,neighbour,true)


func clear_path() -> bool:
	var query := PhysicsShapeQueryParameters3D.new()
	var box := BoxShape3D.new()
	box.size = Vector3(.78,.98,.30)
	query.shape = box
	query.collision_mask = 4
	query.transform = Transform3D(Basis.IDENTITY,Vector3(0,.5,-1.2))
	query.motion = Vector3(0,0,2.4)
	var hit := get_world_3d().direct_space_state.cast_motion(query)
	return hit.size()==2 and hit[0]>=1.


func check(t: int) -> int:
	# Independent dense reference, outside measured cycles.
	var reference := VoxelBuffer.new()
	reference.create(SIZE.x,SIZE.y,SIZE.z)
	var count := 0
	for x in range(8,24):
		for y in 12:
			for z in [15,16]:
				var v := _value(t,x,y,z)
				reference.set_voxel(v,x-7,y+1,z-14,COLOR)
				count += int(v!=0)
	var dense := mesher.build_mesh_with_collision(reference)
	if reference.get_channel_as_byte_array(COLOR)!=cells.get_channel_as_byte_array(COLOR):
		failed = true
	if t!=2 and (dense.shape.get_faces()!=collider.shape.get_faces() or dense.mesh.get_faces()!=surface.mesh.get_faces()):
		failed = true
	return count
