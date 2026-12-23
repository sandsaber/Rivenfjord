extends "res://tools/gallery.gd"
const Case = preload("res://tools/adaptive_case.gd")
const MODES := ["full","incremental","adaptive"]
const LENGTH := 150


func _run() -> void:
	# Each case supplies its own actors and scenery.
	castle.free()
	pool.free()
	actor.free()
	var port := 42910
	if OS.get_name() == "macOS" and OS.has_environment("RV_GALLERY_PORT"):
		port = int(OS.get_environment("RV_GALLERY_PORT"))
	if socket.connect_to_host("127.0.0.1",port)!=OK:
		get_tree().quit(2)
		return
	var until := Time.get_ticks_msec()+10000
	while socket.get_status()!=StreamPeerTCP.STATUS_CONNECTED or socket.get_available_bytes()<2:
		socket.poll()
		if Time.get_ticks_msec()>until:
			get_tree().quit(2)
			return
		OS.delay_msec(1)
	trial = MODES[socket.get_u8()]
	film = socket.get_u8()==1
	report = {"platform":OS.get_name(),"trial":trial,"cases":[],"errors":[]}
	for arg in OS.get_cmdline_user_args():
		if arg.begins_with("--projection="):
			report.projection = arg.trim_prefix("--projection=")
	report["blocks"] = OS.get_cmdline_user_args().has("--blocks")
	var offset := 0
	for kind in ["tower","bridge","house","solid"]:
		var scene := Case.new()
		add_child(scene)
		if report.blocks:
			scene.block_trial = "after" if report.projection.begins_with("after-") else "before"
			scene.pool.shape_budget = 256
		if not scene.start(kind,trial):
			_error("Failed to prepare "+kind)
			break
		if report.has("projection"):
			scene.audit_projection = true
			scene.actor.surface_chips = false
			seed(731)
		await get_tree().process_frame
		if film:
			var cursor := 0
			for i in LENGTH:
				scene.tick = i
				scene._view()
				if cursor < scene.actions.size() and i == scene.actions[cursor][0]:
					scene._stroke(scene.actions[cursor])
					cursor += 1
					if report.blocks and cursor == scene.actions.size():
						scene.block_probe.reveal(scene.pool)
				if i%2==0:
					await RenderingServer.frame_post_draw
					_send(offset+i,get_viewport().get_texture().get_image().save_jpg_to_buffer(.92))
				await get_tree().process_frame
		else:
			scene._measure()
		offset += LENGTH
		report.cases.append(scene.report)
		report.errors.append_array(scene.report.errors)
		scene.queue_free()
		await get_tree().process_frame
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	get_tree().quit(int(not report.errors.is_empty()))
