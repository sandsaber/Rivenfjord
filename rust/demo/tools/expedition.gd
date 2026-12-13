extends Node
## Opt-in routes run through the same viewer, colliders, edit tools and save path
## as interactive play. All measurements use wall time, never simulation FPS.
const WALL := Vector3(4,13.4,1.3)
const EARTH := Vector3(6,12,8)
const LIMIT := 10000
var world
var started := 0
var boot_ms := 0.0
var frames := PackedFloat64Array()
var gpu := PackedFloat64Array()
var sample_time := PackedInt64Array()
var samples := []
var begin_frame := 0
var last_frame := 0
var last_sample := -1.0
var duration := 45.0
var step := 0
var phase := "warmup"
var done := false
var failure := ""
var peak_blocks := 0
var peak_rss := 0
var peak_video := 0
var brush_started := 0
var previous_mesh: Mesh
var edit_ms := []
var slow := []
var points := [
	[0.0, Vector3(11,24,20), Vector3(0,14,0)],
	[3.0, Vector3(8,13.4,1.3), WALL],
	[5.0, Vector3(8,13.4,1.3), WALL],
	[7.0, Vector3(7,18,9), EARTH],
	[8.0, Vector3(7,18,9), EARTH],
	[11.0, Vector3(-16,20,3), Vector3(-37,6,-23)],
	[13.0, Vector3(-33,8,-25), Vector3(-51,8,-25)],
	[16.0, Vector3(-54,8,-26), Vector3(-73,8,-34)],
	[19.0, Vector3(-75,8,-35), Vector3(-95,8,-39)],
	[22.0, Vector3(-103,9,-40), Vector3(-118,28,-52)],
	[26.0, Vector3(-112,78,-46), Vector3(15,9,-81)],
	[33.0, Vector3(96,83,-119), Vector3(12,10,-53)],
	[40.0, Vector3(274,63,-299), Vector3(160,0,-316)],
	[45.0, Vector3(388,86,-404), Vector3(430,5,-405)],
]


func begin(scene, elapsed: float) -> void:
	world = scene
	boot_ms = elapsed
	started = Time.get_ticks_usec()
	RenderingServer.viewport_set_measure_render_time(get_viewport().get_viewport_rid(),true)
	if world.demo_mode == "--stress":
		for arg in world.args:
			if arg.begins_with("--seconds="):
				duration = clampf(float(arg.trim_prefix("--seconds=")),45.0,600.0)
	elif world.demo_mode == "--capture":
		photos.call_deferred()
	else:
		verify.call_deferred()


func _wait_frames(n: int) -> void:
	for i in n:
		await get_tree().process_frame


func photos() -> void:
	for i in [0,1,2,3,4,5,6]:
		if i<5:
			world.travel(i)
		elif i==5:
			world.explorer.place(Vector3(-57,8,-27),Vector3(-76,8,-35))
		else:
			world.travel(0)
			world._menu(true)
		world.hud.toast_time = 0.0
		await _wait_frames(130)
		await RenderingServer.frame_post_draw
		var img := get_viewport().get_texture().get_image()
		img.save_png("user://view-%d.png"%i)
		print("CAPTURE ",i)
	world.stop(0)


func wall_cast() -> Dictionary:
	return world.explorer.cast(WALL+Vector3.RIGHT*3,Vector3.LEFT,6,2)


func _require(condition: bool, label: String) -> void:
	if not condition:
		push_error(label)
		failure = label
	else:
		print("PASS ",label)


func _can_enter() -> bool:
	var capsule := CapsuleShape3D.new()
	capsule.height = 1.8
	capsule.radius = .34
	var query := PhysicsShapeQueryParameters3D.new()
	query.shape = capsule
	query.collision_mask = 2
	var space := world.get_world_3d().direct_space_state as PhysicsDirectSpaceState3D
	for i in 17:
		query.transform = Transform3D(Basis.IDENTITY, Vector3(6-i*.25,13.27,1.3))
		if not space.intersect_shape(query,1).is_empty():
			return false
	return true


