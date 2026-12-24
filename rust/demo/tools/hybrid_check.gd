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
		quit(1)
		return
	mine.set_physics_process(false)
	var drain = mine.drain
	var h = drain.hybrid
	h.budget = 3
	var first := -1
	var initial := 0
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
		if tick==0:
			initial = h.diverted
			ok = initial>0 and wet==0 and h.flying[1]==initial and h.particles.size()==24
		if wet>0 and first<0:
			first = tick
		ok = ok and not drain.error and h.particles.size()<=24 and h.diverted==initial
		ok = ok and wet+h.flying[1]+drain.store==drain.FULL
		ok = ok and h.returned[1]==wet
	ok = ok and h.rejected>0 and first>=38 and first<50
	ok = ok and h.particles.is_empty() and h.returned[1]==initial
	print("FLIGHT CHECK ",ok," first=",first," returned_ml=",h.returned[1]," capped=",h.rejected)
	mine.world.stop(0 if ok else 1)
