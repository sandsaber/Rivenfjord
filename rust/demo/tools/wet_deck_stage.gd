extends Node3D
## Art and playback camera for the wet deck shot. State comes from the lab.
const Art = preload("res://tools/town_art.gd")
const WATER_SHADER = preload("res://tools/wet_deck_water.gdshader")
const WIDTH := 32
const DEPTH := 16
const PITCH := .125
const WOOD := Color("78482f")
const GRAIN := Color("aa7046")
const TAR := Color("382833")
const IRON := Color("343441")
const STEEL := Color("9b9ba8")
const BRASS := Color("c99554")
const STONE := Color("54505d")
const SLATE := Color("383a4e")
const SAND := Color("d9ac67")
const GRAVEL := Color("9d8b91")

var camera := Camera3D.new()
var _rng := RandomNumberGenerator.new()
var _stone := StandardMaterial3D.new()
var _water := ShaderMaterial.new()
var _water_edges: ShaderMaterial
var _surface: ImageTexture
var _surface_bytes := PackedByteArray()
var _prior_heights := PackedFloat32Array()
var _grains := MultiMesh.new()
var _last_grains := PackedInt32Array()
var _cut: MeshInstance3D


func setup() -> void:
	_rng.seed = 596
	_stone.vertex_color_use_as_albedo = true
	_stone.vertex_color_is_srgb = true
	_stone.roughness = .88
	_build_room()
	_build_water()
	var cube := BoxMesh.new()
	cube.size = Vector3.ONE
	_grains.transform_format = MultiMesh.TRANSFORM_3D
	_grains.use_colors = true
	_grains.mesh = cube
	_grains.instance_count = 4096
	_grains.visible_instance_count = 0
	_grains.custom_aabb = AABB(Vector3(-.25, -.5, -.25), Vector3(8.5, 6., 4.5))
	var particles := MultiMeshInstance3D.new()
	particles.multimesh = _grains
	particles.material_override = _stone
	particles.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(particles)
	add_child(camera)
	camera.current = true
	camera.fov = 35.
	_camera_at(0)


func show_tick(tick: int, heights: PackedFloat32Array, grains: PackedInt32Array, _braced: bool, bypass: bool) -> void:
	_camera_at(tick)
	_water.set_shader_parameter("clock", float(tick)/60.)
	_water_edges.set_shader_parameter("clock", float(tick)/60.)
	_cut.visible = not bypass
	if heights.size() == WIDTH*DEPTH:
		for cell in heights.size():
			var offset := cell*4
			var bounded := clampf(heights[cell], 0., 2.)
			var encoded := roundi(bounded*32767.5)
			_surface_bytes[offset] = encoded >> 8
			_surface_bytes[offset+1] = encoded & 255
			_surface_bytes[offset+2] = roundi(255.*clampf(absf(heights[cell]-_prior_heights[cell])*18., 0., 1.)) if tick > 0 else 0
		_surface.update(Image.create_from_data(WIDTH, DEPTH, false, Image.FORMAT_RGBA8, _surface_bytes))
		_prior_heights = heights.duplicate()
	if _last_grains == grains:
		return
	_last_grains = grains
	@warning_ignore("integer_division")
	var count := grains.size()/4
	if count > _grains.instance_count:
		_grains.instance_count = maxi(count, _grains.instance_count*2)
	_grains.visible_instance_count = count
	for i in count:
		var j := i*4
		var x := grains[j]
		var y := grains[j+1]
		var z := grains[j+2]
		var sand := grains[j+3] == 1
		var variant := posmod(x*31+y*73+z*109, 19)
		var center := (Vector3(x, y, z)+Vector3.ONE*.5)*PITCH
		var side := .116 if sand else .105+variant*.001
		var basis := Basis.from_scale(Vector3(side, side*(.95 if sand else 1.04), side))
		_grains.set_instance_transform(i, Transform3D(basis, center))
		var tint := SAND if sand else GRAVEL
		_grains.set_instance_color(i, tint.darkened(float(variant)*.015))


func _camera_at(tick: int) -> void:
	var progress := smoothstep(0., 539., float(tick))
	var release := smoothstep(114., 222., float(tick))
	camera.position = Vector3(5.62-3.54*progress, 6.35+1.29*release, 10.55-1.94*release)
	camera.look_at(Vector3(4.0+.19*progress, .96-.17*release, 1.85))


