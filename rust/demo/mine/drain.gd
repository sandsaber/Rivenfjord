extends Node3D
## Lower mine, local metres from the downstream face of the lake wall.
const Hybrid = preload("res://mine/hybrid.gd")
var hybrid := Hybrid.new()
const Rack = preload("res://mine/debris_rack.gd")
var rack := Rack.new()
const Works = preload("res://mine/works.gd")
const Art = preload("res://tools/town_art.gd")
const Seal = preload("res://mine/lake_seal.gd")
const Stope = preload("res://mine/stope.gd")
const Effects = preload("res://addons/rivenfjord/fracture_effects.gd")
const WIDTH := 32
const LENGTH := 48
const AREA := 500.
const FULL := 2110000000
const STEP := .5
const CELL_ML := 250000.
const SECTION := 24
const SPAWN := Vector3(0,1.66,4.)
var seal := Seal.new()
var roof := Stope.new()
var lake: MeshInstance3D
var store := FULL
var water := PackedInt64Array()
var field := PackedFloat32Array()
var texture: ImageTexture
var flow := ShaderMaterial.new()
var stream := ShaderMaterial.new()
var sheet := MeshInstance3D.new()
var spray := CPUParticles3D.new()
var clock := 0.
var tick := 0
var cooldown := 0.
var discharge := 0.
var through := 0
var over := 0
var clear := 0
var bypass := 0
var obstructed := 0
var error := false
var adaptive_grid := false
var detail := PackedByteArray()
var grid_us := 0
var _body_cells := PackedInt32Array()
var _fall_zone := false
var _jet_zone := false


func build(works: Works) -> void:
	lake = works.pool
	water.resize(WIDTH*LENGTH)
	detail.resize(water.size())
	field.resize(water.size()*4)
	for z in LENGTH:
		for x in WIDTH:
			# The return drift joins the main line downstream of the cave-in.
			var main := x>=2 and x<12
			var side := x>=12 and x<30 and z>=12 and z<40 and (x>=22 or z<20 or z>=32)
			if not main and not side:
				field[4*(z*WIDTH+x)] = -1.
	seal.position = Vector3(-2.8,0,-2.6)
	add_child(seal)
	roof.position = Vector3(0,0,12.)
	add_child(roof)
	roof.build(works,true)
	_gallery(works)
	if rack.mode!="baseline":
		rack.build(self,works)
	_surface()
	hybrid.build(self,works)


func _gallery(works: Works) -> void:
	var a := Art.new()
	var lintel := Vector3(0,4.52,-.5)
	a.box(lintel,Vector3(6.7,3.04,1.1),Color("504958"))
	works._solid(Transform3D(Basis.IDENTITY,lintel),Vector3(6.7,3.04,1.1),self)
	a.box(Vector3(0,3.19,.13),Vector3(5.65,.38,.32),Works.WOOD)
	a.box(Vector3(0,3.18,.34),Vector3(3.24,.35,.12),Works.TAR)
	works._sign("LAKE   /   03",to_global(Vector3(0,3.18,.41)),global_basis.z,.003)
	for x in [-2.42,2.42]:
		a.box(Vector3(x,1.5,.18),Vector3(.34,3.25,.36),Works.WOOD)
		works._solid(Transform3D(Basis.IDENTITY,Vector3(x,1.5,.18)),Vector3(.34,3.25,.36),self)
		for y in [.3,2.6]:
			a.box(Vector3(x,y,.18),Vector3(.38,.17,.4),Works.IRON)
		works._lantern(self,Vector3(x,2.25,.57),6.)
	for z in [4.6,15.,21.7]:
		var pose := global_transform*Transform3D(Basis.IDENTITY,Vector3(0,0,z))
		var frame := Art.new()
		works._frame(frame,pose,0)
		works._batch(frame)
	for x in [-.61,.61]:
		a.spar(Vector3(x,.23,1.4),Vector3(x,.23,23.5),.115,Works.STEEL)
	for i in 29:
		a.box(Vector3(0,.085,1.5+i*.78),Vector3(2.,.14,.24),Works.WOOD.lightened(.044*(i%4)))
	for z in [8.,18.]:
		for side in [-.6,.6]:
			a.spar(Vector3(0,.21,z+side),Vector3(11.,.21,z+side),.103,Works.STEEL)
		for i in 13:
			a.box(Vector3(1.+i*.78,.08,z),Vector3(.24,.13,1.87),Works.WOOD)
		works._lantern(self,Vector3(5,2.72,z+1.5))
	for z in [8.,13.,18.]:
		works._light(self,Vector3(10,2.52,z),Color("51d8ff"),6.2,4.7)
	for z in [2.,7.,17.,23.]:
		works._light(self,Vector3(-1.6,2.3,z),Color("56ddea"),6.3,4.7)
	for x in [9.,11.]:
		works._geode(to_global(Vector3(x,0,19.5)),2.44,Works.VIOLET)
	works._geode(to_global(Vector3(-2.,0,8.)),2.27,Works.JADE)
	works._geode(to_global(Vector3(.5,0,23.)),3.53,Works.ICE)
	# Ramp from the old shoreline around the western end of the lake.
	var points := [Vector3(10,5,-22),Vector3(23,5,-22),Vector3(21,3.8,8),Vector3(11,0,8)]
	for i in 3:
		var start: Vector3 = points[i]
		var end: Vector3 = points[i+1]
		var span := start.distance_to(end)
		var b := Basis.looking_at(end-start,Vector3.UP)
		var centre := start.lerp(end,.5)-b.y*.11
		a.box(centre,Vector3(2.6,.2,span+.18),Works.WOOD,b)
		works._solid(Transform3D(b,centre),Vector3(2.6,.2,span+.18),self)
		for j in ceili(span/6.):
			works._lantern(self,start.lerp(end,6.*j/span)+b.x*1.14+Vector3.UP*1.55)
	works._batch(a,self)


