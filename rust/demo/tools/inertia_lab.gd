extends Node3D
## Replay two cuts in the model frame. Time the solver without capture.
const Bake = preload("res://tools/room_bake.gd")
const Stage = preload("res://tools/inertia_stage.gd")
const Piece = preload("res://tools/inertia_body.gd")
const MODES := ["diagonal","tensor"]
const STEPS := 444
const WHOLE := AABB(Vector3(-4,2,-3),Vector3(8,4,6))
var socket := StreamPeerTCP.new()
var bake := Bake.new()
var stock: RivenVolume
var report := {"failed":false,"groups":[],"frames":[],"audit":[],"splits":[],"errors":[]}
var stage: Stage
var bodies: Array[Piece] = []
var diagonal := false


func _ready() -> void:
	_start.call_deferred()


func _drain(v: RivenVolume) -> void:
	while v.tiles_left()>0:
		v.take_tiles(128)


func _loft() -> bool:
	if not bake.bake() or not bake.open(bake.payload):
		return false
	var room := bake.grid.fork_edit()
	for k in 4:
		if not bake.cut(room,k):
			return false
	var b := bake.bounds("loft_front")
	if room.edit(0,1,b.get_center(),b.size*.5,Vector3.ZERO,1,null)<=0:
		return false
	var cargo := Stage.CARGO
	if room.edit(1,1,cargo.get_center(),cargo.size*.5,Vector3.ZERO,5,null)<=0:
		return false
	if not room.rebuild(false,0,8,1,[]) or room.poll()!=1:
		return false
	var released := room.take_fragments()
	_drain(room)
	if released.size()!=1 or room.solid_count()!=0:
		return false
	stock = released[0]
	_drain(stock)
	return true


func _split(v: RivenVolume, index: int) -> RivenVolume:
	var profile := PackedVector3Array()
	for uv in [Vector2(0,1),Vector2(4,1),Vector2(4,6),Vector2(0,6)]:
		profile.append(Vector3(uv.x,uv.y,0) if index==0 else Vector3(0,uv.y,uv.x))
	if not v.rebuild_slice(profile,4.,1,false,-1,8,1,[]) or v.poll()!=1:
		push_error(v.error_message())
		return null
	var parts := v.take_fragments()
	_drain(v)
	if parts.size()!=1:
		return null
	_drain(parts[0])
	return parts[0]


func _record(v: RivenVolume, cached: bool, rows: Array, audit: bool) -> void:
	var start := Time.get_ticks_usec()
	var m := v.mass_frame(2,1600.,cached)
	var elapsed := Time.get_ticks_usec()-start
	if m.is_empty():
		report.failed = true
		return
	rows.append([elapsed,m.scanned,m.cache_bytes])
	if audit:
		var old := v.mass_boxes(128,false,2,1600.,0.)
		if old.mass_kg!=m.mass_kg or not old.mass_center.is_equal_approx(m.center):
			report.failed = true
		var state := [v.solid_count(),m.mass_kg]
		for vec in [m.center,m.tensor.x,m.tensor.y,m.tensor.z,m.principal,m.axes.x,m.axes.y,m.axes.z]:
			state.append_array([vec.x,vec.y,vec.z])
		if cached:
			if state!=report.audit[rows.size()-1]:
				report.failed = true
		else:
			report.audit.append(state)


func _sequence(cached: bool, audit: bool) -> Array:
	var v := stock.fork_edit()
	var rows := []
	var begin := Time.get_ticks_usec()
	_record(v,cached,rows,audit)
	_record(v,cached,rows,audit)
	# Remove and replace a single small patch of the metal cargo.
	for op in [0,1]:
		if v.edit(op,1,Vector3(1.75,4.125,1.375),Vector3(.125,.125,.125),Vector3.ZERO,5,null)<=0:
			report.failed = true
		_record(v,cached,rows,audit)
	for i in 2:
		var child := _split(v,i)
		if child==null:
			report.failed = true
			return []
		_record(v,cached,rows,audit)
		_record(child,cached,rows,audit)
		if i==0:
			v = stock.fork_delta(child.delta())
			if not v:
				report.failed = true
				return []
			_record(v,cached,rows,audit)
	return [Time.get_ticks_usec()-begin,rows]


func _measure(trial: int) -> void:
	for k in 6:
		var pair := [[],[]]
		for mode in [0,1] if k%2==trial else [1,0]:
			pair[mode] = _sequence(mode==1,false)
		report.groups.append(pair)
		await get_tree().process_frame