func _build_water() -> void:
	_surface_bytes.resize(WIDTH*DEPTH*4)
	_surface_bytes.fill(0)
	_prior_heights.resize(WIDTH*DEPTH)
	_surface = ImageTexture.create_from_image(Image.create_from_data(WIDTH, DEPTH, false, Image.FORMAT_RGBA8, _surface_bytes))
	_water.shader = WATER_SHADER
	_water.set_shader_parameter("height_field", _surface)
	var plane := PlaneMesh.new()
	plane.size = Vector2(8., 4.)
	plane.subdivide_width = WIDTH*2-1
	plane.subdivide_depth = DEPTH*2-1
	var node := MeshInstance3D.new()
	node.mesh = plane
	node.position = Vector3(4., 0., 2.)
	node.custom_aabb = AABB(Vector3(-4., -.08, -2.), Vector3(8., 2.2, 4.))
	node.material_override = _water
	node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(node)
	var edges := Art.new()
	for i in WIDTH*2:
		var a := Vector3(-4.+i*.125,0.,2.)
		var b := a+Vector3.RIGHT*.125
		edges._face(a,b,b+Vector3.UP,a+Vector3.UP,Color.WHITE)
	for end in [-4.,4.]:
		for i in DEPTH*2:
			var a := Vector3(end,0.,-2.+i*.125)
			var b := a+Vector3.BACK*.125
			edges._face(a,b,b+Vector3.UP,a+Vector3.UP,Color.WHITE)
	_water_edges = _water.duplicate()
	_water_edges.set_shader_parameter("cut_face", true)
	var section := _batch(edges, _water_edges)
	section.position = node.position
	section.custom_aabb = node.custom_aabb
	section.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF


func _batch(art: Art, material: Material = _stone) -> MeshInstance3D:
	var instance := MeshInstance3D.new()
	instance.mesh = art.finish()
	instance.material_override = material
	add_child(instance)
	return instance


