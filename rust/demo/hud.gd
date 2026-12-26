extends Control
## Canvas drawn at a 1920 × 1080 reference resolution. Retain the playable
## view while the field guide is closed, including on ultrawide displays.
signal command(action: String)

const Quality = preload("res://quality.gd")
const Sculptor = preload("res://tools/sculptor.gd")
const FINISHES := [
	Color("ada89c"), Color("d2925f"), Color("d4775c"),
	Color("c0bfaf"), Color("869aaa"), Color("a6e3ec"), Color("65443a")
]
const DESTINATIONS := ["Start", "Cabin", "Bay", "Grotto", "Peak", "Overlook", "Bridge", "Hall", "Wall", "Harbour"]
const PAPER := Color("fff7de")
const INK := Color("102b33ef")
const AMBER := Color("ffcb69")
const MINT := Color("a6e3d6")
const SUB := Color("bfd2d0")
var bold := FontVariation.new()
var spaced := FontVariation.new()
var regular := FontVariation.new()
var japanese: FontFile
var chinese: FontFile
var language := preload("res://i18n/language.gd").new()
var toast := ""
var toast_time := 0.0
var loading := true
var menu := false
var metrics := false
var hud_hidden := false
var flying := true
var touring := false
var muted := false
var wood := false
var radius := 0.0
var sculptor: Sculptor
var fortress_target := false
var impact_target := false
var target_hint := ""
var debris_count := 0
var working := false
var pos := Vector3.ZERO
var yaw := 0.0
var perf := ""
var profile := ""
var time_to_draw := 0.0
var busy := false
var save_failed := false
var hit_boxes := {}
var ready_progress := 0.0
var place := "Pine Bay"


func _ready() -> void:
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	japanese = _font("res://i18n/ja.ttf")
	chinese = _font("res://i18n/zh_CN.ttf")
	regular.base_font = ThemeDB.fallback_font
	refresh_language()
	bold.base_font = regular
	bold.variation_embolden = .75
	spaced.base_font = regular
	spaced.variation_embolden = .86
	spaced.spacing_glyph = 3


# A source checkout and the Linux ZIP can start without an import cache.
# A Godot export carries the imported resource instead of the raw TTF.
func _font(path: String) -> FontFile:
	if ResourceLoader.exists(path) and not FileAccess.file_exists(path):
		return load(path) as FontFile
	var font := FontFile.new()
	font.data = FileAccess.get_file_as_bytes(path)
	return font


func refresh_language() -> void:
	var fonts: Array[Font] = [japanese, chinese]
	if language.code == "zh_CN":
		fonts.reverse()
	regular.fallbacks = fonts
	bold.fallbacks = fonts
	spaced.fallbacks = fonts
	toast_time = 0.0
	queue_redraw()


func notify(text: String, seconds := 2.2) -> void:
	toast = language.text(text)
	toast_time = seconds
	queue_redraw()


func _process(delta: float) -> void:
	toast_time -= delta
	time_to_draw -= delta
	if time_to_draw <= 0 or menu:
		time_to_draw = .045
		queue_redraw()


func _input(event: InputEvent) -> void:
	if not menu:
		return
	if event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT:
		for key in hit_boxes:
			if hit_boxes[key].has_point(get_global_transform_with_canvas().affine_inverse() * event.position):
				get_viewport().set_input_as_handled()
				command.emit(key)
				break


func _panel(r: Rect2, color := INK, roundness := 12, border := Color.TRANSPARENT) -> void:
	var box := StyleBoxFlat.new()
	box.bg_color = color
	box.set_corner_radius_all(roundness)
	if border.a > 0:
		box.border_color = border
		box.set_border_width_all(1)
	draw_style_box(box, r)


func _text(at: Vector2, text: String, pt := 20, color := PAPER, font: Font = null, centered := false, max_width := 0) -> void:
	var use := font if font else regular
	text = language.text(text)
	while max_width > 0 and pt > 13 and use.get_string_size(text,HORIZONTAL_ALIGNMENT_LEFT,-1,pt).x > max_width:
		pt -= 1
	if centered:
		at.x -= use.get_string_size(text,HORIZONTAL_ALIGNMENT_LEFT,-1,pt).x * .5
	draw_string(use,at.round(),text,HORIZONTAL_ALIGNMENT_LEFT,-1,pt,color)


