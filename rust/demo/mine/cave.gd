extends Node3D
## A cutaway at half-metre pitch. The host owns only the current terrain window.
const Works = preload("res://mine/works.gd")
const Art = preload("res://tools/town_art.gd")
const SIZE := Vector3i(96,24,6)
const PITCH := 0.5
const SAVE := "user://cave-water.bin"
var world := RivenCaveWater.new()
var mesher := VoxelMesherCubes.new()
var camera := Camera3D.new()
var water := MultiMesh.new()
var liquid := ShaderMaterial.new()
var pages := {}
var tick := 0
var loaded := 0
var evicted := 0
var full := false
var centre := 16.
var clock := 0.
var manual := false
var hud := Label.new()


func _setup() -> void:
	var bg := WorldEnvironment.new()
	var env := Environment.new()
	env.background_mode = Environment.BG_COLOR
	env.background_color = Color("101422")
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.ambient_light_color = Color("bbbeee")
	env.ambient_light_energy = .56
	env.tonemap_mode = Environment.TONE_MAPPER_FILMIC
	bg.environment = env
	add_child(bg)
	var sun := DirectionalLight3D.new()
	sun.rotation_degrees = Vector3(-28,-26,0)
	sun.light_energy = .78
	sun.light_color = Color("dfecff")
	add_child(sun)
	add_child(camera)
	camera.current = true
	var palette := VoxelColorPalette.new()
	var colors := ["00000000","454058","554965","605571","463d58","4d4356"]
	for i in colors.size():
		palette.set_color(i,Color(colors[i]))
	mesher.set_palette(palette)
	mesher.set_color_mode(VoxelMesherCubes.COLOR_MESHER_PALETTE)
	var finish := ShaderMaterial.new()
	finish.shader = preload("res://tools/journal_wall.gdshader")
	mesher.set_material_by_index(0,finish)
	liquid.shader = preload("res://mine/cave_water.gdshader")
	var cube := BoxMesh.new()
	cube.material = liquid
	water.transform_format = MultiMesh.TRANSFORM_3D
	water.mesh = cube
	water.instance_count = 1024
	water.visible_instance_count = 0
	var batch := MultiMeshInstance3D.new()
	batch.multimesh = water
	batch.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(batch)
	var overlay := CanvasLayer.new()
	add_child(overlay)
	overlay.add_child(hud)
	hud.position = Vector2(18,16)
	hud.add_theme_color_override("font_outline_color",Color("101523"))
	hud.add_theme_constant_override("outline_size",6)


func _dress(id: int, parent: Node3D) -> void:
	var host := Works.new()
	parent.add_child(host)
	host.add_child(host.pool)
	host.rng.seed = 555+id
	host.paint.vertex_color_use_as_albedo = true
	host.paint.vertex_color_is_srgb = true
	host.gem.shader = preload("res://mine/geode.gdshader")
	host.flame.emission_enabled = true
	host.flame.emission = Color("ffac38")
	host.flame.emission_energy = 4.
	var art := Art.new()
	var x := id*8.
	# Timber galleries on the exposed cliff, clear of the seam at x=16.
	for i in 16:
		var px := x+.25+.5*i
		if absf(px-16.) < .65:
			continue
		var y := 6.1 if id<4 else 2.45
		art.box(Vector3(px,y,3.32),Vector3(.485,.115,1.52),Works.WOOD.lightened(.045*(i%3)))
		for z in [2.71,3.93]:
			art.box(Vector3(px,y+.097,z),Vector3(.50,.07,.07),Works.STEEL)
		if i%4==1:
			art.box(Vector3(px,y-.35,3.44),Vector3(.14,.81,.14),Works.WOOD)
			art.spar(Vector3(px,y-.78,3.44),Vector3(px+.77,y,3.44),.13,Works.WOOD)
			art.box(Vector3(px,y-.29,3.44),Vector3(.19,.12,.19),Works.IRON)
		if i%3==0:
			art.box(Vector3(px,11.86,3.),Vector3(.5,.3,.36),Works.TAR)
	for i in 3:
		var px := x+1.25+i*2.5
		if absf(px-16.)<1.6:
			continue
		var y := 6.1 if id<4 else 2.45
		art.box(Vector3(px,y+.72,3.12),Vector3(.15,1.42,.15),Works.WOOD)
		art.box(Vector3(px,y+1.43,3.12),Vector3(1.05,.15,.23),Works.END_GRAIN)
		host._lantern(host,Vector3(px+.36,y+1.03,3.36),4.)
	if id in [1,2]:
		# Two bays of the lower timber lining disappear as the water rises.
		for dx in [2.2,5.6]:
			var post: float = x+dx
			if post<11. or post>21.:
				continue
			art.box(Vector3(post,2.14,1.32),Vector3(.21,2.85,.22),Works.WOOD)
			art.box(Vector3(post,3.20,1.32),Vector3(2.42,.19,.24),Works.END_GRAIN)
			for side in [-1,1]:
				art.spar(Vector3(post,2.48,1.32),Vector3(post+side*.78,3.21,1.32),.14,Works.WOOD)
			host._lantern(host,Vector3(post+.65,2.75,1.66),3.7)
		var px := 14.95 if id==1 else 17.05
		art.box(Vector3(px,5.6,3.18),Vector3(.13,3.9,.18),Works.BRASS)
		for j in 9:
			art.box(Vector3(px,3.75+.46*j,3.27),Vector3(.34,.07,.12),Works.IRON)
	if id in [1,2,3,4]:
		host._cart(Transform3D(Basis(Vector3.UP,PI*.5),Vector3(x+4.4,5.947 if id<4 else 2.297,3.32)),true)
	for i in 2:
		var px := x+1.5+4.8*i
		var tint: Color = [Works.VIOLET,Works.ICE,Works.JADE][(id+i)%3]
		host._geode(Vector3(px,.46,3.24),1.3+.42*i,tint,Vector3(.31,.89,.34).normalized())
		host._geode(Vector3(px,11.82,3.09),1.12,tint,Vector3(.12,-.94,.27).normalized())
	host._batch(art)


