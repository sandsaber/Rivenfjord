extends SceneTree
## Compose two measured takes on a common wall clock. No interpolated frames.
const AMBER := Color("ffce83")
const MINT := Color("83f4d0")
const LIGHT := Color("edf4f4")
const SUB := Color("afc6ce")
const FRAMES := 720
var panels := []
var at_us := 0
var slow := false
var bold := FontVariation.new()
var canvas := Control.new()


func _initialize() -> void:
	_run.call_deferred()


func _text(x: float, y: float, s: String, size: int, color: Color) -> void:
	canvas.draw_string(bold, Vector2(x, y), s, HORIZONTAL_ALIGNMENT_LEFT, -1, size, color)


func _draw() -> void:
	canvas.draw_rect(Rect2(0, 0, 1600, 900), Color("0d2029"))
	_text(38, 51, "RIVENFJORD    /    RAVEN", 26, LIGHT)
	_text(465, 51, "Cut in flight    •    first visible motion", 24, SUB)
	_text(1120, 51, "0.05× speed" if slow else "Real time", 23, MINT if slow else SUB)
	_text(1330, 51, ("+%d ms" % (at_us * .001)) if at_us >= 0 else "Aiming", 26, LIGHT)
	for j in 2:
		var take: Dictionary = panels[j]
		var x := 38 + 772 * j
		var color := AMBER if j == 0 else MINT
		var tex: Texture2D = take.texture
		var crop := Rect2((tex.get_width() - 752) * .5, (tex.get_height() - 630) * .5, 752, 630)
		canvas.draw_texture_rect_region(tex, Rect2(x, 82, 752, 630), crop)
		canvas.draw_rect(Rect2(x, 78, 752, 4), color)
		_text(x, 756, "Before" if j == 0 else "Stage 7", 29, color)
		var status := "Aiming"
		if at_us >= 0:
			status = "Cut requested"
		if at_us >= take.release:
			status = "Physics active"
		if at_us >= take.motion:
			status = "Moving     %d ms" % roundi(take.motion * .001)
		_text(x + 435, 755, status, 26, color if at_us >= take.motion else LIGHT)
		canvas.draw_rect(Rect2(x, 783, 752, 10), Color("28414c"))
		canvas.draw_rect(Rect2(x, 783, 752 * clampf(minf(at_us, take.motion) / 300000., 0, 1), 10), color)
		for k in 4:
			_text(x + roundi(k * 752. / 3.) - (57 if k == 3 else 0), 824, "%d ms" % (100 * k), 16, SUB)
	_text(38, 873, "Same footing and flight path     /     1 mm motion threshold     /     Separate recorded takes", 20, SUB)


func _run() -> void:
	var args := OS.get_cmdline_user_args()
	if args.size() != 3 or root.size != Vector2i(1600, 900) or DirAccess.dir_exists_absolute(args[2]) \
			or DirAccess.make_dir_recursive_absolute(args[2]) != OK:
		quit(2)
		return
	for path in [args[0], args[1]]:
		var take: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(path.path_join("take.json")))
		take.path = path
		take.index = -1
		panels.append(take)
	bold.base_font = ThemeDB.fallback_font
	bold.variation_embolden = .75
	root.add_child(canvas)
	canvas.scale = root.get_visible_rect().size / Vector2(1600, 900)
	canvas.draw.connect(_draw)
	var sound := preload("res://art/soundscape.gd").new()
	root.add_child(sound)
	sound.setup()
	for i in FRAMES:
		var previous := at_us
		slow = i >= 54 and i < 594
		if i < 54:
			at_us = roundi((i - 57) * 1e6 / 60.)
		elif slow:
			at_us = roundi((i - 114) * 1e6 / 1200.)
		else:
			at_us = 400000 + roundi((i - 594) * 1e6 / 60.)
		sound.advance(1. / 60., .65, 0.)
		if i == 114:
			sound.strike(false, false)
		for take in panels:
			if previous < take.motion and at_us >= take.motion:
				sound.strike(false, false)
			var index := maxi(0, take.times.bsearch(at_us, false) - 1)
			if index != take.index:
				var img := Image.load_from_file(take.path.path_join("%04d.jpg" % index))
				if take.index < 0:
					take.texture = ImageTexture.create_from_image(img)
				else:
					take.texture.update(img)
				take.index = index
		canvas.queue_redraw()
		await RenderingServer.frame_post_draw
		var shot := root.get_texture().get_image()
		if i == 0:
			print("CAPTURE frames=", FRAMES, " size=", shot.get_size(), " first_draw=", Engine.get_frames_drawn())
		if shot.save_jpg(args[2].path_join("%04d.jpg" % i), .97) != OK:
			quit(1)
			return
		await process_frame
	print("Shutdown requested 0")
	sound.queue_free()
	await create_timer(.4).timeout
	quit(0)