func _badge(p: Vector2, s: float) -> void:
	draw_circle(p + Vector2(9,-10)*s,6*s,AMBER,true,-1,true)
	draw_polyline(PackedVector2Array([p+Vector2(-24,10)*s,p+Vector2(-7,-14)*s,
		p+Vector2(7,7)*s,p+Vector2(14,0)*s,p+Vector2(24,10)*s]),PAPER,s*3,true)
	draw_polyline(PackedVector2Array([p+Vector2(-18,17)*s,p+Vector2(-7,13)*s,
		p+Vector2(4,17)*s,p+Vector2(17,14)*s]),MINT,s*2.7,true)


func _mouse(p: Vector2, button: MouseButton) -> void:
	_panel(Rect2(p.x-10,p.y-14,20,28),Color.TRANSPARENT,8,SUB)
	draw_line(p+Vector2(-9,-2),p+Vector2(9,-2),SUB,1.3,true)
	draw_line(p+Vector2(0,-14),p+Vector2(0,-2),SUB,1.3,true)
	if button == MOUSE_BUTTON_MIDDLE:
		_panel(Rect2(p.x-3,p.y-11,6,12),AMBER,3)
	else:
		_panel(Rect2(p.x+(1 if button == MOUSE_BUTTON_RIGHT else -8),p.y-12,7,9),AMBER,4)


func _button(key: String, label: String, rect: Rect2, primary := false) -> void:
	var hover := rect.has_point(get_local_mouse_position())
	hit_boxes[key] = rect
	_panel(rect,AMBER.lightened(.18 if hover else 0.0) if primary else Color("39636b" if hover else "23464f"),10)
	_text(rect.get_center()+Vector2(0,7),label,20,INK if primary else PAPER,bold,true,int(rect.size.x)-12)


func _shortcut(at: Vector2, key: String, label: String, active := false) -> void:
	_panel(Rect2(at,Vector2(26,24)),AMBER if active else Color("28505a"),6)
	_text(at+Vector2(13,18),key,16,INK if active else AMBER,bold,true)
	_text(at+Vector2(35,18),label,16,MINT,bold)


func _guide(c: Vector2) -> void:
	draw_rect(Rect2(Vector2.ZERO,size),Color("041c2899"))
	var o := c - Vector2(396,457)
	_panel(Rect2(o,Vector2(792,914)),Color("102a33fa"),22,Color("9cdfc745"))
	_badge(o+Vector2(68,58),1.08)
	_text(o+Vector2(113,64),"RIVENFJORD",26,PAPER,spaced)
	_text(o+Vector2(660,62),"FIELD GUIDE",14,AMBER,spaced,true,176)
	var x := 44
	for code: String in language.LABELS:
		var rect := Rect2(o+Vector2(x,89),Vector2(109,42))
		_button("language/" + code, language.LABELS[code], rect, language.code == code)
		x += 119
	o.y += 52
	draw_line(o+Vector2(40,100),o+Vector2(752,100),Color("42616b"),1.0)
	var rows := [
		["Enter   ·   X","Free play or flyover  /  Camera"],
		["W A S D    ·    Shift","Move  /  Sprint"],
		["F    ·    Space","Fly or walk  /  Jump"],
		["E   /   Q","Ascend or descend in flight"],
		["LMB   /   RMB","Remove  /  Add material"],
		["Mouse wheel","Brush radius"],
		["L   ·   M","Flashlight  /  Sound"],
		["F3    ·    H","Stats  /  Hide HUD"],
		["F5    ·    Esc","Save  /  Resume"],
	]
	for i in rows.size():
		var y := 131.0 + i*30.5
		_text(o+Vector2(46,y),rows[i][0],18,MINT,bold,false,258)
		_text(o+Vector2(314,y),rows[i][1],19,PAPER,null,false,435)
	_text(o+Vector2(44,415),"FORTRESS TOOLS",15,AMBER,spaced)
	_shortcut(o+Vector2(290,393),"G","Ignite")
	_shortcut(o+Vector2(499,393),"P","Timber yard")
	_shortcut(o+Vector2(44,434),"V","Smooth / Cubes")
	_shortcut(o+Vector2(265,434),"B","Brush shape")
	_shortcut(o+Vector2(456,434),"C","Material")
	_shortcut(o+Vector2(621,434),"R","Repair")
	_text(o+Vector2(44,491),"Middle-click to knock a piece out of the wall.",18,SUB,null,false,407)
	_text(o+Vector2(470,491),"T Heat wood  /  Y Wet wood",17,MINT,bold,false,278)
	_text(o+Vector2(44,516),"In repair mode, left-click to restore the original shape.",18,SUB,null,false,704)
	_text(o+Vector2(44,546),"FAST TRAVEL",15,AMBER,spaced)
	for i in DESTINATIONS.size():
		var at := o + Vector2(44 + (i % 5) * 143,566 + (55 if i >= 5 else 0))
		var rect := Rect2(at,Vector2(132,46))
		hit_boxes[str(i)] = rect
		var hover := rect.has_point(get_local_mouse_position())
		_panel(rect,Color("39636b" if hover else "23464f"),10)
		_text(at+Vector2(13,29),str(i),17,AMBER,bold)
		_text(at+Vector2(77,29),DESTINATIONS[i],17,PAPER,bold,true,102)
	if save_failed:
		_button("discard","Save failed · Quit without saving",Rect2(o+Vector2(44,690),Vector2(704,46)))
	else:
		_text(o+Vector2(44,719),"Changes are saved automatically.",18,SUB)
	_button("resume","Resume",Rect2(o+Vector2(44,753),Vector2(226,65)),true)
	_button("mode","Free play" if touring else "Flyover",Rect2(o+Vector2(283,753),Vector2(226,65)))
	_button("exit","Save and quit",Rect2(o+Vector2(522,753),Vector2(226,65)))


