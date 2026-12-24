extends Node3D
## Static details are batched by gallery. Only the trolley and lamp rig move.
const Plan = preload("res://mine/layout.gd")
const Art = preload("res://tools/town_art.gd")
const UP := Vector3.UP
const WOOD := Color("75452e")
const END_GRAIN := Color("bb8051")
const TAR := Color("382424")
const IRON := Color("323342")
const STEEL := Color("9999a4")
const BRASS := Color("e9ab4e")
const RUST := Color("aa4b29")
const TRACK := Color("86604b")
const JADE := Color("21ebe0")
const ICE := Color("55bcff")
const VIOLET := Color("b072ff")
const GAUGE := .61
var plan: Plan
var rng := RandomNumberGenerator.new()
var paint := StandardMaterial3D.new()
var gem := ShaderMaterial.new()
var flame := StandardMaterial3D.new()
var water := ShaderMaterial.new()
var lamps: Array[OmniLight3D] = []
var powers: Array[float] = []
var trolley: Node3D
var pendant: Node3D
var rail_length := 0.
var carts := 0
var crystals := 0
var supports := 0


func _batch(art: Art, parent: Node3D = self, mat: Material = paint) -> MeshInstance3D:
	var node := MeshInstance3D.new()
	node.mesh = art.finish()
	node.material_override = mat
	parent.add_child(node)
	return node


func _solid(at: Transform3D, size: Vector3, parent: Node3D = self) -> void:
	var body := StaticBody3D.new()
	body.transform = at
	var shape := CollisionShape3D.new()
	var box := BoxShape3D.new()
	box.size = size
	shape.shape = box
	body.add_child(shape)
	parent.add_child(body)


func _light(parent: Node3D, point: Vector3, tint: Color, reach: float, power: float) -> void:
	var lamp := OmniLight3D.new()
	lamp.light_color = tint
	lamp.position = point
	lamp.omni_range = reach
	lamp.omni_attenuation = 1.15
	lamp.light_energy = power
	parent.add_child(lamp)
	lamps.append(lamp)
	powers.append(power)
	var aura := MeshInstance3D.new()
	var sprite := QuadMesh.new()
	sprite.size = Vector2.ONE*(reach*.51)
	var glow := ShaderMaterial.new()
	glow.shader = preload("res://mine/halo.gdshader")
	glow.set_shader_parameter("tint",tint)
	sprite.material = glow
	aura.mesh = sprite
	aura.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	lamp.add_child(aura)


func _lantern(parent: Node3D, p: Vector3, reach := 7.) -> void:
	var frame := Art.new()
	for dy in [-.225,.225]:
		frame.box(p+UP*dy,Vector3(.34,.08,.34),IRON)
	for x in [-.13,.13]:
		for z in [-.13,.13]:
			frame.box(p+Vector3(x,0,z),Vector3(.03,.45,.03),BRASS)
	frame.spar(p+UP*.25,p+UP*.36,.075,IRON)
	_batch(frame,parent)
	var glass := Art.new()
	glass.box(p,Vector3(.244,.39,.244),Color.WHITE)
	_batch(glass,parent,flame).cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_light(parent,p,Color("ff993f"),reach,5.5)


func _ring(art: Art, p: Vector3, axis: Vector3, radius: float, width: float, tint: Color) -> void:
	var side := axis.cross(UP if absf(axis.y)<.9 else Vector3.RIGHT).normalized()
	var along := axis.cross(side)
	var inset := axis*width*.5
	for i in 12:
		var theta := TAU*i/12.
		var a := p+(side*cos(theta)+along*sin(theta))*radius
		var b := p+(side*cos(theta+TAU/12.)+along*sin(theta+TAU/12.))*radius
		art._face(a-inset,b-inset,b+inset,a+inset,tint)
		art._triangle(p+inset,a+inset,b+inset,tint.lightened(.09))
		art._triangle(p-inset,b-inset,a-inset,tint)


