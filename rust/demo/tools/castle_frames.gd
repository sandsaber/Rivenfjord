extends RefCounted
## Opt-in timing at the end of real draws. Keep snapshots separate from
## draw intervals: a client can redraw one pose during a long server save.
var variant := ""
var city := false
var intervals := PackedFloat64Array()
var gaps := PackedFloat64Array()
var draws := PackedInt32Array()
var shadow_draws := PackedInt32Array()
var primitives := PackedInt32Array()
var cellar_start := -1
var contact := -1
var retreat := -1
var previous_draw := 0
var previous_snapshot := 0
var max_gap := 0.
var _last_tick := -1
var _ready_ms := 0


func snapshot() -> void:
	var now := Time.get_ticks_usec()
	if previous_snapshot:
		var gap := (now - previous_snapshot) * .001
		gaps.append(gap)
		max_gap = maxf(max_gap, gap)
	else:
		_ready_ms = Time.get_ticks_msec()
	previous_snapshot = now


func draw(viewport: Viewport, tick: int, end: int) -> void:
	if tick < 0 or _last_tick == end:
		return
	var now := Time.get_ticks_usec()
	if previous_draw:
		if tick >= 252 and cellar_start < 0:
			cellar_start = intervals.size()
		if city and tick >= 345 and contact < 0:
			contact = intervals.size()
		if city and tick >= 612 and retreat < 0:
			retreat = intervals.size()
		intervals.append((now - previous_draw) * .001)
		draws.append(viewport.get_render_info(Viewport.RENDER_INFO_TYPE_VISIBLE, Viewport.RENDER_INFO_DRAW_CALLS_IN_FRAME))
		shadow_draws.append(viewport.get_render_info(Viewport.RENDER_INFO_TYPE_SHADOW, Viewport.RENDER_INFO_DRAW_CALLS_IN_FRAME))
		primitives.append(viewport.get_render_info(Viewport.RENDER_INFO_TYPE_VISIBLE, Viewport.RENDER_INFO_PRIMITIVES_IN_FRAME))
	previous_draw = now
	_last_tick = tick
	if tick == end and not intervals.is_empty():
		var elapsed := 0.
		var slow := [0, 0, 0]
		for ms in intervals:
			elapsed += ms
			slow[0] += int(ms > 25)
			slow[1] += int(ms > 33.34)
			slow[2] += int(ms > 50)
		var phases := {}
		if variant == "drift" and cellar_start > 0:
			phases["approach" if city else "castle"] = _phase(0,cellar_start)
			phases["orbit" if city else "cellar"] = _phase(cellar_start,intervals.size())
		if city and contact > 0 and retreat > contact and intervals.size() > retreat:
			phases["first_motion"] = _phase(0,contact)
			phases["impact"] = _phase(contact,retreat)
			phases["return"] = _phase(retreat,intervals.size())
		var result := {"phases":phases,"variant":variant, "frames":intervals.size(), "start_ms":_ready_ms,
			"elapsed_ms":roundi(elapsed), "fps":snappedf(intervals.size() * 1000. / elapsed, .1),
			"frame_ms":_stats(intervals), "over":slow, "gap_ms":_stats(gaps),
			"draw_calls":_stats(draws), "shadow_calls":_stats(shadow_draws), "primitives":_stats(primitives)}
		print("CASTLE PERF ", JSON.stringify(result))


func _phase(first: int, end: int) -> Dictionary:
	var times := intervals.slice(first,end)
	var total := 0.
	for ms in times:
		total += ms
	return {"fps":snappedf(times.size()*1000./total,.1), "frame_ms":_stats(times),
		"draws":_stats(draws.slice(first,end))[0], "shadows":_stats(shadow_draws.slice(first,end))[0],
		"primitives":_stats(primitives.slice(first,end))[0]}


func _stats(values) -> Array:
	values.sort()
	var result := []
	for p in [50, 95, 99, 100]:
		result.append(snappedf(values[ceili(p * .01 * values.size()) - 1], .01))
	return result


# Diagnostic only. Hold the same view and vary one render cost at a time.
func scan(world) -> void:
	var viewport: Viewport = world.get_viewport()
	var sun: DirectionalLight3D
	for light in world.atmosphere.get_children():
		if light is DirectionalLight3D:
			sun = light
	var original := viewport.scaling_3d_scale
	for mode in ["base", "half", "one", "near", "off", "base"]:
		viewport.scaling_3d_scale = .5 if mode == "half" else original
		sun.shadow_enabled = mode != "off"
		sun.directional_shadow_mode = DirectionalLight3D.SHADOW_ORTHOGONAL if mode == "one" else DirectionalLight3D.SHADOW_PARALLEL_2_SPLITS
		sun.directional_shadow_max_distance = 52 if mode == "near" else 100
		await world.get_tree().create_timer(.6).timeout
		var samples := PackedFloat64Array()
		var start := Time.get_ticks_usec()
		var last := start
		while last - start < 1700000:
			await RenderingServer.frame_post_draw
			var now := Time.get_ticks_usec()
			samples.append((now-last)*.001)
			last = now
		print("CASTLE SCAN ", mode, " ", _stats(samples), " draws=", viewport.get_render_info(Viewport.RENDER_INFO_TYPE_VISIBLE, Viewport.RENDER_INFO_DRAW_CALLS_IN_FRAME), " shadows=", viewport.get_render_info(Viewport.RENDER_INFO_TYPE_SHADOW, Viewport.RENDER_INFO_DRAW_CALLS_IN_FRAME))
