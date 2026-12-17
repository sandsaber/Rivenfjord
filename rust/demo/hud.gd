extends Control
## Canvas drawn at a 1920 × 1080 reference resolution. Retain the playable
## view while the field guide is closed, including on ultrawide displays.
signal command(action: String)

const Sculptor = preload("res://tools/sculptor.gd")
const FINISHES := [
	Color("ada89c"), Color("d2925f"), Color("d4775c"),
	Color("c0bfaf"), Color("869aaa"), Color("a6e3ec")
]
const DESTINATIONS := ["Старт", "Дом", "Бухта", "Грот", "Пик", "Панорама", "Мост", "Зал", "Стена", "Гавань"]
const PAPER := Color("fff7de")
const INK := Color("102b33ef")
const AMBER := Color("ffcb69")
const MINT := Color("a6e3d6")
const SUB := Color("bfd2d0")
var bold := FontVariation.new()
var spaced := FontVariation.new()
var regular: Font
var toast := ""
var toast_time := 0.0
var loading := true
var menu := false
var metrics := false
var hud_hidden := false
var flying := true
var muted := false
var wood := false
var radius := 0.0
var sculptor: Sculptor
var fortress_target := false
var impact_target := false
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
var place := "Сосновая бухта"


func _ready() -> void:
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	regular = ThemeDB.fallback_font
	bold.base_font = regular
	bold.variation_embolden = .75
	spaced.base_font = regular
	spaced.variation_embolden = .86
	spaced.spacing_glyph = 3


func notify(text: String, seconds := 2.2) -> void:
	toast = text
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


func _text(at: Vector2, text: String, pt := 20, color := PAPER, font: Font = null, centered := false) -> void:
	var use := font if font else regular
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
	_text(rect.get_center()+Vector2(0,7),label,20,INK if primary else PAPER,bold,true)


func _shortcut(at: Vector2, key: String, label: String, active := false) -> void:
	_panel(Rect2(at,Vector2(26,24)),AMBER if active else Color("28505a"),6)
	_text(at+Vector2(13,18),key,16,INK if active else AMBER,bold,true)
	_text(at+Vector2(35,18),label,16,MINT,bold)


func _guide(c: Vector2) -> void:
	draw_rect(Rect2(Vector2.ZERO,size),Color("041c2899"))
	var o := c - Vector2(396,431)
	_panel(Rect2(o,Vector2(792,862)),Color("102a33fa"),22,Color("9cdfc745"))
	_badge(o+Vector2(68,58),1.08)
	_text(o+Vector2(113,64),"RIVENFJORD",26,PAPER,spaced)
	_text(o+Vector2(596,62),"ПОЛЕВОЙ ГИД",14,AMBER,spaced)
	draw_line(o+Vector2(40,100),o+Vector2(752,100),Color("42616b"),1.0)
	var rows := [
		["W A S D    ·    Shift","Движение  /  ускорение"],
		["F    ·    Space","Полёт или ходьба  /  прыжок"],
		["E   /   Q","Вверх и вниз в полёте"],
		["ЛКМ   /   ПКМ","Убрать  /  добавить материал"],
		["Колесо мыши","Радиус кисти"],
		["L   ·   M","Фонарь  /  звук"],
		["F3    ·    H","Статистика  /  скрыть интерфейс"],
		["F5    ·    Esc","Сохранить  /  вернуться"],
	]
	for i in rows.size():
		var y := 136.0 + i*33
		_text(o+Vector2(46,y),rows[i][0],18,MINT,bold)
		_text(o+Vector2(314,y),rows[i][1],19)
	_text(o+Vector2(44,415),"ИНСТРУМЕНТЫ КРЕПОСТИ",15,AMBER,spaced)
	_shortcut(o+Vector2(44,434),"V","Smooth / Cubes")
	_shortcut(o+Vector2(265,434),"B","Форма кисти")
	_shortcut(o+Vector2(456,434),"C","Материал")
	_shortcut(o+Vector2(621,434),"R","Ремонт")
	_text(o+Vector2(44,491),"Нажмите колёсико, чтобы выбить часть стены.",18,SUB)
	_text(o+Vector2(44,516),"При ремонте ЛКМ возвращает постройке исходную форму.",18,SUB)
	_text(o+Vector2(44,546),"ТОЧКИ ПЕРЕМЕЩЕНИЯ",15,AMBER,spaced)
	for i in DESTINATIONS.size():
		var at := o + Vector2(44 + (i % 5) * 143,566 + (55 if i >= 5 else 0))
		var rect := Rect2(at,Vector2(132,46))
		hit_boxes[str(i)] = rect
		var hover := rect.has_point(get_local_mouse_position())
		_panel(rect,Color("39636b" if hover else "23464f"),10)
		_text(at+Vector2(13,29),str(i),17,AMBER,bold)
		_text(at+Vector2(77,29),DESTINATIONS[i],17,PAPER,bold,true)
	if save_failed:
		_button("discard","Не удалось записать · Выйти без сохранения",Rect2(o+Vector2(44,690),Vector2(704,46)))
	else:
		_text(o+Vector2(44,719),"Изменения сохраняются автоматически.",18,SUB)
	_button("resume","Продолжить",Rect2(o+Vector2(44,753),Vector2(346,65)),true)
	_button("exit","Сохранить и выйти",Rect2(o+Vector2(402,753),Vector2(346,65)))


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
	_text(p+Vector2(52,30),"Восстановить" if sculptor.restore else "Убрать",18,MINT if sculptor.restore else PAPER,bold)
	_mouse(p+Vector2(30,59),MOUSE_BUTTON_RIGHT)
	_text(p+Vector2(52,66),"Добавить",18,PAPER,bold)
	draw_line(p+Vector2(206,14),p+Vector2(206,68),Color("597277"))
	_shortcut(p+Vector2(230,12),"V","Сетка")
	_text(p+Vector2(230,64),sculptor.mode_name(),20,PAPER,bold)
	_shortcut(p+Vector2(359,12),"B","Кисть")
	_brush_icon(p+Vector2(371,57))
	_text(p+Vector2(394,64),sculptor.brush_name(),19,PAPER,bold)
	if impact_target:
		_mouse(p+Vector2(514,24),MOUSE_BUTTON_MIDDLE)
		_text(p+Vector2(534,30),"Удар",16,MINT,bold)
	_text(p+Vector2(503,64),"%.2f м" % radius,18,AMBER,bold)
	_shortcut(p+Vector2(606,12),"C","Материал")
	draw_circle(p+Vector2(617,57),9,FINISHES[sculptor.material_id-1],true,-1,true)
	_text(p+Vector2(637,64),sculptor.material_name(),19,PAPER,bold)
	_shortcut(p+Vector2(766,12),"R","Режим",sculptor.restore)
	_text(p+Vector2(766,64),"Ремонт" if sculptor.restore else "Правка",19,MINT if sculptor.restore else PAPER,bold)


