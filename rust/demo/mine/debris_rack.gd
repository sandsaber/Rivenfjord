extends RefCounted
## A timber catcher across the drainage tracks. All coordinates are drain-local.
const Effects = preload("res://addons/rivenfjord/fracture_effects.gd")
const Art = preload("res://tools/town_art.gd")
const Works = preload("res://mine/works.gd")
const Z := 11.
const CAPACITY := 11900.
const LANE_COUNT := 10
const FACE := 21
const LOADED := Color("ea872b")
const PALE := Color("eab665")
const IRON := Color("303443")

var mode := "break"
var limit := CAPACITY
var released := false
var load_n := 0.
var peak_n := 0.
var upstream := 0.
var downstream := 0.
var caught := 0
var passed := 0
var open_width := 5.
var net_ml := 0
var rate := 0.
var jam_tick := -1
var failure_tick := -1
var failure_n := 0.
var max_stone_travel := 0.
var filtered := 0.
var touching := false
var failure_head := 0.
var failure_contact := false
var max_timber_travel := 0.
var crossing_ids := 0
var jam_ids := 0
var crossing_tick := -1
var _debris: Array[RigidBody3D] = []
var _rack: Array[RigidBody3D] = []
var _origins := PackedVector3Array()
var _heights := PackedFloat32Array()
var _samples := PackedFloat32Array()
var _arms := PackedVector3Array()
var _targets: Array[RigidBody3D] = []
var _previous := PackedFloat32Array()
var _count := 0
var previous_force := 0.


func build(drain, works: Works) -> void:
	if mode=="braced":
		limit = 90000.
	var frame := Art.new()
	frame.box(Vector3(0,2.52,Z),Vector3(5.36,.29,.39),Works.WOOD)
	for x in [-2.28,2.28]:
		frame.box(Vector3(x,1.25,Z),Vector3(.32,2.5,.4),Works.WOOD)
		works._solid(Transform3D(Basis.IDENTITY,Vector3(x,1.25,Z)),Vector3(.32,2.5,.4),drain)
		for y in [.34,2.12]:
			frame.box(Vector3(x,y,Z),Vector3(.36,.14,.44),IRON)
	for x in [-1.12,-.38,.38,1.12]:
		var bar := Art.new()
		bar.box(Vector3.ZERO,Vector3(.145,2.24,.17),IRON)
		for y in [-.94,.84,1.04]:
			bar.box(Vector3(0,y,0),Vector3(.18,.12,.19),LOADED)
		var pin := Color("64e4db") if mode=="braced" else PALE
		frame.box(Vector3(x,2.4,Z),Vector3(.25,.33,.41),pin)
		var rod := _body(drain,bar,Vector3(x,1.22,Z),Vector3(.145,2.24,.17),1350.)
		_rack.append(rod)
	works._batch(frame,drain)
	_heights.resize(LANE_COUNT)
	_previous.resize(LANE_COUNT)
	if mode=="empty":
		return
	# Loose cross ties, offcuts and small stones on the ground, upstream of the rack.
	for i in 8:
		var length := 3.14 if i%3!=1 else 2.64
		var size := Vector3(length,.38,.38)
		var a := Art.new()
		a.box(Vector3.ZERO,size,Works.WOOD.lightened(.05*(i%4)))
		for side in [-1.,1.]:
			a.box(Vector3(side*(length*.5-.24),0,0),Vector3(.09,.4,.4),IRON)
			a.box(Vector3(side*(length*.5-.4),0,0),Vector3(.095,.392,.392),PALE)
			a.box(Vector3(side*length*.5,0,0),Vector3(.02,.36,.36),Works.END_GRAIN)
		var dye := [LOADED,Color("3cbbb1"),Color("c44128"),PALE][i%4] as Color
		for j in 1+i%3:
			a.box(Vector3(.14*j-.14,0,0),Vector3(.08,.39,.39),dye)
		for edge in [-.11,.11]:
			for side in [-1,1]:
				a.box(Vector3(side*(length*.5-.24),.21,edge),Vector3(.055,.027,.05),Works.STEEL)
		a.box(Vector3(.49,.19,.04),Vector3(.43,.009,.038),Works.TAR,Basis(Vector3.UP,.085*i))
		var at := Vector3(.21*sin(i*2.7),.26,5.08+i*.54)
		var tie := _body(drain,a,at,size,590.)
		tie.rotation.y = .024*cos(i)
		tie.contact_monitor = true
		tie.max_contacts_reported = 12
		tie.freeze = false
		_debris.append(tie)
		_origins.append(at)
	_count = _debris.size()
	for i in 4:
		var a := Art.new()
		var at := Vector3(-1.+i*.65,.22,3.54+.2*(i%2))
		var r := .19+.025*i
		a.box(Vector3.ZERO,Vector3.ONE*r,Color("85808d"))
		var chip := _body(drain,a,at,Vector3.ONE*r,2450.)
		chip.rotation = Vector3(.42,i,.22)
		chip.freeze = false
		_debris.append(chip)
		_origins.append(at)


