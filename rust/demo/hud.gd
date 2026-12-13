extends Control
## Canvas drawn at a 1920 × 1080 reference resolution. Retain the playable
## view while the field guide is closed, including on ultrawide displays.
signal command(action: String)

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
var pos := Vector3.ZERO
var yaw := 0.0
var perf := ""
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


func _mouse(p: Vector2, right: bool) -> void:
	_panel(Rect2(p.x-10,p.y-14,20,28),Color.TRANSPARENT,8,SUB)
	draw_line(p+Vector2(-9,-2),p+Vector2(9,-2),SUB,1.3,true)
	draw_line(p+Vector2(0,-14),p+Vector2(0,-2),SUB,1.3,true)
	_panel(Rect2(p.x+(1 if right else -8),p.y-12,7,9),AMBER,4)


func _button(key: String, label: String, rect: Rect2, primary := false) -> void:
	var hover := rect.has_point(get_local_mouse_position())
	hit_boxes[key] = rect
	_panel(rect,AMBER.lightened(.18 if hover else 0.0) if primary else Color("39636b" if hover else "23464f"),10)
	_text(rect.get_center()+Vector2(0,7),label,20,INK if primary else PAPER,bold,true)


func _guide(c: Vector2) -> void:
	draw_rect(Rect2(Vector2.ZERO,size),Color("041c2899"))
	var o := c - Vector2(339,366)
	_panel(Rect2(o,Vector2(678,732)),Color("102a33fa"),22,Color("9cdfc745"))
	_badge(o+Vector2(68,58),1.08)
	_text(o+Vector2(113,64),"RIVENFJORD",26,PAPER,spaced)
	_text(o+Vector2(482,62),"ПОЛЕВОЙ ГИД",14,AMBER,spaced)
	draw_line(o+Vector2(40,100),o+Vector2(638,100),Color("42616b"),1.0)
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
		var y := 137.0 + i*37
		_text(o+Vector2(46,y),rows[i][0],18,MINT,bold)
		_text(o+Vector2(278,y),rows[i][1],19)
	_text(o+Vector2(46,456),"ТОЧКИ ПЕРЕМЕЩЕНИЯ",15,AMBER,spaced)
	for i in 4:
		_button(str(i+1), ["1   Дом","2   Бухта","3   Грот","4   Пик"][i],Rect2(o+Vector2(44+i*149,476),Vector2(142,48)))
	_text(o+Vector2(44,562),"Пробейте стену дома или выкопайте тоннель в скале.",18,SUB)
	if save_failed:
		_button("discard","Не удалось записать · Выйти без сохранения",Rect2(o+Vector2(44,571),Vector2(590,38)))
	else:
		_text(o+Vector2(44,590),"Изменения сохраняются автоматически.",18,SUB)
	_button("resume","Продолжить",Rect2(o+Vector2(44,621),Vector2(278,65)),true)
	_button("exit","Сохранить и выйти",Rect2(o+Vector2(335,621),Vector2(299,65)))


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
		_panel(Rect2(size.x-198,34,161,53),INK,12)
		_text(Vector2(size.x-175,67),"Esc",18,AMBER,bold)
		_text(Vector2(size.x-128,67),"Меню",18,PAPER,bold)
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
		var bar := Vector2(c.x-301,size.y-105)
		_panel(Rect2(bar,Vector2(602,64)),INK,17,Color("f9e3b448"))
		_mouse(bar+Vector2(36,32),false)
		_text(bar+Vector2(60,39),"Убрать",20,PAPER,bold)
		_mouse(bar+Vector2(179,32),true)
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
			_panel(Rect2(36,133,355,208),INK)
			var rows := perf.split("\n")
			for i in rows.size():
				_text(Vector2(55,166+i*29),rows[i],17,MINT if i==0 else PAPER,bold)
	if toast_time > 0:
		var w := regular.get_string_size(toast,HORIZONTAL_ALIGNMENT_LEFT,-1,20).x + 54
		_panel(Rect2(c.x-w*.5,size.y-179,w,49),INK,14)
		_text(Vector2(c.x,size.y-147),toast,20,PAPER,regular,true)
