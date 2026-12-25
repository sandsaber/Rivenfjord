extends Node3D
## Six reusable outfits. Motion uses the same five clear lanes in every pass.
const Art = preload("res://tools/town_art.gd")
const WALK = preload("res://tools/harbour_walk.gdshader")
const COATS := ["b74428","246465","e2a443","344465","5c8053","8d3e51"]
const HAIR := ["502e25","c48039","33242a","693728","c3b39a","492b23"]
const SKIN := ["f0af79","e4a775","a76646","f1be89","d09467","804e3a"]
const LANES := [28,24,20,16,12]
const MAX_PEOPLE := 100
var material := ShaderMaterial.new()
var batches: Array[MultiMesh] = []
var routes: Array[Vector4] = []
var active := 0


func _model(kind: int, miner := false) -> ArrayMesh:
	var art := Art.new()
	var coat := Color(COATS[kind])
	var hair := Color(HAIR[kind])
	var skin := Color(SKIN[kind])
	var wool := Color("efe1ba")
	var leather := Color("58352b")
	var iron := Color("2a2934")
	var pants := Color("384055") if kind%2 else Color("503e37")
	var accent := Color("f5bd49") if kind%2==0 else Color("c95032")
	art._surface.set_uv(Vector2.ZERO)
	art.box(Vector3(0,1.22,0),Vector3(.44,.55,.31),coat)
	art.box(Vector3(0,.98,0),Vector3(.47,.22,.33),coat.darkened(.13))
	art.box(Vector3(0,1.08,0),Vector3(.48,.085,.35),leather)
	art.box(Vector3(0,1.08,.184),Vector3(.094,.074,.025),Art.GOLD)
	art.box(Vector3(0,1.43,0),Vector3(.46,.13,.35),accent)
	art.box(Vector3(-.085,1.30,.17),Vector3(.082,.20,.034),accent,Basis(Vector3.BACK,-.2))
	art.box(Vector3(0,1.50,0),Vector3(.20,.15,.19),skin)
	if kind%3==0:
		art.box(Vector3(0,1.26,-.235),Vector3(.39,.45,.20),leather)
		art.box(Vector3(0,1.46,-.245),Vector3(.49,.12,.19),wool)
		for s in [-1,1]:
			art.box(Vector3(s*.14,1.26,0),Vector3(.056,.36,.33),leather)
	elif kind%3==1:
		art.box(Vector3(0,1.17,.16),Vector3(.32,.43,.045),wool)
		art.box(Vector3(0,.93,.18),Vector3(.43,.21,.035),wool)
	else:
		art.box(Vector3(0,1.27,.166),Vector3(.06,.56,.035),leather,Basis(Vector3.BACK,.68))
		art.box(Vector3(.19,1.,.165),Vector3(.17,.18,.12),leather)
	for s in [-1,1]:
		var x := float(s)*.112
		art._surface.set_uv(Vector2(1,s))
		art.box(Vector3(x,.755,0),Vector3(.186,.43,.205),pants)
		art._surface.set_uv(Vector2(2,s))
		art.box(Vector3(x,.345,0),Vector3(.16,.43,.17),pants)
		art.box(Vector3(x,.275,0),Vector3(.18,.29,.19),leather)
		art.box(Vector3(x,.39,0),Vector3(.19,.055,.20),leather.lightened(.14))
		art._surface.set_uv(Vector2(3,s))
		art.box(Vector3(x,.095,.044),Vector3(.19,.145,.29),leather)
		art.box(Vector3(x,.023,.044),Vector3(.197,.046,.30),iron)
		x = float(s)*.315
		art._surface.set_uv(Vector2(4,s))
		art.box(Vector3(x,1.27,0),Vector3(.18,.35,.21),coat)
		art._surface.set_uv(Vector2(5,s))
		art.box(Vector3(x,.99,0),Vector3(.148,.28,.165),coat.darkened(.10))
		art.box(Vector3(x,.90,0),Vector3(.161,.066,.18),wool)
		art.box(Vector3(x,.80,0),Vector3(.145,.145,.153),skin)
	art._surface.set_uv(Vector2(6,0))
	art.box(Vector3(0,1.72,0),Vector3(.398,.405,.37),skin)
	art.box(Vector3(0,1.79,-.105),Vector3(.43,.31,.22),hair)
	art.box(Vector3(0,1.906,0),Vector3(.435,.112,.406),hair)
	for s in [-1,1]:
		art.box(Vector3(.095*s,1.728,.189),Vector3(.038,.061,.019),iron)
		art.box(Vector3(.097*s,1.792,.19),Vector3(.085,.021,.022),hair)
		art.box(Vector3(.204*s,1.69,0),Vector3(.05,.088,.086),skin)
	art.box(Vector3(0,1.671,.193),Vector3(.067,.064,.06),skin.darkened(.11))
	if kind%2==0:
		art.box(Vector3(0,1.555,.102),Vector3(.37,.154,.206),hair)
		art.box(Vector3(0,1.63,.196),Vector3(.235,.05,.067),hair)
	else:
		art.box(Vector3(0,1.60,.19),Vector3(.085,.018,.02),Color("8b4637"))
		art.box(Vector3(0,1.686,-.24),Vector3(.216,.195,.16),hair)
	if miner:
		art.box(Vector3(0,1.94,0),Vector3(.48,.16,.46),accent)
		art.box(Vector3(0,2.035,0),Vector3(.39,.07,.37),accent)
		art.box(Vector3(0,1.87,.03),Vector3(.54,.045,.58),accent)
		art.box(Vector3(0,1.92,0),Vector3(.49,.07,.47),iron)
		art.box(Vector3(0,1.94,.26),Vector3(.15,.15,.08),Art.GOLD)
		art.box(Vector3(0,1.94,.31),Vector3(.11,.11,.04),wool)
		art._surface.set_uv(Vector2.ZERO)
		art.spar(Vector3(-.25,.78,-.36),Vector3(.29,1.69,-.36),.055,Art.OAK)
		art.spar(Vector3(.04,1.78,-.36),Vector3(.48,1.52,-.36),.085,iron)
		art.spar(Vector3(.48,1.52,-.36),Vector3(.56,1.37,-.36),.045,Color('bbc5d2'))
	elif kind in [0,1,4]:
		art.box(Vector3(0,1.90,0),Vector3(.48,.125,.47),coat.darkened(.17))
		art.box(Vector3(0,1.995,-.018),Vector3(.398,.098,.38),coat)
		art.box(Vector3(0,1.858,.225),Vector3(.41,.049,.17),coat.darkened(.24))
	elif kind==2:
		art.box(Vector3(0,1.89,0),Vector3(.64,.06,.64),Art.OAK)
		art.box(Vector3(0,1.99,0),Vector3(.42,.17,.42),Art.GOLD)
	var mesh := art.finish()
	mesh.surface_set_material(0,material)
	return mesh