func _body(drain, art: Art, at: Vector3, size: Vector3, density: float) -> RigidBody3D:
	var b: RigidBody3D = drain.roof._body(at,size,art,density)
	b.reparent(drain,false)
	b.angular_damp = .64
	var finish := PhysicsMaterial.new()
	finish.friction = .36
	b.physics_material_override = finish
	return b


func _sample(drain, body: RigidBody3D) -> void:
	if body.freeze:
		return
	var box: CollisionShape3D = body.get_child(0)
	var size: Vector3 = box.shape.size if box.shape is BoxShape3D else body.get_child(1).mesh.get_aabb().size
	var inv: Basis = drain.global_basis.transposed()
	var pose := Transform3D(inv*body.global_basis,drain.to_local(body.global_position))
	var linear := inv*body.linear_velocity
	var angular := inv*body.angular_velocity
	var axis := size.max_axis_index()
	var parts := clampi(ceili(size[axis]/.55),1,8)
	var piece := size
	piece[axis] /= parts
	var half := pose.basis.x.abs()*piece.x+pose.basis.y.abs()*piece.y+pose.basis.z.abs()*piece.z
	var area := piece.x*piece.y*piece.z/half.y
	for i in parts:
		var arm := pose.basis[axis]*((i+.5-parts*.5)*piece[axis])
		var p := pose.origin+arm
		if drain.depth_at(p)<=0.:
			continue
		var v := linear+angular.cross(arm)
		_targets.append(body)
		_arms.append(drain.global_basis*arm)
		_samples.append_array(PackedFloat32Array([p.x+3.5,p.y,p.z,v.x,v.y,v.z,half.y,
			area,maxf(half.x,half.z),body.mass/parts]))


func _forces(drain, dt: float) -> void:
	_samples.clear()
	_targets.clear()
	_arms.clear()
	for body in _debris:
		_sample(drain,body)
	if released:
		for bar in _rack:
			_sample(drain,bar)
	if drain.roof.released:
		for child in drain.roof.get_children():
			if child is RigidBody3D:
				_sample(drain,child)
	if _targets.is_empty():
		return
	var result := RivenVolume.water_debris_forces(drain.WIDTH,drain.STEP,drain.water,drain.field,_samples,dt)
	if result.is_empty():
		drain.error = true
		return
	drain.field = result.field
	if drain.adaptive_grid:
		drain.pin_body_samples(_samples)
	drain.hybrid.wake(drain,_samples)
	var forces: PackedFloat32Array = result.forces
	for i in _targets.size():
		var f := Vector3(forces[i*3],forces[i*3+1],forces[i*3+2])
		if not f.is_zero_approx():
			_targets[i].apply_force(drain.global_basis*f,_arms[i])


# Integrate the difference in hydrostatic force over the clogged part of one lane.
static func pressure(a: float,b: float,h: float) -> float:
	var u := minf(a,h)
	var v := minf(b,h)
	return 9810.*.5*(u*(a-.5*u)-v*(b-.5*v))