func _frame(art: Art, pose: Transform3D, k: int) -> void:
	supports += 1
	var b := Basis(UP,atan2(-pose.basis.x.z,pose.basis.x.x))
	var p := pose.origin
	for side in [-1,1]:
		var post: Vector3 = p+b.x*side*2.08
		art.box(post+UP*1.93,Vector3(.31,4.32,.37),WOOD.lightened(.025*(k%4)),b)
		art.spar(post+UP*2.62,p+b.x*side*1.18+UP*3.86,.24,END_GRAIN.darkened(.29))
		art.box(post+UP*.23,Vector3(.47,.52,.52),IRON,b)
		for y in [.52,2.95,3.54]:
			art.box(post+UP*y,Vector3(.35,.115,.40),IRON,b)
			for signum in [-1,1]:
				art.box(post+UP*y+b.z*.21*signum,Vector3.ONE*.083,STEEL,b)
		_solid(Transform3D(b,post+UP*1.95),Vector3(.31,4.1,.37))
	art.box(p+UP*3.98,Vector3(5.65,.38,.48),WOOD,b)
	for j in [-1,1]:
		art.box(p+UP*3.98+b.x*j*2.35,Vector3(.19,.42,.52),IRON,b)
		art.spar(p+UP*4.12+b.x*j*2.1,p+UP*4.84+b.x*j*1.12,.19,TRACK)
	if k%3==0:
		art.spar(p+b.x*1.56+UP*3.85,p+b.x*1.56+UP*3.19,.043,IRON)
		_lantern(self,p+b.x*1.56+UP*2.85)


# These two runs bridge an older cavern in the fjord terrain.
func _trestle(art: Art, curve: Curve3D, s: float, step: float) -> void:
	var pose := Plan.frame(curve,s+step*.5)
	var b := pose.basis
	var p := pose.origin
	_solid(Transform3D(b,p-b.y*.13),Vector3(3.86,.28,step+.1))
	for sign_x in [-1,1]:
		var sill: Vector3 = p+b.x*sign_x*1.35-b.y*.3
		art.box(sill,Vector3(.32,.33,step+.1),TAR,b)
		if fmod(s,step*4.)<step*.95:
			art.box(sill-UP*2.6,Vector3(.35,5.4,.35),WOOD)
	for sign_z in [-1,1]:
		art.box(p+b.z*sign_z*step*.25-b.y*.073,Vector3(3.95,.18,step*.49),
			WOOD.lightened(.05 if sign_z==1 else .12),b)


func _track(id: String) -> void:
	var curve: Curve3D = plan.paths[id]
	var length := curve.get_baked_length()
	var art := Art.new()
	var broken := id=="ore" or id=="rise"
	var sleepers := ceili(length/.78)
	var frames := 0
	var last := Vector3.ZERO
	for i in sleepers:
		var s := length*i/sleepers
		var pose := Plan.frame(curve,s)
		var b := pose.basis
		var p := pose.origin
		if (id=="rise" and s<25.) or (id=="ore" and s<8.):
			_trestle(art,curve,s,length/sleepers)
		var gap := broken and s>length-7. and s<length-3.
		var junction := (id in ["west","ore","cellar","link"] and s<3.) or (id=="link" and s>length-3.)
		if not junction and (not gap or i%3==0):
			var tilt := rng.randf_range(-.5,.5) if gap else rng.randf_range(-.04,.04)
			art.box(p+b.y*.095,Vector3(rng.randf_range(1.86,2.16),.15,.24),
				WOOD.lightened(rng.randf_range(0.,.20)),b*Basis(UP,tilt))
			for side in [-1,1]:
				art.box(p+b.x*side*.73+b.y*.18,Vector3(.14,.08,.14),IRON,b)
		if not gap:
			var next := Plan.frame(curve,length*(i+1)/sleepers)
			for side in [-1,1]:
				var offset := Vector3(GAUGE*side,.235 if not junction else .246,0)
				var a: Vector3 = pose*offset
				var c: Vector3 = next*offset
				art.spar(a,c,.112,IRON)
				art.spar(a+UP*.048,c+UP*.048,.085,STEEL)
			rail_length += length/sleepers
		if i%6==2 and s>2. and s<length-1.6 and not junction:
			var bay := false
			for knot in [Plan.FORK,Plan.JOIN,Plan.VEIN,Plan.PIER,Plan.SIDING,Plan.STORE]:
				if p.distance_to(knot)<4.4:
					bay = true
			if not bay:
				_frame(art,pose,frames)
				var hook: Vector3 = p-b.x*1.8+UP*3.48
				if last!=Vector3.ZERO and last.distance_to(hook)<10.:
					var centre := last.lerp(hook,.5)-UP*.39
					art.spar(last,centre,.048,TAR)
					art.spar(centre,hook,.048,TAR)
				last = hook
				frames += 1
		for j in 3:
			var r := rng.randf_range(.075,.32)
			var at := p+b.x*(1 if j%2 else -1)*rng.randf_range(1.28,2.65)
			art.box(at+UP*.035,Vector3(r*1.6,r,r*1.14),
				Color("5a5360").lightened(rng.randf_range(0.,.21)),Basis.from_euler(Vector3(.29,i+j,.25)))
	_batch(art)