func _brush_icon(p: Vector2) -> void:
	match sculptor.shape:
		0:
			draw_arc(p,10,0,TAU,30,AMBER,2,true)
			draw_arc(p+Vector2(0,1),6,PI*1.1,PI*1.5,8,AMBER,1.5,true)
		1:
			draw_polyline(PackedVector2Array([p+Vector2(0,-11),p+Vector2(10,-6),p+Vector2(10,6),
				p+Vector2(0,11),p+Vector2(-10,6),p+Vector2(-10,-6),p+Vector2(0,-11)]),AMBER,1.8,true)
			for offset in [Vector2(10,-6),Vector2(-10,-6),Vector2(0,11)]:
				draw_line(p,p+offset,AMBER,1.5,true)
		2:
			_panel(Rect2(p-Vector2(7,12),Vector2(14,24)),Color.TRANSPARENT,7,AMBER)
			draw_line(p-Vector2(7,0),p+Vector2(7,0),AMBER,1.5,true)
		3:
			draw_polyline(PackedVector2Array([p+Vector2(-11,-3),p+Vector2(-6,-9),p+Vector2(6,-9),
				p+Vector2(11,-3),p+Vector2(0,10),p+Vector2(-11,-3),p+Vector2(11,-3)]),AMBER,1.8,true)
			draw_polyline(PackedVector2Array([p+Vector2(-4,-3),p+Vector2(0,10),p+Vector2(4,-3)]),AMBER,1.5,true)


func _fortress_bar(c: Vector2) -> void:
	var p := Vector2(c.x-446,size.y-123)
	_panel(Rect2(p,Vector2(892,82)),INK,17,MINT if sculptor.restore else Color("f9e3b448"))
	_mouse(p+Vector2(30,23),MOUSE_BUTTON_LEFT)
	_text(p+Vector2(52,30),"Restore" if sculptor.restore and impact_target else "Remove",18,MINT if sculptor.restore else PAPER,bold,false,149)
	_mouse(p+Vector2(30,59),MOUSE_BUTTON_RIGHT)
	_text(p+Vector2(52,66),"Add",18,PAPER,bold)
	draw_line(p+Vector2(206,14),p+Vector2(206,68),Color("597277"))
	_mouse(p+Vector2(514,24),MOUSE_BUTTON_MIDDLE)
	_text(p+Vector2(534,30),"Impact",16,MINT,bold)
	_text(p+Vector2(503,64),"%.2f %s" % [radius, language.text("m")],18,AMBER,bold)
	_shortcut(p+Vector2(606,12),"C","Material")
	draw_circle(p+Vector2(617,57),9,FINISHES[sculptor.material_id-1],true,-1,true)
	_text(p+Vector2(637,64),sculptor.material_name(),19,PAPER,bold,false,119)
	if not impact_target:
		_text(p+Vector2(230,30),"Debris",18,MINT,bold)
		_text(p+Vector2(230,64),"Sphere",18,PAPER,bold)
	else:
		_static_tools(p)