func _status() -> void:
	var edge := size.x - 198
	var count := debris_count > 0
	var width := (170 if count else 0) + (146 if working else 0)
	_panel(Rect2(edge-width,34,161+width,53),INK,12)
	if working:
		var p := Vector2(edge-width+28,60)
		var angle := Time.get_ticks_msec() * .006
		draw_arc(p,9,angle,angle+4.4,18,AMBER,2,true)
		_text(p+Vector2(20,7),"Расчёт…",18,MINT,bold)
	if count:
		_text(Vector2(edge-155,67),"Обломки",17,SUB)
		_text(Vector2(edge-37,67),str(debris_count),18,MINT,bold,true)
	if width:
		draw_line(Vector2(edge,47),Vector2(edge,74),Color("597277"))
	_text(Vector2(edge+23,67),"Esc",18,AMBER,bold)
	_text(Vector2(edge+70,67),"Меню",18,PAPER,bold)


func _draw() -> void:
	var c := size*.5
	hit_boxes.clear()
	if loading:
		draw_rect(Rect2(Vector2.ZERO,size), Color("102d36"))
		_badge(c-Vector2(0,94),2.6)
		_text(c+Vector2(0,9),"RIVENFJORD",55,PAPER,spaced,true)
		_text(c+Vector2(0, 60),"Собираем побережье",21,MINT,regular,true)
		draw_line(c+Vector2(-170,98),c+Vector2(170,98),Color("385960"),3)
		draw_line(c+Vector2(-170,98),c+Vector2(-170+340*ready_progress,98),AMBER,3)
		return
	if menu:
		_guide(c)
	elif not hud_hidden:
		_panel(Rect2(36,33,349,86),INK,16,Color("ffefb533"))
		_badge(Vector2(82,73),1.17)
		_text(Vector2(127,70),"RIVENFJORD",24,PAPER,spaced)
		_text(Vector2(128,97),place+"   /   %d м" % roundi(pos.y),17,MINT)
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
				var cardinal: String = ["С","В","Ю","З"][posmod(angle/90,4)]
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
		else:
			var bar := Vector2(c.x-301,size.y-105)
			_panel(Rect2(bar,Vector2(602,64)),INK,17,Color("f9e3b448"))
			_mouse(bar+Vector2(36,32),MOUSE_BUTTON_LEFT)
			_text(bar+Vector2(60,39),"Убрать",20,PAPER,bold)
			_mouse(bar+Vector2(179,32),MOUSE_BUTTON_RIGHT)
			_text(bar+Vector2(201,39),"Добавить",20,PAPER,bold)
			draw_line(bar+Vector2(328,15),bar+Vector2(328,49),Color("657e7c"),1)
			draw_arc(bar+Vector2(362,32),12,0,TAU,24,AMBER,2,true)
			draw_line(bar+Vector2(362,32),bar+Vector2(374,32),AMBER,2,true)
			_text(bar+Vector2(388,39),("Дерево" if wood else "Грунт")+"   %.2f м"%radius,19,AMBER,bold)
		_panel(Rect2(36,size.y-97,175,53),INK,12)
		_text(Vector2(58,size.y-63),"F",18,AMBER,bold)
		_text(Vector2(91,size.y-63),"Полёт" if flying else "Пешком",19,PAPER,bold)
		if busy:
			_text(Vector2(size.x-207,size.y-62),"Сохранение…",19,PAPER,bold)
		if metrics:
			var rows := perf.split("\n")
			rows.append("Профиль    %s" % profile)
			_panel(Rect2(36,133,355,34+rows.size()*29),INK)
			for i in rows.size():
				_text(Vector2(55,166+i*29),rows[i],17,MINT if i==0 else PAPER,bold)
	if toast_time > 0:
		var w := regular.get_string_size(toast,HORIZONTAL_ALIGNMENT_LEFT,-1,20).x + 54
		var y := size.y - (82 if menu else 185)
		_panel(Rect2(c.x-w*.5,y,w,49),INK,14)
		_text(Vector2(c.x,y+32),toast,20,PAPER,regular,true)
