extends "res://mine/shift.gd"
## Real-time walking test. Capture runs have their own clock and no timing claims.
const MODES := ["native","off","half","repeat"]
const START := 180
const END := START+480
var socket := StreamPeerTCP.new()
var sample := {"frames":[],"motion":[],"marks":[]}
var view: RID
var tick := 0
var recording := false
var film := false
var active := false
var work := 0
var crossing := 0
var done := false
var shots := 0


func _ready() -> void:
	report_flow = true
	set_process_input(false)
	_begin.call_deferred()


func _save() -> bool:
	# Keep the normal save workload isolated from the interactive checkpoint.
	last_save_attempt = clock
	if Store.save("user://pace",next_slot,mine)<=0:
		failed = true
		return false
	next_slot = 1-next_slot
	saved = clock
	return true


func _begin() -> void:
	var request := await _request()
	if request.x<0:
		return
	film = request.y==1
	var mode: String = MODES[request.x]
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED if mode=="off" else DisplayServer.VSYNC_ENABLED)
	super._ready()
	if not manual or clock!=0:
		get_tree().quit(2)
		return
	# Open both gates and the lake before timing. Use the actual controller.
	for z in [15,22,31]:
		if mine.dig(Vector3i(6,1,z),Vector3i(10,7,z+2))!=48:
			get_tree().quit(2)
			return
	if not _publish():
		get_tree().quit(2)
		return
	player.rotation.y = PI
	camera.rotation.x = -.105
	player.reset_physics_interpolation()
	get_viewport().scaling_3d_scale = .5 if mode=="half" else 1.
	view = get_viewport().get_viewport_rid()
	RenderingServer.viewport_set_measure_render_time(view,true)
	if film:
		Engine.max_physics_steps_per_frame = 1
		status.hide()
	sample.trial = mode
	sample.platform = OS.get_name()
	sample.scale = get_viewport().scaling_3d_scale
	sample.size = [get_viewport().size.x,get_viewport().size.y]
	sample.fps_limit = Engine.max_fps
	sample.hz = Engine.physics_ticks_per_second
	sample.fixed = "--fixed-fps" in OS.get_cmdline_args()
	if OS.get_name()=="Android":
		var java = Engine.get_singleton("JavaClassWrapper")
		var system = java.wrap("java.lang.System")
		var uptime = java.wrap("android.os.SystemClock")
		sample.monotonic = int(system.nanoTime()/1000)
		sample.boot = int(uptime.elapsedRealtimeNanos()/1000)
		sample.origin = Time.get_ticks_usec()
	sample.wall = Time.get_unix_time_from_system()
	sample.anchor = Time.get_ticks_usec()
	RenderingServer.frame_post_draw.connect(_drawn)
	active = true


func _physics_process(dt: float) -> void:
	if not active or done:
		return
	if tick in [60,START,END]:
		sample.marks.append(Time.get_ticks_usec())
		sample.vsync = DisplayServer.window_get_vsync_mode()
		sample.refresh = DisplayServer.screen_get_refresh_rate()
	if tick==END:
		done = true
		_finish.call_deferred()
		return
	var before := loaded
	var now := Time.get_ticks_usec()
	var step := tick-START
	if step>=0:
		touch_move = Vector2.RIGHT if step>=290 and step<308 else Vector2.UP
	super._physics_process(dt)
	var cost := Time.get_ticks_usec()-now
	work += cost
	crossing += loaded-before
	tick += 1
	sample.motion.append([tick,roundi(player.position.x*1000),roundi(player.position.z*1000),
		resident,loaded-before,cost,clock])
	if film and tick>START and (tick-START)%3==0:
		recording = true


func _drawn() -> void:
	if not active or done:
		return
	var now := Time.get_ticks_usec()
	var gpu := roundi(RenderingServer.viewport_get_measured_render_time_gpu(view)*1000.)
	var cpu := roundi(RenderingServer.viewport_get_measured_render_time_cpu(view)*1000.)
	sample.frames.append([tick,now,work,crossing,cpu,gpu])
	work = 0
	crossing = 0
	if recording:
		recording = false
		_send(2*shots,get_viewport().get_texture().get_image().save_jpg_to_buffer(.94))
		shots += 1


func _finish() -> void:
	sample.failed = failed
	sample.digest = Store.digest(mine)
	sample.shots = shots
	sample.saved = saved
	sample.loaded = loaded
	sample.evicted = evicted
	sample.water = Array(last.slice(10))
	for i in 12:
		await get_tree().process_frame
	_send(-1,JSON.stringify(sample).to_utf8_buffer())
	await get_tree().create_timer(.25).timeout
	get_tree().quit(int(failed))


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
