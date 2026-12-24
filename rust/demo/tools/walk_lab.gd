extends "res://tools/gallery.gd"
## Local visual experiment. Keep the terrain viewer on the loaded square.
const World = preload("res://world.tscn")
const Town = preload("res://tools/harbour_town.gd")
const Crowd = preload("res://tools/harbour_walk.gd")
const Square = preload("res://tools/market_square.gd")
const Quality = preload("res://quality.gd")
const PLAN := ["fixed","camera","1","10","50","100","rigid"]
const FILM := ["camera","1","10","50","100"]
const SHOTS := 80
const SECONDS := 4.
var city
var town := Town.new()
var crowd := Crowd.new()


func _view(t: float) -> void:
	var hero := crowd.pose(0,t).origin
	var pull := smoothstep(.16,1.,t/SECONDS)
	var close := hero+Vector3(3.12,1.52,1.21)
	var wide := Vector3(19.2,15.2,6.6)
	var eye := Square.CENTRE+close.lerp(wide,pull)
	var aim := Square.CENTRE+(hero+Vector3.UP).lerp(Vector3.UP*.65,pull)
	city.explorer.place(eye,aim)
	city.atmosphere.follow(eye)


func _place_crowd(passage: bool) -> void:
	city.add_child(Square.build(passage))
	city.add_child(crowd)
	crowd.position = Square.CENTRE
	crowd.build()


func _start_city(passage := false) -> bool:
	var android := OS.has_feature("android")
	var profile := Quality.castle_profile("auto",android,OS.get_model_name() if android else "",
		RenderingServer.get_video_adapter_name())
	city = World.instantiate()
	city.set_meta("test_controls",true)
	city.args = PackedStringArray(["--profile="+profile])
	add_child(city)
	city.demo_mode = "capture"
	city.add_child(town)
	town.mobile_district = profile=="low"
	var stats := town.build(city.field,true,town.mobile_district)
	city.flora.lot_reserved = town.reserved
	_place_crowd(passage)
	city.explorer.camera.fov = 52.
	_view(SECONDS)
	town.update_detail(city.explorer.camera.global_position)
	var deadline := Time.get_ticks_msec()+120000
	while (not city.playing or city.fortress.is_busy()) and Time.get_ticks_msec()<deadline:
		await get_tree().process_frame
	if not city.playing or city.fortress.is_busy():
		return false
	city.hud.visible = false
	city.hud.hud_hidden = true
	city.set_process(false)
	city.set_physics_process(false)
	var viewport := get_viewport()
	report.houses = stats.houses
	report.layout = stats.layout
	report.profile = profile
	report.scale = viewport.scaling_3d_scale
	report.size = [viewport.size.x,viewport.size.y]
	var quiet := 0
	var built := -1
	while quiet<30 and Time.get_ticks_msec()<deadline:
		await RenderingServer.frame_post_draw
		var state: Dictionary = city.terrain.get_statistics()
		quiet = quiet+1 if built==state.meshes_built and state.render_uploads==0 else 0
		built = state.meshes_built
	return quiet>=30


func _select(mode: String) -> void:
	var total := 100 if mode=="rigid" else mode.to_int()
	crowd.select(total,mode!="rigid")
	crowd.move(0.)
	_view(SECONDS if mode=="fixed" else 0.)


func _draw_at(mode: String, t: float) -> int:
	if mode!="fixed":
		_view(t)
	var start := Time.get_ticks_usec()
	if crowd.active:
		crowd.move(t)
	return Time.get_ticks_usec()-start


