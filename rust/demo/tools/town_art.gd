extends RefCounted
## Vertex-coloured harbour architecture. One surface per reusable model.
const X := Vector3.RIGHT
const Y := Vector3.UP
const Z := Vector3.BACK
const BEAM := Color("593433")
const TAR := Color("302736")
const OAK := Color("a8633d")
const GOLD := Color("f6ae45")
const STONE := Color("878184")
const LIME := Color("e6c998")
const GLASS := Color("20394a")
const COPPER := Color("287574")
const RED := Color("bb4331")
const WALLS := ["edcb94","cc6549","d5c7a6","df9c50","87afa5","f2dcab","b75038","cea381"]
const TILES := ["a93a29","375667","236a6b","81362c","c84a29","774238"]

var _surface := SurfaceTool.new()


func _init() -> void:
	_surface.begin(Mesh.PRIMITIVE_TRIANGLES)


func finish() -> ArrayMesh:
	_surface.index()
	return _surface.commit()


func _face(a: Vector3, b: Vector3, c: Vector3, d: Vector3, tint: Color) -> void:
	_surface.set_color(tint)
	_surface.set_normal((b-a).cross(c-a).normalized())
	for point in [a,c,b,a,d,c]:
		_surface.add_vertex(point)


func box(p: Vector3, size: Vector3, tint: Color, basis := Basis.IDENTITY) -> void:
	var x := basis.x*size.x*.5
	var y := basis.y*size.y*.5
	var z := basis.z*size.z*.5
	for signum in [-1,1]:
		var a: Vector3 = x*signum
		var b: Vector3 = z*signum
		_face(p-a-y+b,p+a-y+b,p+a+y+b,p-a+y+b,tint)
		_face(p+a-y+b,p+a-y-b,p+a+y-b,p+a+y+b,tint)
	_face(p-x+y+z,p+x+y+z,p+x+y-z,p-x+y-z,tint)
	_face(p-x-y-z,p+x-y-z,p+x-y+z,p-x-y+z,tint)


func spar(a: Vector3, b: Vector3, width: float, color: Color) -> void:
	var y := (b-a).normalized()
	var x := y.cross(X if absf(y.z) > .9 else Z).normalized()
	box((a+b)*.5,Vector3(width,a.distance_to(b),width),color,Basis(x,y,x.cross(y)))


func _triangle(a: Vector3, b: Vector3, c: Vector3, color: Color) -> void:
	_surface.set_normal((b-a).cross(c-a).normalized())
	_surface.set_color(color)
	for point in [a,c,b]:
		_surface.add_vertex(point)


