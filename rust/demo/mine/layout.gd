extends RefCounted
## Coordinates are the walking surface. The two levels cross at (-100, -73).
const PORTAL := Vector3(-35,6,-50.5)
const FORK := Vector3(-63,7.2,-56)
const VEIN := Vector3(-83,6,-49)
const STOPE := Vector3(-120,8,-51)
const DRAIN := Vector3(-100,-3,-95)
const SIDING := Vector3(-93,8,-50)
const JOIN := Vector3(-82.5,3.3,-70.5)
const PIER := Vector3(-94,2,-73)
const LOOKOUT := Vector3(-100,12,-73)
const STORE := Vector3(-55,6,-56)
const END := Vector3(-110,2,-73)
var paths := {}
var cuts := PackedVector3Array()


func _init() -> void:
	_line("landing",[PORTAL,Vector3(-46,6,-50.5),STORE,FORK])
	_line("deep",[FORK,Vector3(-68,6.6,-57.2),Vector3(-73,5.6,-62),Vector3(-77,4.5,-67),JOIN])
	_line("shore",[JOIN,Vector3(-88,2.4,-72.6),PIER,Vector3(-100,2,-73),END])
	_line("west",[FORK,Vector3(-68,7,-54.4),Vector3(-74,6.4,-50),VEIN])
	_line("rise",[VEIN,SIDING,Vector3(-98,9.5,-54),Vector3(-100,11,-62),LOOKOUT])
	_line("link",[VEIN,Vector3(-84,5.6,-54),Vector3(-81,4.7,-62),JOIN],2.65,4.9)
	_line("ore",[SIDING,Vector3(-100,8,-48),Vector3(-109,8,-46)],2.8,5.2)
	_line("cellar",[STORE,Vector3(-55,6,-63),Vector3(-58,6,-67)],2.8,4.5)
	_cut(STORE,Vector3(-51,6,-54),4.3,5.5,.28)
	_cut(FORK,FORK,5.8,6.6,.64)
	_cut(VEIN,Vector3(-87,6,-48),6.2,8.6,1.08)
	_cut(JOIN,JOIN,4.7,6.6,.75)
	_cut(END,END,4.8,7.5,1.0)
	_cut(Vector3(-109,8,-46),Vector3(-109,8,-46),4.6,7.8,1.05)
	_cut(Vector3(-109,8,-47),STOPE+Vector3.RIGHT*3.,2.95,4.7,.32)
	_cut(STOPE,STOPE+Vector3.RIGHT*3.,4.25,5.75,.28)
	_cut(LOOKOUT,Vector3(-100,12,-77),4.4,6.8,.94)
	# A flooded excavation, open into the balcony and the haulage drift.
	_cut(Vector3(-91,-5,-84),Vector3(-109,-5,-84),8.9,24.,1.4)
	_cut(Vector3(-90,2,-74),Vector3(-111,2,-74),4.2,6.4,.62)
	_cut(Vector3(-94,-4,-81),Vector3(-94,-4,-81),4.,16.,.48)
	_cut(Vector3(-97,-3,-88),Vector3(-97,-3,-88),5.,23.,1.2)
	# The lower level is 4.22 m below the lake. Local +Z points away from it.
	_drain(Vector3(0,0,0),Vector3(0,0,23),2.72)
	_drain(Vector3(0,0,12),Vector3(0,0,13),3.35)
	for z in [8,18]:
		_drain(Vector3(0,0,z),Vector3(11,0,z),2.16)
	_drain(Vector3(11,0,8),Vector3(11,0,18),2.16)
	_drain(Vector3(11,0,8),Vector3(21,3.8,8),1.87)
	_drain(Vector3(21,3.8,8),Vector3(23,5,-22),1.87)
	_drain(Vector3(23,5,-22),Vector3(10,5,-22),1.87)


func _drain(a: Vector3,b: Vector3,r: float) -> void:
	var turn := Vector3(-1,1,-1)
	_cut(DRAIN+a*turn,DRAIN+b*turn,r,5.75 if r>2.5 else 4.3,.19)


func _cut(a: Vector3,b: Vector3,width: float,height: float,noise: float) -> void:
	cuts.append_array(PackedVector3Array([a,b,Vector3(width,height,noise)]))


func _line(id: String, points: Array, width := 3.15, height := 5.3) -> void:
	var curve := Curve3D.new()
	curve.bake_interval = .2
	for i in points.size():
		var p: Vector3 = points[i]
		var prev: Vector3 = points[maxi(i-1,0)]
		var after: Vector3 = points[mini(i+1,points.size()-1)]
		var tangent := (after-prev).normalized()*.29
		curve.add_point(p,-tangent*p.distance_to(prev),tangent*p.distance_to(after))
	paths[id] = curve
	var length := curve.get_baked_length()
	var steps := ceili(length/2.1)
	for j in steps:
		_cut(curve.sample_baked(length*j/steps),curve.sample_baked(length*(j+1)/steps),width,height,.62)


static func frame(curve: Curve3D, s: float) -> Transform3D:
	var length := curve.get_baked_length()
	var along := (curve.sample_baked(minf(length,s+.08))-curve.sample_baked(maxf(0.,s-.08))).normalized()
	var right := along.cross(Vector3.UP).normalized()
	return Transform3D(Basis(right,right.cross(along),-along),curve.sample_baked(s))
