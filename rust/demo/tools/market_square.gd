extends RefCounted
## A paved extension of the merchant quay. The camera approaches from the east.
const Art = preload("res://tools/town_art.gd")
const CENTRE := Vector3(14.5,6.15,-95.)
const UP := Vector3.UP


static func _stall(art: Art, at: Vector3, accent: Color) -> void:
	art.box(at+UP*.44,Vector3(3.4,.88,1.3),Art.OAK)
	for s in [-1,1]:
		art.box(at+Vector3(s*1.56,1.27,0),Vector3(.1,2.54,.1),Art.BEAM)
	for i in 9:
		var tint := accent if i%2 else Art.LIME
		art.box(at+Vector3((i-4)*.43,2.48,0),Vector3(.43,.11,2.4),tint,Basis(Vector3.RIGHT,.16))
		art.box(at+Vector3((i-4)*.43,2.18,1.15),Vector3(.43,.25,.08),tint)
	for i in 4:
		var p := at+Vector3((i-1.5)*.8,.93,.1)
		art.box(p,Vector3(.75,.16,.9),Art.BEAM)
		for j in 9:
			art.box(p+Vector3(j%3-1,.66,j/3-1)*.215,Vector3.ONE*.2,
				[Art.RED,Art.GOLD,Color("809c45"),Color("773856")][i],Basis(UP,j*.7))


static func build(passage := false) -> MeshInstance3D:
	var art := Art.new()
	if passage:
		# Water below the two removable walls. The other three strips carry foot traffic.
		for s in [-1,1]:
			art.box(Vector3(0,-4.,s*8.),Vector3(25,7.88,9),Art.STONE.darkened(.24))
			art.box(Vector3(s*9.5,-4.,0),Vector3(6,7.88,7),Art.STONE.darkened(.24))
		art.box(-UP*4.,Vector3(5,7.88,7),Art.STONE.darkened(.24))
	else:
		art.box(-UP*4.,Vector3(25,7.88,25),Art.STONE.darkened(.24))
	for i in 25:
		for j in 25:
			if passage and absi(j-12)<=3 and absi(i-12) in [3,4,5,6]:
				continue
			var tone := Color("a0806a").lightened(.024*posmod(i*13+j*23+i*j,5))
			if i in [1,23] or j in [1,23]:
				tone = Color("d3b387")
			art.box(Vector3(i-12,-.055,j-12),Vector3(.993,.11,.993),tone)
	if passage:
		art.box(Vector3(0,.01,-8.8),Vector3(23,.02,.28),Art.COPPER)
	else:
		_fountain(art)
	for i in 4:
		_stall(art,Vector3((i-1.5)*5.,0,-11.),Art.RED if i%2 else Art.COPPER)
	for side in [-1,1]:
		for i in 7:
			var p := Vector3(side*12.23,.43,i*4.-12.)
			if side<0 and i>=4:
				continue
			art.box(p,Vector3(.33,1.12,.33),Art.BEAM)
			art.box(p+UP*.59,Vector3(.37,.13,.37),Art.GOLD)
			if i<6 and (side>0 or i<3):
				art.box(p+Vector3(0,.27,2.),Vector3(.12,.16,4.),Art.OAK)
	var node := MeshInstance3D.new()
	node.mesh = art.finish()
	var finish := StandardMaterial3D.new()
	finish.vertex_color_use_as_albedo = true
	finish.vertex_color_is_srgb = true
	finish.roughness = .87
	node.material_override = finish
	node.position = CENTRE
	return node


static func _fountain(art: Art) -> void:
	# A stepped fountain and four beds with flowers leave the inner lane open.
	art.box(UP*.06,Vector3(3.45,.12,3.45),Art.STONE)
	art.box(UP*.225,Vector3(3.22,.23,3.22),Art.LIME)
	art.box(UP*.37,Vector3(2.91,.08,2.91),Art.COPPER)
	art.box(UP*.413,Vector3(2.61,.045,2.61),Color("43b4bc"))
	for i in 4:
		var axis := Basis(UP,i*PI*.5)
		var pot := axis*Vector3(1.48,.29,1.48)
		art.box(pot,Vector3(.62,.56,.62),Art.RED)
		for j in 9:
			var stem := pot+Vector3(j%3-1,2,j/3-1)*.175
			art.box(stem,Vector3(.18,.22,.18),Color("597043"))
			art.box(stem+UP*(.15+.04*(j%3)),Vector3(.116,.16,.116),Art.GOLD if j%2 else Color("da5462"))
	art.box(UP*.94,Vector3(.59,1.12,.59),Art.LIME)
	art.box(UP*1.55,Vector3(1.45,.22,1.45),Art.COPPER)
	art.box(UP*1.94,Vector3(.28,.61,.28),Art.GOLD,Basis(UP,PI*.25))