# A gabled merchant house faces local +Z. Both levels of detail keep
# the same footprint, eaves, ridge line and coloured window openings.
func house(kind: int, detailed: bool) -> ArrayMesh:
	var plaster := Color(WALLS[kind%WALLS.size()])
	var tile := Color(TILES[(kind*5+kind/3)%TILES.size()])
	var w := 2.45 + .18*(kind%4)
	var d := 2.8 + .17*(kind%3)
	var floors := 2 + int(kind%3 == 1)
	var h := floors*2.35+.3
	var rise := 2.3 + .28*(kind%5)
	box(Y*h*.5,Vector3(2*w,h,2*d),plaster)
	box(Y*.24,Vector3(2*w+.2,.48,2*d+.2),STONE)
	var angle := atan2(rise,w+.32)
	var span := Vector2(w+.32,rise).length()
	for side in [-1,1]:
		var s := float(side)
		var rot := Basis(Z,-s*angle)
		var center := Vector3((w+.32)*.5*s,h+rise*.5,0)
		box(center,Vector3(span+.08,.28,2*d+.78),tile,rot)
		var eave := Vector3(0,h,d*s)
		_triangle(eave-X*w*s,eave+X*w*s,eave+Y*rise,plaster)
		box(eave+Y*.64+Z*s*.05,Vector3(.68,.92,.16),GLASS)
		if detailed:
			for course in 6:
				var pos := center+rot.x*span*(course/6.-.42)
				box(pos+rot.y*.145,Vector3(.075,.04,2*d+.8),tile.darkened(.21),rot)
			for edge in [-1,1]:
				box(center+Z*edge*(d+.41),Vector3(span+.35,.24,.14),BEAM,rot)
				box(Vector3(w*s,h*.5,d*edge),Vector3(.21,h,.23),BEAM)
			box(eave+Y*rise*.5,Vector3(.15,rise,.23),BEAM)
			box(eave+Y*1.35,Vector3(w*.95,.14,.24),BEAM)
		for floor_index in floors:
			var y := floor_index*2.35+1.4
			for i in [-1,0,1]:
				var door: bool = i == 0 and floor_index == 0
				var tint := OAK if door else (GOLD if (kind+floor_index+i*3)%5 == 0 else GLASS)
				var pos := Vector3(i*w*.62,1.07 if door else y,(d+.045)*s)
				var width := 1.18 if door else .83
				if not detailed:
					var h_window := 1.07 if door else .56
					_pane(pos,X*s,width,h_window,tint)
					_pane(Vector3(s*(w+.04),y,i*d*.63),-Z*s,.8,.52,GLASS)
					continue
				box(pos,Vector3(width,2.14 if door else 1.12,.12),tint)
				box(pos+Y*(1.12 if door else .63),Vector3(width+.26,.12,.32),BEAM)
				if not door:
					box(pos-Y*.6,Vector3(1.05,.14,.38),OAK)
					box(pos+Z*s*.08,Vector3(.08,1.11,.05),LIME)
					box(pos+Z*s*.08,Vector3(.84,.085,.05),LIME)
				for edge in [-1,1]:
					box(pos+X*edge*(width*.5+.06),Vector3(.13,2.14 if door else 1.16,.22),BEAM)
				var window := Vector3(s*(w+.04),y,i*d*.63)
				box(window,Vector3(.11,1.04,.8),GLASS)
				box(window+X*s*.07,Vector3(.06,1.04,.08),LIME)
				box(window-Y*.57,Vector3(.3,.15,1.1),BEAM)
		if detailed and kind%2 == 0:
			for i in 6:
				box(Vector3(-1.5+i*.6,2.21,s*(d+.49)),Vector3(.604,.1,1.03),
					LIME if i%2 else (RED if kind%4 else COPPER),Basis(X,s*.23))
	for i in range(1,floors+1):
		box(Y*(2.35*i+.22),Vector3(2*w+.29,.23,2*d+.3),BEAM)
	box(Y*(h+rise+.12),Vector3(.29,.34,2*d+.99),tile.lightened(.12))
	var flue := Vector3(.94,h+rise-.34,d*(.59 if kind%2 else -.54))
	box(flue,Vector3(.68,2.6,.68),RED.darkened(.2))
	if detailed:
		box(flue+Y*1.25,Vector3(.86,.23,.86),STONE)
		box(flue+Y*1.38,Vector3(.55,.05,.55),TAR)
		for s in [-1,1]:
			spar(Vector3(w*s,2.7,-d*.9),Vector3(w*s,h-.2,-d*.33),.15,BEAM)
	return finish()


func _pane(p: Vector3, across: Vector3, width: float, half: float, color: Color) -> void:
	var a := across*width*.5
	var b := Y*half
	_face(p-a-b,p+a-b,p+a+b,p-a+b,color)


func arcade(center: Vector3, normal: Vector3) -> void:
	var across := Y.cross(normal)
	for i in [-1,0,1]:
		var sill: Vector3 = center+across*(i*2.35)-Y*3.84+normal*.02
		_pane(sill+Y*.99,across,1.58,1.,TAR)
		var crown := sill+Y*1.98
		for j in 6:
			var a := j*PI/6.
			var b := (j+1)*PI/6.
			var u := across*cos(a)+Y*sin(a)
			var v := across*cos(b)+Y*sin(b)
			_triangle(crown,crown+u*.79,crown+v*.79,TAR)
			_face(crown+u*.79,crown+u,crown+v,crown+v*.79,LIME)
		for edge in [-1,1]:
			_pane(sill+Y*.99+across*(edge*.89),across,.2,1.,STONE.lightened(.32))


func belfry(p: Vector3, lighthouse: bool) -> void:
	var wall := LIME if lighthouse else Color("c57a47")
	box(p+Y*6,Vector3(4.,12.,4.),wall)
	for level in [1.,5.,9.,12.]:
		box(p+Y*level,Vector3(4.23,.56,4.23),RED if lighthouse else STONE)
	for side in [-1,1]:
		for i in [3.,7.,10.5]:
			box(p+Vector3(0,i,2.*side),Vector3(.8,1.65,.23),GLASS)
			box(p+Vector3(2.*side,i,0),Vector3(.23,1.65,.8),GLASS)
	box(p+Y*12.5,Vector3(5.,.4,5.),BEAM)
	box(p+Y*13.85,Vector3(3.65,2.4,3.65),GOLD if lighthouse else GLASS)
	for x in [-1,1]:
		for z in [-1,1]:
			box(p+Vector3(x*1.86,13.85,z*1.86),Vector3(.35,2.4,.35),LIME)
	for i in 10:
		var w := 5.2-.48*i
		box(p+Y*(15.12+i*.45),Vector3(w,.5,w),COPPER if not lighthouse else RED)
	box(p+Y*20,Vector3(.12,2.8,.12),TAR)
	box(p+Vector3(1.,20.8,0),Vector3(2.,.84,.12),RED)