func _build_room() -> void:
	var world := WorldEnvironment.new()
	var env := Environment.new()
	env.background_mode = Environment.BG_COLOR
	env.background_color = Color("111725")
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.ambient_light_color = Color("c3d6fc")
	env.ambient_light_energy = .54
	env.tonemap_mode = Environment.TONE_MAPPER_FILMIC
	world.environment = env
	add_child(world)
	var key := DirectionalLight3D.new()
	key.rotation_degrees = Vector3(-50., -34., -8.)
	key.light_color = Color("d5e0ff")
	key.light_energy = .90
	key.shadow_enabled = true
	key.directional_shadow_mode = DirectionalLight3D.SHADOW_ORTHOGONAL
	key.directional_shadow_max_distance = 21.
	add_child(key)

	var stone := Art.new()
	stone.box(Vector3(4., -.53, 1.45), Vector3(17., .95, 10.40), SLATE.darkened(.22))
	# Saturated stone joints are visible through the shallow sheet.
	for z in 8:
		for x in 16:
			var center := Vector3((x+.5)*.5, -.077, (z+.5)*.5)
			stone.box(center, Vector3(.488, .148, .486), STONE.lerp(SLATE, _rng.randf_range(.27,.83)))
			if (x*7+z*3)%11 == 2:
				stone.box(center+Vector3(.09,.0741,-.078), Vector3(.32,.002,.023), SLATE, Basis(Vector3.UP, .45))
	# The rear gallery has dressed blocks below blasted, layered shale.
	stone.box(Vector3(4., .57, -.94), Vector3(14., 1.46, 1.84), SLATE)
	for row in 4:
		for i in 19:
			var p := Vector3((i-3-0.5*(row%2))*.64, row*.324+.16, -.14)
			stone.box(p, Vector3(.624, .312, .26), STONE.lightened(_rng.randf_range(-.05,.14)), Basis(Vector3.BACK, _rng.randf_range(-.029,.029)))
	for row in 6:
		for i in 17:
			var x := (i-3)*.84+(row%2)*.34
			var opening := x > 6.28 and x < 8.19 and row < 3
			if opening:
				continue
			var p := Vector3(x, 1.28+row*.76, -2.80-row*.17+_rng.randf_range(-.2,.15))
			_rock(stone, p, Vector3(_rng.randf_range(.62,1.08),_rng.randf_range(.47,.67),.77), SLATE.lerp(STONE,_rng.randf_range(.15,.83)))
	for i in 43:
		var x := _rng.randf_range(-3.2,11.3)
		var z := _rng.randf_range(-2.44,-1.7)
		var r := _rng.randf_range(.08,.27)
		_rock(stone, Vector3(x,1.31,z), Vector3(r*1.5,r,r), STONE.darkened(_rng.randf_range(.02,.23)))
	# Low scree and a channel lip follow the foreground below the sight line.
	for i in 48:
		var x := _rng.randf_range(-3.,11.)
		var z := _rng.randf_range(4.23,6.75)
		var size := _rng.randf_range(.07,.31)
		_rock(stone, Vector3(x,-.20,z), Vector3(size*1.68,size,size*.84), STONE.darkened(_rng.randf_range(.08,.29)))
	for i in 21:
		stone.box(Vector3((i-2)*.49,-.13,4.14), Vector3(.474,.24,.31), SLATE.lightened(_rng.randf_range(.04,.19)))
	# Grates mark the fixed-head boundaries and keep the loose timber inside.
	for bank in [-1,1]:
		var edge: float = 4.+bank*4.
		for i in 12:
			var p := Vector3(edge+bank*.26,.08,i*.365)
			stone.box(p,Vector3(.51,.43,.36),SLATE.lightened(.025*(i%3)))
			_rock(stone,p+Vector3(bank*.83,0,0),Vector3(.75,.35,.53),STONE.darkened(.22))
			if i%2==0:
				_rock(stone,p+Vector3(bank*1.72,.24,0),Vector3(.81,.8,.67),SLATE)
		for y in [.16,.78]:
			stone.box(Vector3(edge+bank*.05,y,2.),Vector3(.16,.12,4.14),TAR)
		for i in 17:
			var p := Vector3(edge+bank*.03,.5,i*.25)
			stone.box(p,Vector3(.066,.69,.048),IRON)
			if i%4==0:
				stone.box(p+Vector3.UP*.31,Vector3(.127,.12,.12),BRASS)
	_batch(stone)

	var art := Art.new()
	_rail_gallery(art)
	for x in [-.48, 4.67, 8.88]:
		_gallery_post(art, float(x))
	for z in [-.16,4.16]:
		# Weathered corbels sit beneath the ends of the deck.
		var p := Vector3(3.50, 1.69, z)
		art.box(p, Vector3(1.43,.115,.25), IRON)
		art.box(p-Vector3.UP*.13, Vector3(1.35,.15,.25), GRAIN.darkened(.22))
		for x in [3.04,3.98]:
			art.spar(Vector3(x,1.59,z),Vector3(x,.41,z+(-.17 if z<0. else .17)),.15,TAR)
			art.box(Vector3(x,1.708,z+.135),Vector3(.101,.071,.025),BRASS.darkened(.28))
	_crate(art, Vector3(.39,1.56,-1.75), .53, -.16)
	_crate(art, Vector3(.97,1.53,-1.85), .43, .14)
	_crate(art, Vector3(8.43,1.65,-1.81), .65, .21)
	_cart(art, Vector3(6.65,1.53,-.90))
	var lanterns := Art.new()
	for point in [Vector3(.3,2.52,-.72), Vector3(4.91,2.63,-.70), Vector3(8.62,2.88,-1.08)]:
		_lantern(art, lanterns, point)
	_batch(art)
	var flame := StandardMaterial3D.new()
	flame.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	flame.albedo_color = Color("ffe5b5")
	flame.emission_enabled = true
	flame.emission = Color("ff9b36")
	flame.emission_energy_multiplier = 1.8
	_batch(lanterns, flame).cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF

	var crystal := Art.new()
	_geode(crystal, Vector3(1.88,1.25,-2.16), 1.47, Color("59ddf6"))
	_geode(crystal, Vector3(-.41,1.31,-2.06), 1.13, Color("7767fc"))
	_geode(crystal, Vector3(5.83,1.38,-2.21), 1.01, Color("a984ff"))
	_geode(crystal, Vector3(9.23,1.3,-1.62), 1.25, Color("53e5e0"))
	_geode(crystal, Vector3(7.46,2.91,-2.26), .81, Color("58cff5"))
	_geode(crystal, Vector3(-.35,-.18,4.92), .53, Color("5ab9e2"))
	var mineral := ShaderMaterial.new()
	mineral.shader = preload("res://mine/geode.gdshader")
	_batch(crystal, mineral).cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_light(Vector3(1.94,2.06,-1.92),Color("56d9ff"),4.4,2.25)

	# The lip exposes a fresh, low cut near the front when the bypass opens.
	var uncut := Art.new()
	for i in 7:
		var x := 3.19+i*.29
		_rock(uncut, Vector3(x, .05, 4.17), Vector3(.23,.18,.26), STONE.lightened(.13))
	_cut = _batch(uncut)