func _cart(pose: Transform3D, loaded: bool, moving := false) -> Node3D:
	var cart := AnimatableBody3D.new()
	cart.sync_to_physics = false
	cart.transform = pose
	add_child(cart)
	var a := Art.new()
	a.box(UP*.80,Vector3(1.34,.19,1.88),IRON)
	for z in [-.64,.64]:
		_ring(a,Vector3(0,.52,z),Vector3.RIGHT,.09,1.65,STEEL)
		for side in [-1,1]:
			var wheel := Vector3(side*GAUGE,.52,z)
			_ring(a,wheel,Vector3.RIGHT,.235,.145,IRON)
			_ring(a,wheel+Vector3.RIGHT*.08*side,Vector3.RIGHT,.122,.05,RUST)
	for side in [-1,1]:
		for j in 4:
			var y := .965+j*.205
			a.box(Vector3(side*(.62+j*.04),y,0),Vector3(.095,.197,1.94),
				WOOD.lightened(.065*j),Basis(Vector3.BACK,-side*.19))
			a.box(Vector3(0,y,.92*side),Vector3(1.24+.08*j,.195,.10),RUST.darkened(.06*j))
		for z in [-.81,.81]:
			a.box(Vector3(side*.74,1.265,z),Vector3(.098,.93,.12),IRON,Basis(Vector3.BACK,-side*.19))
			for dy in [-.25,.25]:
				a.box(Vector3(side*(.795+dy*.19),1.265+dy,z),Vector3.ONE*.065,BRASS)
		a.box(Vector3(side*.76,1.69,0),Vector3(.145,.107,2.04),IRON)
		a.box(Vector3(0,1.69,side*.95),Vector3(1.6,.107,.14),IRON)
		a.box(Vector3(0,.79,side*1.08),Vector3(.34,.17,.24),STEEL)
	if loaded:
		a.box(UP*1.5,Vector3(1.30,.17,1.65),TAR)
		for i in 36:
			a.box(Vector3(rng.randf_range(-.52,.52),rng.randf_range(1.52,1.75),rng.randf_range(-.68,.68)),
				Vector3.ONE*rng.randf_range(.20,.39),Color("373442") if i%4 else Color("49b5b4"),
				Basis.from_euler(Vector3(i*.4,i*.87,i*.68)))
	_batch(a,cart)
	var collider := CollisionShape3D.new()
	var box := BoxShape3D.new()
	box.size = Vector3(1.45,1.42,1.94)
	collider.shape = box
	collider.position = UP*1.04
	cart.add_child(collider)
	if moving:
		_lantern(cart,Vector3(-.69,2.,-.75),6.2)
	carts += 1
	return cart


func _geode(root: Vector3, size: float, color: Color, axis := UP) -> void:
	var a := Art.new()
	if axis==UP:
		_solid(Transform3D(Basis.IDENTITY,root+UP*size*.35),Vector3(.24,.70,.24)*size)
	for i in 9:
		var theta := i*2.4
		var h := size*(1. if i==0 else rng.randf_range(.27,.78))
		var r := h*rng.randf_range(.10,.18)
		var lean := Vector3(sin(theta),0,cos(theta))
		var v := (axis+lean*(.14 if i==0 else rng.randf_range(.28,.92))).normalized()
		var p := root+lean*(0. if i==0 else size*.17)-axis*.28
		var x := v.cross(Vector3.RIGHT if absf(v.x)<.8 else UP).normalized()
		var z := v.cross(x)
		var point := p+v*h+x*r*.23
		for j in 6:
			var u := TAU*j/6.
			var w := TAU*(j+1)/6.
			var q := (x*cos(u)+z*sin(u))*r
			var b := (x*cos(w)+z*sin(w))*r
			var tint := color.lerp(Color.WHITE,rng.randf_range(0.,.26))
			var shoulder := p+v*h*.76
			a._surface.set_uv(Vector2(.06+.13*(j%3),0))
			a._face(p+q,p+b,shoulder+b*.86,shoulder+q*.86,tint.darkened(.08*(j%3)))
			a._surface.set_uv(Vector2(.86,0))
			a._triangle(shoulder+q*.86,shoulder+b*.86,point,tint)
		crystals += 1
	_batch(a,self,gem).cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_light(self,root+axis*size*.53,color,clampf(size*2.7,4.2,12.),minf(size*1.6,6.))