func build(capacity := MAX_PEOPLE) -> void:
	material.shader = WALK
	for kind in COATS.size():
		var mesh := MultiMesh.new()
		mesh.transform_format = MultiMesh.TRANSFORM_3D
		mesh.use_custom_data = true
		mesh.mesh = _model(kind)
		mesh.instance_count = 1+(capacity-1-kind)/COATS.size()
		mesh.visible_instance_count = 0
		var span := 33. if capacity>MAX_PEOPLE else 11.
		mesh.custom_aabb = AABB(Vector3(-span,-.2,-span),Vector3(span*2.,3,span*2.))
		var node := MultiMeshInstance3D.new()
		node.multimesh = mesh
		batches.append(mesh)
		add_child(node)
	for i in capacity:
		var slot := i*37%MAX_PEOPLE
		var lane := 0
		while slot>=LANES[lane]:
			slot -= LANES[lane]
			lane += 1
		var radius := 9.2-1.5*lane
		var speed: float = [1.32,-1.16,1.47,-1.38,1.09][lane]
		var angle: float = .12+lane*.43+TAU*(slot+.14*sin(i*31.7))/LANES[lane]
		var height := .91+.12*absf(sin(i*42.7+1.))
		routes.append(Vector4(radius,speed,angle,height))
		batches[i%COATS.size()].set_instance_custom_data(i/COATS.size(),
			Color(absf(speed)/(height*1.2),fposmod(i*.618,1.),float(i),1.))


func select(count: int, animate: bool) -> void:
	active = count
	material.set_shader_parameter("walking",animate)
	for kind in batches.size():
		batches[kind].visible_instance_count = maxi(0,(count+batches.size()-1-kind)/batches.size())


func pose(index: int, seconds: float) -> Transform3D:
	var r := routes[index]
	var a := r.z+seconds*r.y/r.x
	var radial := Vector3(sin(a),0,cos(a))
	return Transform3D(Basis(Vector3.UP,a+signf(r.y)*PI*.5).scaled(Vector3.ONE*r.w),radial*r.x)


func move(seconds: float) -> void:
	material.set_shader_parameter("seconds",seconds)
	for i in active:
		batches[i%batches.size()].set_instance_transform(i/batches.size(),pose(i,seconds))