func _rock(art: Art, center: Vector3, size: Vector3, color: Color) -> void:
	var shoulder := PackedVector3Array()
	var crown := PackedVector3Array()
	var base := PackedVector3Array()
	var yaw := _rng.randf_range(0., TAU)
	for j in 6:
		var t := yaw+j*TAU/6.+_rng.randf_range(-.11,.11)
		var q := Vector3(cos(t), 0., sin(t))*size*_rng.randf_range(.79,1.16)
		shoulder.append(center+q+Vector3.UP*size.y*_rng.randf_range(-.26,.33))
		crown.append(center+q*.62+Vector3(.08*size.x,size.y,-.11*size.z))
		base.append(center+q*.79-Vector3.UP*size.y*.68)
	var peak := center+Vector3(.07*size.x,size.y*1.12,-.19*size.z)
	for j in 6:
		var k := (j+1)%6
		var tone := color.lightened(_rng.randf_range(-.08,.12))
		art._face(base[j],shoulder[j],shoulder[k],base[k],tone.darkened(.18))
		art._face(shoulder[j],crown[j],crown[k],shoulder[k],tone)
		art._triangle(crown[j],peak,crown[k],tone.lightened(.10))


func _rail_gallery(art: Art) -> void:
	var floor_y := 1.32
	var middle := -.88
	for i in 31:
		var x := -.93+.34*i
		art.box(Vector3(x,floor_y+.057,middle),Vector3(.165,.113,1.24),WOOD.lightened(_rng.randf_range(-.05,.14)),Basis(Vector3.UP,_rng.randf_range(-.05,.05)))
		for side in [-1,1]:
			art.box(Vector3(x+.067,floor_y+.128,middle+side*.44),Vector3(.069,.048,.12),IRON)
	for side in [-1,1]:
		var z := middle+float(side)*.42
		for i in 4:
			var x := -1.02+i*2.7
			art.box(Vector3(x+1.336,floor_y+.16,z),Vector3(2.672,.093,.083),IRON)
			art.box(Vector3(x+1.336,floor_y+.212,z),Vector3(2.672,.032,.069),STEEL.darkened(.17))
	for i in 27:
		art.box(Vector3(-.79+i*.399,1.343,-.12),Vector3(.387,.066,.247),GRAIN.darkened(_rng.randf_range(.21,.49)))


func _gallery_post(art: Art, x: float) -> void:
	var p := Vector3(x,1.32,-1.70)
	art.box(p+Vector3.UP*1.53,Vector3(.27,3.06,.32),WOOD)
	art.box(p+Vector3(.018,1.54,.166),Vector3(.023,2.65,.011),GRAIN)
	art.box(p+Vector3(.083,1.40,.166),Vector3(.016,2.46,.008),TAR)
	art.box(p+Vector3.UP*2.98,Vector3(1.60,.29,.43),TAR)
	for y in [.18,1.85,2.74]:
		art.box(p+Vector3.UP*y,Vector3(.30,.12,.36),IRON)
		art.box(p+Vector3(.076,y,.195),Vector3(.056,.056,.03),BRASS)
	art.spar(p+Vector3(0.,2.21,0.),p+Vector3(.75,2.92,0.),.13,GRAIN.darkened(.21))


func _crate(art: Art, p: Vector3, size: float, yaw: float) -> void:
	var b := Basis(Vector3.UP,yaw)
	for i in 4:
		art.box(p+b.y*(i-1.5)*size*.25,Vector3(size,size*.241,size),WOOD.lightened(i*.032),b)
	for x in [-.43,.43]:
		art.box(p+b.x*size*x+b.z*size*.51,Vector3(size*.11,size*1.04,size*.075),GRAIN,b)
	art.spar(p+b*Vector3(-.41,-.43,.55)*size,p+b*Vector3(.41,.43,.55)*size,size*.10,GRAIN.darkened(.12))