func verify() -> void:
	await _wait_frames(25)
	var write: bool = world.demo_mode == "--verify-write"
	var pos := Vector3i(6,11,8)
	if write:
		_require(world.archive.serial == 0, "fresh isolated save")
		_require(not _can_enter(), "intact wall blocks a player capsule")
		var ray := wall_cast()
		_require(not ray.is_empty() and world.sculpt(ray,false,1.2),"wall hit and edited")
		var hit: Dictionary = world.explorer.cast(EARTH+Vector3.UP*5, Vector3.DOWN,12,1)
		_require(not hit.is_empty() and world.sculpt(hit,false,2.7),"terrain hit and edited")
		await _wait_frames(16)
		_require(_can_enter(), "a player fits through the opening")
		_require(world.tool.get_voxel_f(pos) > 0.0,"cleared SDF")
		var floor_hit: Dictionary = world.explorer.cast(EARTH+Vector3.UP*5,Vector3.DOWN,15,1)
		_require(not floor_hit.is_empty() and floor_hit.position.y < 10,"terrain collider lowered")
		world.save_world(true)
		var deadline := Time.get_ticks_msec()+LIMIT
		while world.ticket and Time.get_ticks_msec()<deadline:
			await get_tree().process_frame
		_require(world.archive.serial>0 and not world.ticket and not world.save_failed,"save completed")
	else:
		_require(world.archive.serial>0 and not world.archive.cuts.is_empty(),"loaded edits from disk")
		_require(_can_enter(),"wall opening survived restart")
		_require(world.tool.get_voxel_f(pos)>0.0,"terrain edit survived restart")
		_require(world.cabin.sculpt(WALL,Vector3.RIGHT,1.2,true),"replace missing timber")
		await _wait_frames(6)
		_require(not _can_enter(),"repaired wall blocks a player again")
		var hit: Dictionary = world.explorer.cast(EARTH+Vector3.UP*5,Vector3.DOWN,15,1)
		_require(not hit.is_empty() and world.sculpt(hit,true,3.8),"add ground to the cavity")
		_require(world.tool.get_voxel_f(pos)<0.0,"ground restored")
	print("VERIFY ", "PASS" if failure.is_empty() else "FAIL")
	world.stop(0 if failure.is_empty() else 1)


func _move(t: float) -> void:
	if t>45:
		phase = "range"
		var a := (t-45)*.13
		var p := Vector3(388+sin(a)*246,113-27*cos(a*2),-404-246*(1-cos(a)))
		world.explorer.place(p,p+Vector3(32*cos(a),-19,-32*sin(a)))
	else:
		var j := 1
		while points[j][0]<t:
			j+=1
		var a: Array = points[j-1]
		var b: Array = points[j]
		var u: float = (t-a[0])/(b[0]-a[0])
		var eye: Vector3 = a[1].lerp(b[1],u)
		var target: Vector3 = a[2].lerp(b[2],u)
		world.explorer.place(eye,target)
		phase = "construction" if t<9 else ("caves" if t<24 else "coast")
		world.atmosphere.lamp.visible = t>=12 and t<23
	if step==0 and t>3.1:
		_require(world.sculpt(wall_cast(),false,1.2),"stress wall removal")
		step+=1
	elif step==1 and t>4.1:
		_require(world.cabin.sculpt(WALL,Vector3.RIGHT,1.2,true),"stress wall repair")
		step+=1
	elif step>=2 and step<=5 and t>7.05+(step-2)*.24:
		var hit: Dictionary = world.explorer.cast(EARTH+Vector3.UP*8,Vector3.DOWN,28,1)
		var block := world.terrain.get_node_or_null("mesh_lod0_0_0_0") as MeshInstance3D
		_require(block != null and brush_started == 0, "edit block ready")
		if block:
			brush_started = Time.get_ticks_usec()
			previous_mesh = block.mesh
		_require(world.sculpt(hit,step%2==1,2.7),"stress sculpt %d"%step)
		step += 1
	elif step==6 and t>8.5:
		world.save_world(true)
		step+=1


func _rss() -> int:
	var proc := FileAccess.open("/proc/self/status",FileAccess.READ)
	if proc:
		for i in 60:
			var line := proc.get_line()
			if line.begins_with("VmRSS:"):
				return line.get_slice(":",1).to_int()*1024
	return int(Performance.get_monitor(Performance.MEMORY_STATIC))