func _spawn(v: RivenVolume, pose: Transform3D, region: AABB, linear: Vector3, spin: Vector3, center: Vector3) -> Piece:
	var part := Piece.new()
	if not part.configure(v,v.mass_frame(2,1600.,not diagonal),pose,diagonal):
		report.failed = true
		part.free()
		return null
	part.set_meta("region",region)
	part.linear_velocity = linear+spin.cross(part.position-center)
	part.angular_velocity = spin
	stage.decorate(part,region,bake)
	stage.add_child(part)
	bodies.append(part)
	return part


func _fracture(index: int) -> void:
	var host: Piece = bodies.pop_back()
	var pose := host.model_pose()
	var r: AABB = host.get_meta("region")
	var left := r
	var right := r
	var axis := 0 if index==0 else 2
	left.size[axis] = -r.position[axis]
	right.position[axis] = 0.
	right.size[axis] = r.end[axis]
	var v := host.volume
	var cut := _split(v,index)
	if not cut:
		report.failed = true
		return
	var spin := host.angular_velocity
	var linear := host.linear_velocity
	var a := _spawn(v,pose,left,linear,spin,host.position)
	var b := _spawn(cut,pose,right,linear,spin,host.position)
	if not a or not b:
		return
	# Compare the handoff before the equal and opposite separation impulses.
	var p := host.mass*linear
	var l := host.world_tensor()*spin
	var energy := p.dot(linear)+l.dot(spin)
	var dp := p
	var dl := l
	var de := energy
	var pose_error := 0.
	for body in [a,b]:
		var child_p: Vector3 = body.mass*body.linear_velocity
		var child_l: Vector3 = body.world_tensor()*body.angular_velocity
		dp -= child_p
		dl -= child_l+(body.position-host.position).cross(child_p)
		de -= child_p.dot(body.linear_velocity)+child_l.dot(body.angular_velocity)
		var retained: Transform3D = body.model_pose()
		pose_error = maxf(pose_error,retained.origin.distance_to(pose.origin))
		for k in 3:
			pose_error = maxf(pose_error,retained.basis[k].distance_to(pose.basis[k]))
	report.splits.append([host.mass,a.mass,b.mass,dp.length()/maxf(1.,p.length()),
		dl.length()/maxf(1.,l.length()),absf(de)/maxf(1.,energy),pose_error])
	host.get_parent().remove_child(host)
	host.queue_free()
	var impulse := pose.basis[axis]*minf(a.mass,b.mass)*2.1
	a.apply_central_impulse(-impulse)
	b.apply_central_impulse(impulse)
	b.apply_torque_impulse(Vector3(.7,.1,1.)*b.mass*1.6)


func _film() -> void:
	stage = Stage.new()
	add_child(stage)
	stage.rig()
	Engine.max_physics_steps_per_frame = 1
	var initial := Transform3D(Basis.IDENTITY,Vector3(0.,4.,0.))
	var host := _spawn(stock.fork_edit(),initial,WHOLE,Vector3.ZERO,Vector3.ZERO,Vector3.ZERO)
	host.gravity_scale = 0.
	host.can_sleep = false
	for tick in STEPS:
		await get_tree().physics_frame
		if tick==90:
			host.gravity_scale = .35
			host.angular_velocity = Vector3(.21,.32,-.33)
			host.linear_velocity = Vector3(0,1.1,0)
		if tick==132 or tick==177:
			_fracture(0 if tick==132 else 1)
			if report.failed:
				return
		if tick in [60,138,183]:
			for body in bodies:
				report.errors.append(body.relative_error())
		stage.view(tick)
		if tick%3==0:
			var points := []
			for body in bodies:
				var pos := stage.camera.unproject_position(body.position)
				points.append([pos.x,pos.y,body.mass])
			report.frames.append(points)
			await RenderingServer.frame_post_draw
			_send(2*(tick/3),get_viewport().get_texture().get_image().save_jpg_to_buffer(.94))


func _start() -> void:
	var request := await _request()
	if request.x<0:
		return
	report.trial = MODES[request.x]
	report.platform = OS.get_name()
	report.solver = get_world_3d().direct_space_state.get_class()
	diagonal = request.x==0
	if _loft():
		_sequence(false,true)
		_sequence(true,true)
		if request.y==1:
			await _film()
		else:
			await _measure(request.x)
	else:
		report.failed = true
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