func overloaded(force_n: float, contact: bool, dt: float) -> bool:
	# A glancing impact can touch the bars, but only sustained hydraulic load
	# reaches the pins. Equal levels remove the load even on a submerged rack.
	var transmitted := maxf(force_n,0.) if contact else 0.
	filtered = lerpf(filtered,transmitted,1.-exp(-dt/.16))
	peak_n = maxf(peak_n,filtered)
	return transmitted>limit and filtered>limit


func before_step(drain, dt: float) -> void:
	_forces(drain,dt)
	_heights.fill(0.)
	caught = 0
	passed = 0
	touching = false
	for i in _debris.size():
		var b := _debris[i]
		var at := b.position
		if i>=_count:
			max_stone_travel = maxf(max_stone_travel,at.z-_origins[i].z)
			continue
		max_timber_travel = maxf(max_timber_travel,at.z-_origins[i].z)
		if at.z>Z+1. and absf(at.x)<2.7:
			passed += 1
			crossing_ids |= 1<<i
			if crossing_tick<0:
				crossing_tick = drain.tick
			continue
		if not released:
			for contact in b.get_colliding_bodies():
				if contact is RigidBody3D and contact in _rack:
					touching = true
		# Project each approaching cross tie onto the catcher. The footprint
		# moves out again with the same body, including after pin failure.
		var size: Vector3 = b.get_child(0).shape.size
		var extent := (b.basis.x.abs()*size.x+b.basis.y.abs()*size.y+b.basis.z.abs()*size.z)*.5
		if at.z+extent.z<Z-1.6 or at.z-extent.z>Z+.12 or absf(at.x)-extent.x>=2.5:
			continue
		caught += 1
		if not released:
			jam_ids |= 1<<i
		for lane in LANE_COUNT:
			var left := lane*.5-2.5
			var overlap := maxf(0.,minf(at.x+extent.x,left+.5)-maxf(at.x-extent.x,left))
			_heights[lane] += overlap*2.*minf(.45,extent.y*2.)
	upstream = 0.
	downstream = 0.
	open_width = 5.
	load_n = 0.
	for lane in LANE_COUNT:
		var x := lane+2
		var k: int = 4*(FACE*drain.WIDTH+x)
		var a: float = drain.water[(FACE-2)*drain.WIDTH+x]/drain.CELL_ML
		var b: float = drain.water[(FACE+2)*drain.WIDTH+x]/drain.CELL_ML
		upstream += a/LANE_COUNT
		downstream += b/LANE_COUNT
		var h := minf(2.24,_heights[lane])
		open_width -= .5*minf(1.,h/.75)
		load_n += pressure(a,b,h)
		_previous[lane] = drain.field[k+1]
		drain.field[k+1] = maxf(h,_previous[lane])
	if touching and caught>=2 and open_width<3. and jam_tick<0:
		jam_tick = drain.tick
	if not released:
		previous_force = filtered
	if not released and overloaded(load_n,touching,dt):
		released = true
		failure_tick = drain.tick
		failure_n = filtered
		failure_contact = touching
		failure_head = upstream-downstream
		Effects.burst(drain,drain.to_global(Vector3(0,2.4,Z)),2,.55,22,false,drain.global_basis.z,.36)
		for bar in _rack:
			bar.freeze = false
	if released:
		filtered = 0.
		for bar in _rack:
			if absf(bar.position.z-Z)<.55:
				bar.apply_central_force(drain.global_basis.z*(maxf(load_n,0.)/_rack.size()))


func after_step(drain, flux: PackedInt64Array, dt: float) -> void:
	var moved := 0
	for lane in LANE_COUNT:
		var k: int = 4*(FACE*drain.WIDTH+lane+2)
		drain.field[k+1] = _previous[lane]
		moved += flux[k+1]
	net_ml += moved
	rate = moved/1e6/dt
