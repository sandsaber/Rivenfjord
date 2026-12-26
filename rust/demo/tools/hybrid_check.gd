extends SceneTree
## Bound the spillway to three slots, then shut it and let the last rebound land.
func _initialize() -> void:
	_probe.call_deferred()


func _probe() -> void:
	var mine := preload("res://mine/mine.tscn").instantiate()
	root.add_child(mine)
	for i in 3000:
		if mine.active:
			break
		await process_frame
	if not mine.active:
		printerr("FLIGHT CHECK the mine did not start: it needs a renderer, so run this without --headless")
		quit(1)
		return
	mine.set_physics_process(false)
	var drain = mine.drain
	var h = drain.hybrid
	h.budget = 3
	var first := -1
	var at_close := 0
	var ok := true
	for tick in 160:
		if tick==0 or tick==6:
			var key := InputEventKey.new()
			key.physical_keycode = KEY_G
			key.pressed = true
			root.push_input(key)
			key.pressed = false
			root.push_input(key)
		drain.advance(1./60.)
		var wet := 0
		for ml in drain.water:
			wet += ml
		# Merges free slots for the next tick while the gate is open.
		if tick<6:
			at_close = h.diverted
			ok = ok and at_close>0 and wet==0 and h.flying[1]==at_close
		ok = ok and drain.FULL-drain.store==at_close and h.emitted[1]==at_close
		if wet>0 and first<0:
			first = tick
		ok = ok and not drain.error and h.particles.size()<=24 and h.diverted==at_close
		ok = ok and wet+h.flying[1]+drain.store==drain.FULL
		ok = ok and h.returned[1]==wet
	ok = ok and h.rejected>0 and first>=38 and first<50
	ok = ok and h.particles.is_empty() and h.returned[1]==at_close
	ok = ok and _round_trip()
	print("FLIGHT CHECK ",ok," first=",first," returned_ml=",h.returned[1]," capped=",h.rejected)
	mine.world.stop(0 if ok else 1)


# Identical inputs isolate the merge and split from Jolt contact variation.
func _round_trip() -> bool:
	var drops := PackedFloat32Array([.4,1,.5,0,0,0,3000,1, .6,1,.5,0,0,0,3000,1])
	var fixed := {"particles":drops,"water":PackedInt64Array([0]),
		"field":PackedFloat32Array([0,0,0,0]),"foam":PackedFloat32Array([0])}
	var adaptive := fixed
	var merges := 0
	var splits := 0
	for tick in 90:
		fixed = RivenVolume.water_flight_step(1,1.,fixed.water,fixed.field,fixed.particles,fixed.foam,1./60.)
		adaptive = RivenVolume.water_adaptive_step(1,1.,adaptive.water,adaptive.field,
			adaptive.particles,adaptive.foam,1./60.,2)
		if fixed.is_empty() or adaptive.is_empty():
			return false
		merges += adaptive.merged
		splits += adaptive.split
		if fixed.water!=adaptive.water or adaptive.water[0]+adaptive.flying[1]!=6000:
			return false
		if tick==0 and (fixed.particles.size()!=16 or adaptive.particles.size()!=8):
			return false
		if adaptive.split==1 and (adaptive.particles.size()!=16 or adaptive.flying[1]!=300):
			return false
	return merges==1 and splits==1 and adaptive.water[0]==6000 and adaptive.particles.is_empty()