func _static_tools(p: Vector2) -> void:
	_shortcut(p+Vector2(230,12),"V","Mesh")
	_text(p+Vector2(230,64),sculptor.mode_name(),20,PAPER,bold)
	_shortcut(p+Vector2(359,12),"B","Brush")
	_brush_icon(p+Vector2(371,57))
	_text(p+Vector2(394,64),sculptor.brush_name(),19,PAPER,bold,false,102)
	_shortcut(p+Vector2(766,12),"R","Mode",sculptor.restore)
	_text(p+Vector2(766,64),"Repair" if sculptor.restore else "Edit",19,MINT if sculptor.restore else PAPER,bold)


func _status() -> void:
	var edge := size.x - 198
	var count := debris_count > 0
	var width := (170 if count else 0) + (146 if working else 0)
	_panel(Rect2(edge-width,34,161+width,53),INK,12)
	if working:
		var p := Vector2(edge-width+28,60)
		var angle := Time.get_ticks_msec() * .006
		draw_arc(p,9,angle,angle+4.4,18,AMBER,2,true)
		_text(p+Vector2(20,7),"Working…",18,MINT,bold)
	if count:
		_text(Vector2(edge-155,67),"Debris",17,SUB)
		_text(Vector2(edge-37,67),str(debris_count),18,MINT,bold,true)
	if width:
		draw_line(Vector2(edge,47),Vector2(edge,74),Color("597277"))
	_text(Vector2(edge+23,67),"Esc",18,AMBER,bold)
	_text(Vector2(edge+70,67),"Menu",18,PAPER,bold)


func _tour_bar(c: Vector2) -> void:
	_panel(Rect2(36,33,349,86),INK,16,Color("ffefb533"))
	_badge(Vector2(82,73),1.17)
	_text(Vector2(127,70),"RIVENFJORD",24,PAPER,spaced)
	_text(Vector2(128,97),place,17,MINT,null,false,244)
	# A phone has neither key.
	if OS.has_feature("mobile"):
		return
	var bar := Vector2(c.x-196,size.y-105)
	_panel(Rect2(bar,Vector2(392,64)),INK,17,Color("f9e3b448"))
	_text(bar+Vector2(28,40),"Enter",19,AMBER,bold)
	_text(bar+Vector2(94,40),"Free play",19,PAPER,bold,false,140)
	draw_line(bar+Vector2(246,15),bar+Vector2(246,49),Color("657e7c"),1)
	_text(bar+Vector2(270,40),"Esc",19,AMBER,bold)
	_text(bar+Vector2(314,40),"Menu",19,PAPER,bold,false,70)