func _cart(art: Art, p: Vector3) -> void:
	for x in [-.41,.41]:
		for z in [-.42,.42]:
			var wheel := p+Vector3(x,.17,z)
			for part in 9:
				var a := TAU*part/9.
				var b := a+TAU/9.
				var u := Vector3(cos(a),sin(a),0.)*.17
				var v := Vector3(cos(b),sin(b),0.)*.17
				art._triangle(wheel+Vector3.BACK*.06,wheel+u+Vector3.BACK*.06,wheel+v+Vector3.BACK*.06,STEEL.darkened(.46))
				art._face(wheel+u-Vector3.BACK*.06,wheel+v-Vector3.BACK*.06,wheel+v+Vector3.BACK*.06,wheel+u+Vector3.BACK*.06,IRON)
			art.box(wheel+Vector3.BACK*.083,Vector3(.075,.075,.05),BRASS.darkened(.29))
	art.box(p+Vector3.UP*.36,Vector3(1.20,.17,.75),IRON)
	for side in [-1,1]:
		art.box(p+Vector3(0.,.61,side*.431),Vector3(1.33,.46,.085),WOOD,Basis(Vector3.RIGHT,side*.24))
		art.box(p+Vector3(side*.637,.61,0.),Vector3(.08,.46,.81),TAR,Basis(Vector3.BACK,-side*.19))
		art.box(p+Vector3(0.,.849,side*.485),Vector3(1.49,.077,.106),STEEL.darkened(.34))
		art.box(p+Vector3(side*.689,.849,0.),Vector3(.10,.077,.97),STEEL.darkened(.34))
		for x in [-.51,0.,.51]:
			art.box(p+Vector3(x,.62,side*.472),Vector3(.06,.45,.028),IRON,Basis(Vector3.RIGHT,side*.24))


func _lantern(art: Art, glass: Art, p: Vector3) -> void:
	art.spar(p+Vector3(0.,.17,0.),p+Vector3(0.,.58,0.),.047,IRON)
	art.spar(p+Vector3(0.,.58,0.),p+Vector3(0.,.58,-.91),.067,TAR)
	for y in [-.145,.145]:
		art.box(p+Vector3.UP*y,Vector3(.25,.047,.25),IRON)
		art.box(p+Vector3.UP*(y*.88),Vector3(.265,.028,.265),BRASS)
	for x in [-.109,.109]:
		for z in [-.109,.109]:
			art.box(p+Vector3(x,0.,z),Vector3(.025,.281,.025),IRON)
	glass.box(p,Vector3(.194,.247,.194),Color.WHITE)
	_light(p,Color("ffac62"),4.55,3.40)


func _light(p: Vector3, color: Color, radius: float, energy: float) -> void:
	var light := OmniLight3D.new()
	light.position = p
	light.light_color = color
	light.light_energy = energy
	light.omni_range = radius
	light.omni_attenuation = 1.27
	add_child(light)
	var quad := QuadMesh.new()
	quad.size = Vector2.ONE*radius*.58
	var aura := ShaderMaterial.new()
	aura.shader = preload("res://mine/halo.gdshader")
	aura.set_shader_parameter("tint",color)
	quad.material = aura
	var glow := MeshInstance3D.new()
	glow.mesh = quad
	glow.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	light.add_child(glow)


func _geode(art: Art, root: Vector3, scale_m: float, color: Color) -> void:
	for i in 7:
		var theta := i*2.4
		var lean := Vector3(sin(theta),0.,cos(theta))
		var height := scale_m*(1. if i == 0 else _rng.randf_range(.24,.74))
		var axis := (Vector3.UP+lean*(_rng.randf_range(.11,.23) if i == 0 else _rng.randf_range(.48,1.04))).normalized()
		var p := root+lean*(0. if i == 0 else scale_m*.19)-Vector3.UP*.085
		var x := axis.cross(Vector3.RIGHT).normalized()
		var z := axis.cross(x)
		var r := height*_rng.randf_range(.105,.185)
		var shoulder := p+axis*height*.76
		var point := p+axis*height+x*r*.23
		for j in 6:
			var a := TAU*j/6.
			var b := TAU*(j+1)/6.
			var u := (x*cos(a)+z*sin(a))*r
			var v := (x*cos(b)+z*sin(b))*r
			var tint := color.lerp(Color.WHITE,_rng.randf_range(.02,.24))
			art._surface.set_uv(Vector2(.06+.13*(j%3),0.))
			art._face(p+u,p+v,shoulder+v*.85,shoulder+u*.85,tint.darkened(.08*(j%3)))
			art._surface.set_uv(Vector2(.86,0.))
			art._triangle(shoulder+u*.85,shoulder+v*.85,point,tint)