func _supplies(centre: Vector3) -> void:
	var a := Art.new()
	for j in 3:
		var p := centre+Vector3(0,.52+(1.04 if j==2 else 0.),(j-.5)*1.1 if j<2 else .22)
		a.box(p,Vector3.ONE,WOOD)
		for s in [-1,1]:
			a.box(p+UP*s*.42,Vector3(1.05,.11,1.05),END_GRAIN)
			a.spar(p+Vector3(s*.514,-.42,-.42),p+Vector3(s*.514,.42,.42),.095,TRACK)
			a.spar(p+Vector3(-.42,-.42,s*.514),p+Vector3(.42,.42,s*.514),.095,TRACK)
	var barrel := centre+Vector3(1.1,.64,.65)
	_ring(a,barrel,UP,.45,1.26,WOOD)
	for h in [-.48,0.,.48]:
		_ring(a,barrel+UP*h,UP,.47,.105,IRON)
	var axe := centre+Vector3(.8,1.25,-.68)
	a.spar(axe,axe+Vector3(.55,-1.23,.19),.084,END_GRAIN)
	a.spar(axe+Vector3(0,-.1,-.38),axe+Vector3(0,.05,.38),.108,STEEL)
	_batch(a)
	_solid(Transform3D(Basis.IDENTITY,centre+UP*.75),Vector3(1,1.5,2.14))


func _portal() -> void:
	var a := Art.new()
	# A lower gangway connects the mine to the foot of the castle stairs.
	for segment in [[Vector3(-32.,5.8,-50.5),Vector3(10.,.38,6.)],
			[Vector3(-28.,5.8,-64.5),Vector3(2.6,.38,22.)],
			[Vector3(-29.35,5.8,-76.25),Vector3(3.1,.38,1.5)]]:
		a.box(segment[0],segment[1],WOOD)
		_solid(Transform3D(Basis.IDENTITY,segment[0]),segment[1])
	for i in 10:
		var post := Vector3(-26.88,6.,-76.15+i*3.)
		a.box(post-UP*3.,Vector3(.32,8.35,.32),TAR)
		a.box(post+UP*1.17,Vector3(.36,.14,.36),BRASS)
		if i<9:
			a.spar(post+UP*.88,post+UP*.88+Vector3.BACK*3.,.14,END_GRAIN)
		if i%4==0:
			_lantern(self,post+UP*1.58,5.)
	for i in 44:
		a.box(Vector3(-28,6,-75.25+i*.50),Vector3(2.58,.052,.485),TRACK.lightened((i%3)*.035))
	for k in 6:
		var x := -34.-k*2.7
		var floor_y := 6.
		for side in [-1,1]:
			for j in 7:
				a.box(Vector3(x,floor_y+.304+j*.602,-50.5+side*2.67),
					Vector3(1.06,.582,.77),Color("736466").lightened(.05*((k+j)%4)))
		for j in 11:
			var u := PI*j/10.
			a.box(Vector3(x,floor_y+2.42+sin(u)*2.45,-50.5+cos(u)*2.45),
				Vector3(1.14,.78,.62),Color("9d8670").darkened((j%3)*.07),Basis(Vector3.RIGHT,-u))
		if k%2==0:
			_lantern(self,Vector3(x+.26,floor_y+2.03,-48.47),7.4)
	a.box(Vector3(-33.38,10.36,-50.5),Vector3(.32,.89,4.23),TAR)
	_batch(a)
	_sign("NORTH KEEP    /    MINE  04",Vector3(-33.20,10.37,-50.5),Vector3.RIGHT,.0042)


func _sign(text: String, p: Vector3, normal: Vector3, scale_m: float) -> Label3D:
	var label := Label3D.new()
	label.text = text
	label.font_size = 66
	label.outline_size = 4
	label.pixel_size = scale_m
	label.modulate = Color("ffdfa2")
	label.position = p
	label.rotation.y = atan2(normal.x,normal.z)
	add_child(label)
	return label


