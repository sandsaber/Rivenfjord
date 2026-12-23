extends "res://tools/debris_lab.gd"
## Visual response to the last bearing at lot 117. No client physics bodies.
const LOT := 117
const WIDTHS := {"Mac":10,"A16":6,"S26":8}
var enabled := false
var previous := -1
var release := -1
var issued := 0
var last_draw := 0
var spans: Array[int] = []
var stats := {"samples":0,"cover":[],"breaches":[],"count":0,"setup_us":0,"start":-1,"end":-1}


func _ready() -> void:
	# The live client supplies the world and camera.
	actor.free()
	castle.free()
	pool.free()
	eye.free()


func prepare(peer: String, pose: Transform3D, choice: String) -> bool:
	if not WIDTHS.has(peer) or choice not in ["on","off"]:
		return false
	enabled = choice=="on"
	if not enabled:
		return true
	var started := Time.get_ticks_usec()
	var width: int = WIDTHS[peer]
	shard = _prism()
	metrics_per_tick = 10
	if not await _open(512/width,width,16,STEPS_PER_RUN,true):
		await _close()
		enabled = false
		return false
	solver.contact_mode = 3
	RenderingServer.instance_set_transform(visual,pose)
	RenderingServer.instance_geometry_set_cast_shadows_setting(visual,RenderingServer.SHADOW_CASTING_SETTING_OFF)
	RenderingServer.call_on_render_thread(solver.reset)
	await RenderingServer.frame_post_draw
	stats.setup_us = Time.get_ticks_usec()-started
	stats.count = solver.count
	return true


func observe(town, ruins: Dictionary, water: PackedByteArray, at: int) -> void:
	# Use the same picking query a player uses, independently of mesh visibility.
	var pose: Transform3D = town.global_transform*town._poses[LOT]
	var origin := pose*Vector3(0,1.275,0)
	var mask := 0
	for wall in 4:
		var ray: Vector3 = [Vector3.FORWARD,Vector3.LEFT,Vector3.BACK,Vector3.RIGHT][wall]
		if town.wall_at(origin,pose.basis*ray,ruins)==Vector2i(LOT,wall):
			mask |= 1<<wall
	if mask!=previous:
		stats.cover.append([at,mask])
		previous = mask
	var bearing: int = ruins[LOT].bearing if ruins.has(LOT) else 15
	if bearing!=mask:
		stats["mismatch"] = at
	if bearing==0 and release<0:
		release = at
		stats.start = at
	var shape := water.decode_u32(24)
	if stats.breaches.is_empty() or stats.breaches.back()[1]!=shape:
		stats.breaches.append([at,shape])
	stats.samples += 1


func present_effect(clock: float, exterior: bool) -> void:
	if release<0 or clock<release:
		return
	var now := Time.get_ticks_usec()
	if clock<release+90:
		if last_draw:
			spans.append(now-last_draw)
		last_draw = now
	if not enabled:
		return
	RenderingServer.instance_set_visible(visual,exterior)
	if issued>=STEPS_PER_RUN:
		return
	var due := mini(STEPS_PER_RUN,floori((clock-release)*2.))
	var amount := mini(6,due-issued)
	if amount>0:
		RenderingServer.call_on_render_thread(solver.advance_batch.bind(issued,amount))
		issued += amount
		if issued==STEPS_PER_RUN:
			stats.end = ceili(clock)


func finish_effect() -> void:
	if enabled:
		var result: Dictionary = await _render(solver.results)
		await _close()
		var bodies := 0
		var splits := 0
		var invalid := 0
		var pairs := 0
		for i in issued:
			var at := 10*i
			var n: int = stats.count/2 if i<36 else stats.count
			var groups: int = result.ticks[at+7]
			var active: int = result.ticks[at]
			if groups!=n/4-splits or active+3*groups!=n:
				invalid += 1
			bodies += active
			pairs += int(result.ticks[at+1])
			splits += int(result.ticks[at+2])
			invalid += int(result.ticks[at+4])+int(result.ticks[at+5])
		stats.merge({"bodies":bodies,"splits":splits,"invalid":invalid,"pairs":pairs})
	spans.sort()
	stats.steps = issued
	stats.draws = spans.size()
	stats.p95_us = spans[ceili(.95*spans.size())-1] if spans else 0
	print("CASTLE DEBRIS ",JSON.stringify(stats))
