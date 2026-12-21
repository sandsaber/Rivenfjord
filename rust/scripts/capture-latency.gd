extends "res://tools/motion_latency.gd"
## Capture a separate real-time take. Stamp each completed draw before
## readback, then write the frames after the run. See MOTION_LATENCY.md.


func _run() -> void:
	var args := OS.get_cmdline_user_args()
	if args.is_empty() or DisplayServer.get_name() == "headless" or Engine.max_fps != 60 \
			or not args[0].is_absolute_path() or DirAccess.dir_exists_absolute(args[0]) \
			or DirAccess.make_dir_recursive_absolute(args[0]) != OK:
		quit(2)
		return
	world = World.instantiate()
	world.set_meta("test_controls", true)
	world.args = PackedStringArray(["--profile=high"])
	root.add_child(world)
	world.demo_mode = "capture"
	fort = world.fortress
	var deadline := Time.get_ticks_usec() + LIMIT
	while (not world.playing or fort.is_busy()) and Time.get_ticks_usec() < deadline:
		await process_frame
	if not world.playing or fort.is_busy():
		world.stop(1)
		return
	world.hud.menu = false
	world.hud.hud_hidden = true
	world.hud.visible = false
	var images: Array[Image] = []
	var times := []
	var motion := 0
	var aimed := 0
	var actor = fort.actor(ROOT)
	actor.changed.connect(_published, CONNECT_ONE_SHOT)
	for i in range(-85, 180):
		frame = i
		_place()
		if i == 0:
			started = Time.get_ticks_usec()
			if not fort.break_support(ROOT):
				world.stop(1)
				return
		await RenderingServer.frame_post_draw
		var now := Time.get_ticks_usec()
		if i < 0 and fort.owner_of(world.hit.get("collider")) == actor:
			aimed += 1
		if i >= 0 and not motion and _movement(true):
			motion = now - started
		if i >= -66:
			times.append(now)
			images.append(root.get_texture().get_image())
		await process_frame
	if aimed < 15 or released <= 0 or motion <= 0 or fort.stats().failed:
		world.stop(1)
		return
	for i in images.size():
		times[i] -= started
		if images[i].save_jpg(args[0].path_join("%04d.jpg" % i), .97) != OK:
			world.stop(1)
			return
	var file := FileAccess.open(args[0].path_join("take.json"), FileAccess.WRITE)
	file.store_string(JSON.stringify({"times":times, "release":released, "motion":motion}))
	file.close()
	print("TAKE aimed=", aimed, " release_us=", released, " motion_us=", motion)
	world.stop(0)
