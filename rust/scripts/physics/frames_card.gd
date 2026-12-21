extends SceneTree
## Annotate captured play with the separate measurements taken without readback.
var card := Control.new()
var font := FontVariation.new()


func _initialize() -> void:
	_render.call_deferred()


func _render() -> void:
	root.content_scale_mode = Window.CONTENT_SCALE_MODE_DISABLED
	root.size = Vector2i(1920, 144)
	font.base_font = ThemeDB.fallback_font
	font.variation_embolden = .55
	root.add_child(card)
	card.draw.connect(_draw)
	card.queue_redraw()
	await RenderingServer.frame_post_draw
	var image := root.get_texture().get_image()
	var ok := image.get_size() == root.size and image.save_png(OS.get_cmdline_user_args()[0]) == OK
	quit(0 if ok else 1)


func _text(x: int, y: int, text: String, size: int, color: Color) -> void:
	card.draw_string(font, Vector2(x, y), text, HORIZONTAL_ALIGNMENT_LEFT, -1, size, color)


func _draw() -> void:
	var args := OS.get_cmdline_user_args()
	var paper := Color("f5f8ee")
	var sub := Color("acc6ca")
	card.draw_rect(Rect2(0,0,1920,144), Color("0d222b"))
	_text(38, 58, "3 RUNS PER BUILD", 28, paper)
	_text(38, 103, "Recording off", 29, sub)
	var titles := ["Mac FPS", "Galaxy A16 FPS", "A16 frames over 25 ms", "Server save time per run"]
	var positions := [402, 732, 1094, 1508]
	for i in 4:
		var x: int = positions[i]
		card.draw_rect(Rect2(x - 30, 25, 2, 94), Color("304950"))
		_text(x, 47, titles[i], 26, sub)
		var before := args[1 + 2*i]
		var after := args[2 + 2*i]
		_text(x, 105, before, 40, Color("ffce88"))
		var at := x + int(font.get_string_size(before, HORIZONTAL_ALIGNMENT_LEFT, -1, 40).x) + 21
		card.draw_line(Vector2(at,91), Vector2(at+35,91), sub, 3, true)
		card.draw_polyline(PackedVector2Array([Vector2(at+23,80),Vector2(at+35,91),Vector2(at+23,102)]), sub, 3, true)
		_text(at+56, 105, after, 40, Color("79ebd1"))