func _junction() -> void:
	var art := Art.new()
	var p := Plan.FORK+Vector3(-3.75,0,0)
	art.box(p+UP*1.29,Vector3(.22,2.73,.26),WOOD)
	for i in 2:
		var sign_at := p+UP*(1.69+i*.54)
		art.box(sign_at,Vector3(.21,.5,2.94),TAR)
		_sign(["<   UPPER VEIN"," SHAFT   7   >"][i],sign_at+Vector3.RIGHT*.116,Vector3.RIGHT,.0049)
	var lever := Plan.FORK+Vector3(.75,.13,-1.47)
	art.box(lever,Vector3(.87,.33,.32),IRON)
	art.spar(lever,lever+Vector3(.42,1.,0),.081,STEEL)
	_ring(art,lever+Vector3(.42,1.,0),Vector3.BACK,.145,.2,RUST)
	_batch(art)
	_lantern(self,p+Vector3(.07,2.94,0))


func _winch() -> void:
	var a := Art.new()
	var dock := Vector3(-94,2.,-79.6)
	for i in 17:
		a.box(dock+Vector3(0,-.09,3.98-i*.497),Vector3(3.6,.18,.486),TRACK.lightened((i%3)*.06))
	_solid(Transform3D(Basis.IDENTITY,dock-UP*.1),Vector3(3.6,.2,8.48))
	for side in [-1,1]:
		var root := dock+Vector3(side*1.54,0,-1.)
		a.box(root+UP*.64,Vector3(.37,8.14,.4),WOOD)
		a.spar(root+UP*3.86,root+Vector3(0,0,2.5),.26,END_GRAIN)
		for dz in [-2.46,1.44,4.46]:
			a.box(root+Vector3(0,-1.1,dz),Vector3(.24,4.6,.23),TAR)
		a.spar(root+Vector3(0,1.15,1.44),root+Vector3(0,1.15,4.46),.12,WOOD)
		_solid(Transform3D(Basis.IDENTITY,root+UP*2.),Vector3(.37,4.,.4))
	a.box(dock+Vector3(0,4.65,-1),Vector3(4.5,.4,.55),WOOD)
	var drum := dock+Vector3(0,3.66,-1.)
	_ring(a,drum,Vector3.RIGHT,.52,2.8,IRON)
	for i in 13:
		_ring(a,drum+Vector3.RIGHT*(i-6)*.12,Vector3.RIGHT,.55,.09,TRACK)
	for side in [-1,1]:
		_ring(a,drum+Vector3.RIGHT*side*1.05,Vector3.RIGHT,.73,.11,BRASS)
		a.spar(drum+Vector3(.60*side,0,-.54),dock+Vector3(side*.60,.23,-1.54),.048,IRON)
	var cage := dock+Vector3(0,.13,-1.54)
	a.box(cage,Vector3(1.74,.19,1.52),IRON)
	for side in [-1,1]:
		for z in [-.71,.71]:
			a.box(cage+Vector3(.8*side,1.,z),Vector3(.076,2,.07),STEEL)
	a.box(cage+UP*2.,Vector3(1.8,.14,1.52),IRON)
	_batch(a)
	_lantern(self,dock+Vector3(1.43,2.83,-.55),8.)
	# An upper balcony looks down from the crossing, 10 m above the dock.
	var deck := Art.new()
	var centre := Vector3(-100.,12.,-78.)
	for i in 13:
		deck.box(centre+Vector3(0,-.09,3.-i*.5),Vector3(4.6,.2,.485),WOOD.lightened(.034*(i%4)))
	for x in [-2.,0.,2.]:
		deck.box(centre+Vector3(x,.52,-3.),Vector3(.17,1.2,.17),TAR)
	deck.box(centre+Vector3(0,1.,-3.),Vector3(4.42,.15,.18),END_GRAIN)
	_batch(deck)
	_solid(Transform3D(Basis.IDENTITY,centre-UP*.12),Vector3(4.6,.2,6.43))
	_solid(Transform3D(Basis.IDENTITY,centre+Vector3(0,.55,-3.)),Vector3(4.4,1.1,.16))


func _lake() -> void:
	var pool := MeshInstance3D.new()
	var plane := PlaneMesh.new()
	plane.size = Vector2(40,18)
	plane.subdivide_width = 48
	plane.subdivide_depth = 24
	water.shader = preload("res://mine/water.gdshader")
	plane.material = water
	pool.mesh = plane
	pool.position = Vector3(-100,1.22,-85.)
	pool.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(pool)
	# The reservoir has a walkable shelf just below the water.
	_solid(Transform3D(Basis.IDENTITY,Vector3(-100,.69,-85)),Vector3(40,.32,18))
	_winch()