func advance(_delta: float) -> void:
	if done or world.demo_mode != "--stress":
		return
	var now := Time.get_ticks_usec()
	if brush_started:
		var block := world.terrain.get_node_or_null("mesh_lod0_0_0_0") as MeshInstance3D
		if block and block.mesh != previous_mesh:
			edit_ms.append((now-brush_started)*.001)
			brush_started = 0
			previous_mesh = null
	var t := (now-started)*.000001-1.0
	if t<0.0:
		return
	if last_frame:
		var ms := (now-last_frame)*.001
		frames.append(ms)
		sample_time.append(now)
		if ms>16.667:
			slow.append([snappedf(t,.001),phase,snappedf(ms,.001),world.terrain.debug_get_data_block_count()])
		var gpu_time := RenderingServer.viewport_get_measured_render_time_gpu(get_viewport().get_viewport_rid())
		if gpu_time>0:
			gpu.append(gpu_time)
	else:
		begin_frame = Engine.get_frames_drawn()
	last_frame = now
	if t>=duration:
		done = true
		finish()
		return
	if t-last_sample>=.50:
		var rss := _rss()
		var video := RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_VIDEO_MEM_USED)
		var blocks: int = world.terrain.debug_get_data_block_count()
		peak_blocks = maxi(peak_blocks,blocks)
		peak_rss = maxi(peak_rss,rss)
		peak_video = maxi(peak_video,video)
		samples.append([snappedf(t,.01),phase,blocks,world.terrain.get_mesh_block_count(),rss,video])
		last_sample = t
	_move(t)


func _stats(data: PackedFloat64Array) -> Array:
	if data.is_empty():
		return []
	data.sort()
	var result := []
	for p in [.5,.95,.99,.999,1.0]:
		result.append(snappedf(data[ceili(data.size()*p)-1],.001))
	return result


func finish() -> void:
	var count := frames.size()
	var first := 0
	var lowest := count
	var sum := 0.0
	for i in count:
		sum+=frames[i]
		while sample_time[i]-sample_time[first]>=1000000:
			first+=1
		if sample_time[i]-sample_time[0]>=1000000:
			lowest = mini(lowest,i-first+1)
	var result := {
		"adapter":RenderingServer.get_video_adapter_name(),"viewport":str(get_viewport().size),
		"software_renderer":RenderingServer.get_video_adapter_type() == RenderingDevice.DEVICE_TYPE_CPU,
		"edit_to_mesh_ms":edit_ms, "godot":Engine.get_version_info().string,
		"startup_ms":boot_ms,"wall_seconds":sum/1000.0,"frames":count,
		"drawn":Engine.get_frames_drawn()-begin_frame,"average_fps":count*1000.0/sum,
		"lowest_rolling_1s_fps":lowest,"frame_ms_p50_p95_p99_p999_max":_stats(frames),
		"gpu_ms_p50_p95_p99_p999_max":_stats(gpu),"gpu_samples":gpu.size(),
		"over_16_67ms":slow.size(),"peak_rss_bytes":peak_rss,"peak_video_bytes":peak_video,
		"peak_resident_blocks":peak_blocks,"stats":world.terrain.get_statistics(),
		"saved":world.archive.serial>0 and not world.save_failed,
	}
	print("STRESS ", JSON.stringify(result))
	result["slow_frames_s_phase_ms_blocks"] = slow
	result["samples_s_phase_blocks_meshes_rss_video"] = samples
	var file := FileAccess.open("user://stress.json",FileAccess.WRITE)
	if not file:
		push_error("Could not open stress.json")
		world.stop(1)
		return
	file.store_string(JSON.stringify(result,"  "))
	file.flush()
	var written := file.get_error() == OK
	file.close()
	_require(written, "report written")
	print("Report ",ProjectSettings.globalize_path("user://stress.json"))
	_require(result.saved and step==7 and edit_ms.size()==4,"stress edits remeshed and saved")
	_require(result.drawn>=count-1 and gpu.size()>count*.90,"rendering measured")
	_require(lowest>=60 and result.frame_ms_p50_p95_p99_p999_max[2]<=1000.0/60,"60 FPS sustained over rolling one-second windows and p99")
	world.stop(0 if failure.is_empty() else 1)