func _surface() -> void:
	var image := Image.create_empty(WIDTH,LENGTH,false,Image.FORMAT_RGBAH)
	texture = ImageTexture.create_from_image(image)
	flow.shader = preload("res://mine/drain.gdshader")
	flow.set_shader_parameter("levels",texture)
	var plane := PlaneMesh.new()
	plane.size = Vector2(WIDTH,LENGTH)*STEP
	plane.subdivide_width = WIDTH*2-1
	plane.subdivide_depth = LENGTH*2-1
	plane.material = flow
	var pool := MeshInstance3D.new()
	pool.mesh = plane
	pool.position = Vector3(4.5,0,12)
	pool.extra_cull_margin = 5.
	pool.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(pool)
	stream.shader = preload("res://mine/spill.gdshader")
	sheet.material_override = stream
	sheet.extra_cull_margin = 6.
	sheet.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(sheet)
	var drop := BoxMesh.new()
	drop.size = Vector3(.033,.06,.033)
	var mist := StandardMaterial3D.new()
	mist.albedo_color = Color("98eeff")
	drop.material = mist
	spray.mesh = drop
	spray.amount = 65
	spray.emitting = false
	spray.lifetime = .64
	spray.direction = Vector3.UP
	spray.spread = 65.
	spray.gravity = Vector3.DOWN*10.
	spray.initial_velocity_min = 1.6
	spray.initial_velocity_max = 3.8
	spray.emission_shape = CPUParticles3D.EMISSION_SHAPE_BOX
	spray.emission_box_extents = Vector3(.6,.11,.14)
	spray.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(spray)


func strike(eye: Vector3, direction: Vector3) -> String:
	if cooldown>0.:
		return ""
	var ray := PhysicsRayQueryParameters3D.create(eye,eye+direction.normalized()*Stope.REACH,15)
	var hit := get_world_3d().direct_space_state.intersect_ray(ray)
	if hit.is_empty():
		return ""
	if hit.collider!=seal:
		return roof.strike(eye,direction)
	if seal.extract(hit.position,hit.normal)==0:
		return ""
	cooldown = .28
	Effects.burst(self,hit.position,1,.52,16,false,hit.normal,.35)
	Effects.burst(self,hit.position,1,.39,8,true,hit.normal,.16)
	_rebuild_jet(seal.outlets)
	return "wall"


# Compile the stream and spray pipelines without editing cells or moving water.
func prime() -> void:
	_rebuild_jet(PackedVector2Array([Vector2(0,1.3)]))
	stream.set_shader_parameter("head",4.22)
	stream.set_shader_parameter("tail",0.)
	spray.position = Vector3(0,.15,2.4)
	spray.emitting = true


func finish_prime() -> void:
	sheet.mesh = null
	spray.emitting = false
	spray.visible = false


func _rebuild_jet(outlets: PackedVector2Array) -> void:
	if outlets.is_empty():
		return
	var surface := SurfaceTool.new()
	surface.begin(Mesh.PRIMITIVE_TRIANGLES)
	for p in outlets:
		for j in 10:
			for corner in [0,1,2,2,1,3]:
				var side := float(corner%2)-.5
				var t := (j+float(corner/2))*.1
				surface.set_uv(Vector2(p.y,t))
				surface.set_normal(Vector3.UP)
				surface.add_vertex(Vector3(p.x+side*.22,p.y+.02*t,0))
	sheet.mesh = surface.commit()


func _rubble() -> void:
	var space := get_world_3d().direct_space_state
	obstructed = 0
	# Sample the actual contact pile below the roof. An overhead beam cannot
	# block the water until it has fallen into the lower three metres.
	for z in range(16,33):
		for x in range(2,12):
			var p := to_global(Vector3((x-6.5)*STEP,0,(z+.5)*STEP))
			var hit := space.intersect_ray(PhysicsRayQueryParameters3D.create(
				p+Vector3.UP*3.1,p+Vector3.UP*.04,15))
			var crest := 0.
			if not hit.is_empty() and hit.collider is RigidBody3D and hit.collider.get_parent()==roof:
				crest = hit.position.y-p.y
				if z==SECTION:
					obstructed += 1
			field[4*(z*WIDTH+x)+1] = crest