func _measure(mode: String) -> void:
	_select(mode)
	for j in 8:
		await RenderingServer.frame_post_draw
		await get_tree().process_frame
	var frames := []
	var host := []
	var uploads := 0
	var built: int = city.terrain.get_statistics().meshes_built
	var started := Time.get_ticks_usec()
	var last := started
	while last-started<SECONDS*1000000:
		var t := (last-started)*.000001
		host.append(_draw_at(mode,t))
		await RenderingServer.frame_post_draw
		var now := Time.get_ticks_usec()
		frames.append(now-last)
		last = now
		uploads += int(city.terrain.get_statistics().render_uploads)
		await get_tree().process_frame
	var visible_people := 0
	for batch in crowd.batches:
		visible_people += batch.visible_instance_count
	var changes: int = city.terrain.get_statistics().meshes_built-built
	report.runs.append({"mode":mode,"count":visible_people,"frames":frames,"host":host,
		"meshes":changes,"uploads":uploads,"animated":crowd.material.get_shader_parameter("walking")})
	print("WALK ",mode," draws=",frames.size()," people=",visible_people," meshes=",changes," uploads=",uploads)


func _proof() -> void:
	# Keep the viewpoint and root fixed. Only the joint clock advances.
	_select("1")
	var samples: Array[Image] = []
	for t in [0.,0.,.24]:
		crowd.material.set_shader_parameter("seconds",t)
		await RenderingServer.frame_post_draw
		samples.append(get_viewport().get_texture().get_image())
		await get_tree().process_frame
	var changed := 0
	var noise := 0
	var size := samples[0].get_size()
	for y in range(size.y/3,size.y*9/10,4):
		for x in range(size.x*2/5,size.x*3/5,4):
			var pixel := samples[1].get_pixel(x,y)
			var diff := samples[2].get_pixel(x,y)-pixel
			var still := samples[0].get_pixel(x,y)-pixel
			changed += int(absf(diff.r)+absf(diff.g)+absf(diff.b)>.22)
			noise += int(absf(still.r)+absf(still.g)+absf(still.b)>.22)
	report.pose_pixels = changed
	report.still_pixels = noise
	# All roots must reach the wide shot. Test the submitted transforms too.
	_select("100")
	_draw_at("100",SECONDS)
	var visible_roots := 0
	var moving_roots := 0
	var camera: Camera3D = city.explorer.camera
	for i in crowd.active:
		var mesh: MultiMesh = crowd.batches[i%crowd.batches.size()]
		var root := mesh.get_instance_transform(i/crowd.batches.size()).origin
		visible_roots += int(camera.is_position_in_frustum(Square.CENTRE+root+Vector3.UP))
		moving_roots += int(root.distance_to(crowd.pose(i,0.).origin)>1.)
	report.visible_roots = visible_roots
	report.moving_roots = moving_roots


func _run() -> void:
	actor.free()
	castle.free()
	pool.free()
	var port := int(OS.get_environment("RV_GALLERY_PORT")) if OS.has_environment("RV_GALLERY_PORT") else 42910
	if socket.connect_to_host("127.0.0.1",port)!=OK:
		get_tree().quit(2)
		return
	var until := Time.get_ticks_msec()+12000
	while socket.get_status()!=StreamPeerTCP.STATUS_CONNECTED or socket.get_available_bytes()<2:
		socket.poll()
		if Time.get_ticks_msec()>until or socket.get_status()==StreamPeerTCP.STATUS_ERROR:
			get_tree().quit(2)
			return
		await get_tree().process_frame
	socket.get_u8()
	film = socket.get_u8()==1
	report = {"platform":OS.get_name(),"trial":"walk","runs":[],"errors":[]}
	if not await _start_city():
		_error("Town did not settle")
		city.stop(1)
		return
	_select("100")
	for j in 32:
		_draw_at("100",SECONDS*j/31.)
		await RenderingServer.frame_post_draw
		await get_tree().process_frame
	await _proof()
	var order := PLAN.duplicate()
	order.reverse()
	for mode in PLAN+order:
		await _measure(mode)
	if film:
		for i in FILM.size():
			_select(FILM[i])
			for j in SHOTS:
				_draw_at(FILM[i],SECONDS*j/(SHOTS-1))
				await RenderingServer.frame_post_draw
				_send(2*(i*SHOTS+j),get_viewport().get_texture().get_image().save_jpg_to_buffer(.91))
				await get_tree().process_frame
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	city.stop(int(not report.errors.is_empty()))