func boat(p: Vector3, yaw: float, tint: Color) -> void:
	var rot := Basis(Y,yaw)
	for i in 3:
		box(p+Y*(.3*i),Vector3(1.5+.47*i,.4,6.+i),BEAM if i<2 else OAK,rot)
	box(p+Y*4,Vector3(.16,8.,.16),BEAM)
	box(p+Y*7,Vector3(4.4,.16,.17),TAR,rot)
	for i in 7:
		var a := p+rot.x*(i-3)*.52+rot.z*(.14*cos(i-3))
		box(a+Y*4.76,Vector3(.525,4.22,.075),tint if i%2 == 0 else LIME,rot)
	box(p+rot.x*.68+Y*7.7,Vector3(1.32,.42,.12),RED,rot)


# Panel order matches Site.panels in voxel-jolt. Keep the facade details
# on the moving walls and the battens on the two roof slopes.
func fragment(kind: int, index: int, split := false) -> ArrayMesh:
	var w := 2.45 + .18*(kind%4)
	var d := 2.8 + .17*(kind%3)
	var floors := 2 + int(kind%3 == 1)
	if split:
		var room := 3*floors+1
		var wall := index%room
		var side_wall := 1 if index < room else 3
		index = 4*floors if wall == room-1 else (wall/3)*4+[0,2,side_wall][wall%3]
	if index >= 4*floors:
		var tile := Color(TILES[(kind*5+kind/3)%TILES.size()])
		var span := Vector2(w+.32,2.3+.28*(kind%5)).length()
		box(Vector3.ZERO,Vector3(span,.28,2*d+.78),tile)
		for edge in [-1,1]:
			box(Z*edge*(d+.39),Vector3(span,.31,.16),BEAM)
			box(X*edge*span*.32-Y*.18,Vector3(.19,.16,2*d+.74),OAK)
		for course in 6:
			box(X*span*(course/6.-.42)+Y*.145,Vector3(.075,.04,2*d+.78),tile.darkened(.21))
		return finish()
	var front := index%2 == 0
	var side := -1. if index%4 < 2 else 1.
	var width := (w*.5 if split else w) if front else d-.33
	var basis := Basis(Y,0. if front else PI*.5)
	var tint := Color(WALLS[kind%WALLS.size()])
	box(Vector3.ZERO,Vector3(width*2.,2.32,.3),tint,basis)
	for edge in [-1,1]:
		box(Y*edge*1.08,Vector3(width*2.,.16,.41),BEAM,basis)
		box(basis.x*edge*(width-.11),Vector3(.18,2.3,.38),BEAM,basis)
	for i in ([0] if split and front else [-1,0,1]):
		var door: bool = front and index < 4 and i == 0
		var point: Vector3 = basis.x*i*width*.62 + basis.z*side*.17
		box(point,Vector3(.87,2. if door else 1.12,.1),OAK if door else GLASS,basis)
		if not door:
			box(point+basis.z*side*.06,Vector3(.08,1.12,.06),LIME,basis)
			box(point-Y*.61,Vector3(1.05,.12,.32),OAK,basis)
	return finish()


# The server sends one building-space pose for the connected upper storeys.
# Loose control panels use the same local meshes, each with its own pose.
func floor_mesh(kind: int) -> ArrayMesh:
	var w := 2.45 + .18*(kind%4)
	var d := 2.8 + .17*(kind%3)
	box(Vector3.ZERO,Vector3(2*w,.2,2*d),OAK)
	for side in [-1,1]:
		box(Z*d*side,Vector3(2*w+.2,.23,.15),BEAM)
		box(X*w*side,Vector3(.15,.23,2*d),BEAM)
	for i in 9:
		box(X*w*(i/5.-.8)+Y*.101,Vector3(.018,.012,2*d-.18),BEAM)
	return finish()


func upper_room(kind: int) -> ArrayMesh:
	var w := 2.45+.18*(kind%4)
	var d := 2.8+.17*(kind%3)
	var floors := 2+int(kind%3==1)
	var rise := 2.3+.28*(kind%5)
	_surface.append_from(get_script().new().floor_mesh(kind),0,Transform3D(Basis.IDENTITY,Y*2.65))
	for index in range(4,4*floors+2):
		var pose := Transform3D.IDENTITY
		if index < floors*4:
			var side := -1. if index%4 < 2 else 1.
			pose.origin = Y*(.4+(index/4+.5)*2.35)+side*(Z*(d-.16) if index%2==0 else X*(w-.16))
		else:
			var side := -1. if index == floors*4 else 1.
			pose.basis = Basis(Z,-side*atan2(rise,w+.32))
			pose.origin = X*(side*(w+.32)*.5)+Y*(floors*2.35+.4+rise*.5)
		_surface.append_from(get_script().new().fragment(kind,index),0,pose)
	return finish()