func _inlet(dt: float) -> void:
	var tail := 0
	for i in 4:
		for x in range(2,12):
			tail += water[i*WIDTH+x]
	var head := store/(AREA*1e6)
	var depth := tail/1e7
	var amount := 0
	if head>depth:
		var transfer := RivenVolume.water_transfer_ml(seal.rows,Vector2(AREA,10.),PackedInt64Array([store,tail]),dt)
		if transfer.is_empty():
			error = true
			return
		amount = transfer[0]
	discharge = amount/dt/1e6
	if amount>0:
		# Distribute the integer debit in proportion to each opening's wet
		# height and pressure head. A submerged outlet feeds the near cells.
		var weights := PackedFloat64Array()
		var total := 0.
		for p in seal.outlets:
			var wet := clampf(head-p.y+.1,0.,.2)
			total += wet*sqrt(maxf(0.,head-maxf(depth,p.y-.1+wet*.5)))
			weights.append(total)
		var sent := 0
		var splash := Vector2.ZERO
		for i in weights.size():
			var p := seal.outlets[i]
			var x := clampi(floori(7.+p.x/STEP),2,11)
			var z := clampi(floori(1.3*sqrt(maxf(0.,(head-p.y)*(p.y-depth)))/STEP),0,7)
			var share := roundi(amount*(weights[i]/total))
			var airborne := hybrid.jet(p,head,depth,share-sent,i,weights.size(),tick)
			water[z*WIDTH+x] += share-sent-airborne
			splash += Vector2(x,z)*(share-sent)
			sent = share
		store -= sent
		splash /= sent
		spray.position = Vector3((splash.x-6.5)*STEP,depth+.07,(splash.y+.5)*STEP)
	lake.position.y = global_position.y+store/(AREA*1e6)
	stream.set_shader_parameter("head",head)
	stream.set_shader_parameter("tail",depth)
	sheet.visible = amount>0
	spray.visible = not hybrid.enabled and amount>0 and spray.position.z>.5
	spray.emitting = spray.visible


func pin_body_samples(samples: PackedFloat32Array) -> void:
	for k in range(0,samples.size(),10):
		var i := floori(samples[k+2]/STEP)*WIDTH+floori(samples[k]/STEP)
		if i>=0 and i<detail.size() and detail[i]!=1:
			detail[i] = 1
			_body_cells.append(i)


func _sources() -> void:
	# Keep the landing zones fine until the last splash returns.
	var jet := not seal.rows.is_empty() or hybrid.flying[0]>0
	var falls := hybrid.sluice or hybrid.flying[1]>0
	if _jet_zone!=jet:
		_jet_zone = jet
		for z in 12:
			for x in range(2,12):
				detail[z*WIDTH+x] = int(jet)
	if _fall_zone!=falls:
		_fall_zone = falls
		for z in range(12,20):
			for x in range(12,30):
				detail[z*WIDTH+x] = int(falls)


func advance(dt: float) -> void:
	cooldown = maxf(0.,cooldown-dt)
	if error or (seal.rows.is_empty() and not hybrid.sluice and hybrid.diverted==0):
		return
	if roof.released>0 and tick%12==0:
		_rubble()
	hybrid.spill(self,dt)
	_inlet(dt)
	if adaptive_grid:
		for i in _body_cells:
			detail[i] = 0
		_body_cells.clear()
		_sources()
	if rack.mode!="baseline":
		rack.before_step(self,dt)
	hybrid.advance(self,dt)
	var start := Time.get_ticks_usec()
	var next: Dictionary
	if adaptive_grid:
		next = RivenVolume.water_adaptive_grid_step(WIDTH,STEP,water,field,dt,detail)
		if not next.is_empty():
			detail = next.detail
	else:
		next = RivenVolume.water_grid_step(WIDTH,STEP,water,field,dt)
	grid_us = Time.get_ticks_usec()-start
	if next.is_empty():
		error = true
		return
	water = next.water
	field = next.field
	var flux: PackedInt64Array = next.flux
	if rack.mode!="baseline":
		rack.after_step(self,flux,dt)
	for x in WIDTH:
		var k := 4*(SECTION*WIDTH+x)
		if x>=22:
			bypass += flux[k+1]
		else:
			through += flux[k+3]
			if field[k+1]>0 or field[k+4*WIDTH+1]>0:
				over += flux[k+1]-flux[k+3]
			else:
				clear += flux[k+1]
	clock += dt
	tick += 1
	var pixels: PackedFloat32Array = next.surface
	var image := Image.create_from_data(WIDTH,LENGTH,false,Image.FORMAT_RGBAF,pixels.to_byte_array())
	image.convert(Image.FORMAT_RGBAH)
	texture.update(image)
	flow.set_shader_parameter("seconds",clock)
	stream.set_shader_parameter("seconds",clock)


func depth_at(p: Vector3) -> float:
	var x := floori(p.x/STEP)+7
	var z := floori(p.z/STEP)
	return water[z*WIDTH+x]/CELL_ML if x>=0 and x<WIDTH and z>=0 and z<LENGTH else 0.