func _rebuild(id: int) -> bool:
	var cells := VoxelBuffer.new()
	cells.create(18,26,8)
	if not cells.set_channel_from_byte_array(VoxelBuffer.CHANNEL_COLOR,world.page(id)):
		return false
	var body: StaticBody3D = pages[id]
	var pair := mesher.build_mesh_with_collision(cells,PITCH)
	body.set_meta("cells",cells)
	body.get_child(0).mesh = pair.get("mesh")
	body.get_child(1).shape = pair.get("shape")
	return true


func _focus(x: float) -> bool:
	centre = x
	var band := roundi(x/8.)
	for id in 6:
		var wanted := full or (id>=band-2 and id<band+2)
		if not wanted and pages.has(id):
			pages[id].free()
			pages.erase(id)
			evicted += 1
		elif wanted and not pages.has(id):
			var body := StaticBody3D.new()
			body.position.x = id*8.
			body.collision_layer = 2
			var surface := MeshInstance3D.new()
			surface.scale = Vector3.ONE*PITCH
			body.add_child(surface)
			body.add_child(CollisionShape3D.new())
			add_child(body)
			pages[id] = body
			if not _rebuild(id):
				return false
			# Decorations use world coordinates and share the page lifetime.
			var origin := Node3D.new()
			origin.position.x = -id*8.
			body.add_child(origin)
			_dress(id,origin)
			loaded += 1
	return true


func _edit(lo: Vector3i, hi: Vector3i, rock: bool) -> int:
	for id in range(lo.x/16,(hi.x-1)/16+1):
		if not pages.has(id):
			return -1
	var changed := world.edit(lo,hi,rock)
	if changed>0:
		for id in pages:
			if id*16 <= hi.x and (id+1)*16 >= lo.x and not _rebuild(id):
				return -1
	return changed


func _display(zoom := 0.) -> void:
	camera.fov = 43.
	camera.position = Vector3(centre+.55*sin(.019*tick),7.42,19.1-zoom*6.)
	camera.look_at(Vector3(centre,6.,2.8))
	var runs := world.columns(0,SIZE.x)
	var count := 0
	liquid.set_shader_parameter("seconds",tick/30.)
	for i in range(0,runs.size(),4):
		if not pages.has(int(runs[i])/16):
			continue
		var h := runs[i+3]*PITCH
		var p := Vector3(runs[i]+.5,runs[i+1],runs[i+2]+.5)*PITCH
		p.y += h*.5
		if count>=water.instance_count:
			water.instance_count *= 2
			_display(zoom)
			return
		water.set_instance_transform(count,Transform3D(Basis.from_scale(Vector3(PITCH,h,PITCH)),p))
		count += 1
	water.visible_instance_count = count


func _save(path: String) -> bool:
	var out := FileAccess.open(path+".tmp",FileAccess.WRITE)
	if not out:
		return false
	out.store_buffer(world.snapshot())
	out.flush()
	var ok := out.get_error()==OK
	out.close()
	return ok and DirAccess.rename_absolute(path+".tmp",path)==OK


func _load(path: String) -> bool:
	var file := FileAccess.open(path,FileAccess.READ)
	if not file or file.get_length()>2200000:
		return false
	var next := RivenCaveWater.new()
	var restored := next.restore(file.get_buffer(file.get_length()))
	if restored<0 or next.dimensions()!=SIZE:
		return false
	world = next
	tick = restored
	return true


func _ready() -> void:
	if FileAccess.file_exists(SAVE) and not _load(SAVE):
		push_error("Unreadable cave save")
		get_tree().quit(1)
		return
	_setup()
	full = "--resident" in OS.get_cmdline_user_args()
	if not _focus(16.):
		get_tree().quit(1)
		return
	manual = true
	_display()


func _input(event: InputEvent) -> void:
	if not manual:
		return
	if event.is_action_pressed("ui_cancel"):
		if _save(SAVE):
			get_tree().quit()
		return
	if event is InputEventKey and event.pressed and not event.echo:
		if event.keycode == KEY_F5 and not _save(SAVE):
			push_error("Cave save failed")
		if event.keycode == KEY_SPACE:
			_edit(Vector3i(31,8,2),Vector3i(33,15,6),false)
		if event.keycode == KEY_B:
			_edit(Vector3i(31,14,2),Vector3i(33,15,6),true)
	if (event is InputEventMouseButton and event.pressed and event.button_index in [1,2]) or (event is InputEventScreenTouch and event.pressed):
		var ray := camera.project_ray_normal(event.position)
		var start := camera.project_ray_origin(event.position)
		var p := Vector3i(((start+ray*((3.-start.z)/ray.z))/PITCH).floor())
		if p.x>=0 and p.x<96 and p.y>=0 and p.y<24:
			_edit(Vector3i(p.x,p.y,1),Vector3i(p.x+1,p.y+1,6),event is InputEventMouseButton and event.button_index==2)


func _physics_process(dt: float) -> void:
	if not manual:
		return
	clock += dt
	var axis := Input.get_axis("ui_left","ui_right")
	if not _focus(clampf(centre+axis*dt*9.,7.,41.)):
		get_tree().quit(1)
		return
	while clock>=1./30.:
		clock -= 1./30.
		tick = world.advance(tick)
	_display()
	hud.text = "RIFT    /    %d pages    /    %d cavities\nArrows   pan     Click   cut     Right click   fill     Space   drill     B   plug     F5   save"%[pages.size(),world.regions()]