func _draw() -> void:
	var c := size*.5
	hit_boxes.clear()
	if loading:
		draw_rect(Rect2(Vector2.ZERO,size), Color("102d36"))
		_badge(c-Vector2(0,94),2.6)
		_text(c+Vector2(0,9),"RIVENFJORD",55,PAPER,spaced,true)
		_text(c+Vector2(0, 60),"Building the coast…",21,MINT,regular,true)
		draw_line(c+Vector2(-170,98),c+Vector2(170,98),Color("385960"),3)
		draw_line(c+Vector2(-170,98),c+Vector2(-170+340*ready_progress,98),AMBER,3)
		return
	if menu:
		_guide(c)
	elif touring and not hud_hidden:
		_tour_bar(c)
	elif not hud_hidden:
		_panel(Rect2(36,33,349,86),INK,16,Color("ffefb533"))
		_badge(Vector2(82,73),1.17)
		_text(Vector2(127,70),"RIVENFJORD",24,PAPER,spaced)
		_text(Vector2(128,97),"%s   /   %d %s" % [language.text(place), roundi(pos.y), language.text("m")],17,MINT,null,false,244)
		_status()
		_panel(Rect2(c.x-236,32,472,56),Color("0c283594"),19,Color("d4e7e433"))
		# Navigation tape. North points toward the open water (-Z).
		for i in range(-36,73):
			var angle := i * 10
			var x := c.x + (angle - fposmod(-rad_to_deg(yaw),360.0)) * 4.1
			if absf(x-c.x) > 226:
				continue
			var a := smoothstep(226,162,absf(x-c.x))
			var col := Color(1,1,.95,a)
			if angle % 90 == 0:
				var cardinal: String = language.text(["N","E","S","W"][posmod(angle/90,4)])
				draw_string_outline(bold,Vector2(x-8,72),cardinal,HORIZONTAL_ALIGNMENT_LEFT,-1,23,5,Color(.02,.09,.13,a*.6))
				_text(Vector2(x-8,72),cardinal,23,col,bold)
			else:
				var p := Vector2(x,61)
				var h := 8 if angle%30 else 15
				draw_line(p,p+Vector2(0,h),Color(.02,.09,.1,a*.65),4)
				draw_line(p,p+Vector2(0,h),col,2)
		draw_colored_polygon(PackedVector2Array([Vector2(c.x-8,30),Vector2(c.x+8,30),Vector2(c.x,43)]),AMBER)
		draw_circle(c,5,Color("071f2ca0"))
		draw_circle(c,3,PAPER)
		if fortress_target and sculptor:
			_fortress_bar(c)
		elif not target_hint.is_empty():
			var centre := Vector2(c.x, size.y - 73)
			_panel(Rect2(centre - Vector2(188, 31), Vector2(376, 62)), INK, 17)
			if target_hint in ["Fell tree", "Break rock"]:
				_mouse(centre - Vector2(141, 0), MOUSE_BUTTON_LEFT)
			_text(centre + Vector2(0, 7), target_hint, 20, MINT, bold, true, 250)
		else:
			var bar := Vector2(c.x-301,size.y-105)
			_panel(Rect2(bar,Vector2(602,64)),INK,17,Color("f9e3b448"))
			_mouse(bar+Vector2(36,32),MOUSE_BUTTON_LEFT)
			_text(bar+Vector2(60,39),"Remove",20,PAPER,bold)
			_mouse(bar+Vector2(179,32),MOUSE_BUTTON_RIGHT)
			_text(bar+Vector2(201,39),"Add",20,PAPER,bold)
			draw_line(bar+Vector2(328,15),bar+Vector2(328,49),Color("657e7c"),1)
			draw_arc(bar+Vector2(362,32),12,0,TAU,24,AMBER,2,true)
			draw_line(bar+Vector2(362,32),bar+Vector2(374,32),AMBER,2,true)
			_text(bar+Vector2(388,39),"%s   %.2f %s" % [language.text("Wood" if wood else "Terrain"), radius, language.text("m")],19,AMBER,bold,false,202)
		_panel(Rect2(36,size.y-97,175,53),INK,12)
		_text(Vector2(58,size.y-63),"F",18,AMBER,bold)
		_text(Vector2(91,size.y-63),"Flying" if flying else "Walking",19,PAPER,bold)
		if busy:
			_text(Vector2(size.x-207,size.y-62),"Saving…",19,PAPER,bold)
		if metrics:
			var rows := perf.split("\n")
			rows.append("%s    %s" % [language.text("Profile"), language.text(profile)])
			if Quality.TERRAIN.has(profile):
				var terrain: Dictionary = Quality.TERRAIN[profile]
				rows.append("%s    %d LOD  ·  %d vx" % [language.text("Terrain"),
					terrain.lod_count, terrain.view_distance])
			_panel(Rect2(36,133,355,34+rows.size()*29),INK)
			for i in rows.size():
				_text(Vector2(55,166+i*29),rows[i],17,MINT if i==0 else PAPER,bold)
	if toast_time > 0:
		var w := regular.get_string_size(toast,HORIZONTAL_ALIGNMENT_LEFT,-1,20).x + 54
		var y := size.y - (40 if menu else 185)
		_panel(Rect2(c.x-w*.5,y,w,49),INK,14)
		_text(Vector2(c.x,y+32),toast,20,PAPER,regular,true)