func build(layout: Plan) -> void:
	plan = layout
	rng.seed = 73191
	paint.vertex_color_use_as_albedo = true
	paint.vertex_color_is_srgb = true
	paint.roughness = .79
	gem.shader = preload("res://mine/geode.gdshader")
	flame.emission_enabled = true
	flame.emission = Color("ff9c31")
	flame.emission_energy_multiplier = 6.
	flame.albedo_color = Color("f6c87d")
	for id in plan.paths:
		_track(id)
	# The old gallery leaves an open fissure just past the broken rails.
	var bridge := Curve3D.new()
	bridge.add_point(Vector3(-109,8,-47))
	bridge.add_point(Plan.STOPE+Vector3.RIGHT*3.)
	var deck := Art.new()
	for i in 12:
		_trestle(deck,bridge,bridge.get_baked_length()*i/12.,bridge.get_baked_length()/12.)
	_frame(deck,Plan.frame(bridge,4.),0)
	_batch(deck)
	_portal()
	_junction()
	_lake()
	_supplies(Vector3(-52.5,6.12,-51.8))
	_supplies(Vector3(-57.8,6,-67.6))
	_supplies(Vector3(-86.,6,-45.6))
	_supplies(Vector3(-107.,2,-70.5))
	_cart(Plan.frame(plan.paths.landing,10.),true)
	_cart(Plan.frame(plan.paths.ore,9.3),true)
	_cart(Plan.frame(plan.paths.rise,23.5),false)
	_cart(Transform3D(Basis(Vector3.FORWARD,.74),Vector3(-105.,2.3,-70.9)),false)
	trolley = _cart(Plan.frame(plan.paths.deep,4.),false,true)
	pendant = Node3D.new()
	pendant.position = Plan.STORE+Vector3(0,4.47,-1.27)
	add_child(pendant)
	var chain := Art.new()
	chain.spar(Vector3.ZERO,Vector3.DOWN*1.38,.04,IRON)
	_batch(chain,pendant)
	_lantern(pendant,Vector3.DOWN*1.69,8.)
	_geode(Vector3(-54.,6.,-68.8),2.95,Color("ff7838"))
	_geode(Vector3(-60.,7.35,-53.8),2.35,JADE)
	_geode(Vector3(-72.,5.8,-63.9),2.65,ICE)
	_geode(Vector3(-80.,6.,-45.5),3.7,JADE)
	_geode(Vector3(-84.,6.,-52.9),4.7,VIOLET)
	_geode(Vector3(-88.,6.,-45.5),5.35,ICE)
	_geode(Vector3(-84.,13.4,-48.),2.88,JADE,Vector3.DOWN)
	_geode(Vector3(-96.,8.65,-54.),3.,VIOLET)
	_geode(Vector3(-110.,8.,-44.1),4.88,Color("ff822f"))
	_geode(Vector3(-102.,10.,-59.),2.58,ICE)
	_geode(Vector3(-98.,12.,-75.),3.8,JADE)
	_geode(Vector3(-83.9,3.46,-68.),3.16,JADE)
	_geode(Vector3(-90.,2.,-75.),3.,ICE)
	_geode(Vector3(-102.,2.,-70.3),4.2,VIOLET)
	_geode(Vector3(-111.,2.,-74.),4.7,JADE)
	_geode(Vector3(-90.,.83,-88.),7.8,JADE)
	_geode(Vector3(-100.,.85,-90.),8.5,ICE)
	_geode(Vector3(-109.,.82,-88.),6.1,VIOLET)
	_geode(Vector3(-105.,17.9,-86.),6.9,JADE,Vector3.DOWN)


func update(seconds: float, eye: Vector3) -> void:
	pendant.rotation.z = .24*sin(seconds*1.94)
	var progress := .5-.5*cos(.34*seconds)
	trolley.transform = Plan.frame(plan.paths.deep,3.7+progress*13.4)
	water.set_shader_parameter("seconds",seconds)
	for i in lamps.size():
		var lamp := lamps[i]
		var d := lamp.global_position.distance_to(eye)
		lamp.visible = d<23.
		if lamp.visible:
			var flicker := .06*sin(seconds*4.1+i)+.028*sin(seconds*9.3+i*1.7)
			lamp.light_energy = powers[i]*(1.+flicker)*(1.-smoothstep(16.,23.,d))
