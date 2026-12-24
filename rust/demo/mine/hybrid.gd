extends RefCounted
## Local ballistic parcels. The grid remains the owner of all unconverted water.
const Art = preload("res://tools/town_art.gd")
const Works = preload("res://mine/works.gd")
const LIP := 2.65
const JET := 0
const FALL := 1
const WAKE := 2
var enabled := true
var adaptive := true
var merged := 0
var split := 0
var deferred := 0
var sluice := false
var budget := 2048
var low := false
var emitted := PackedInt64Array([0,0,0])
var returned := PackedInt64Array([0,0,0])
var flying := PackedInt64Array([0,0,0])
var particles := PackedFloat32Array()
var upload := preload("res://mine/parcel_upload.gd").new()
var triple := false
var outlets: Array[MeshInstance3D] = []
var outlet_ml := PackedInt64Array([0,0,0])
const CENTRES := [7.,4.,10.]
var batch := MultiMesh.new()
var foam := PackedFloat32Array()
var diverted := 0
var rejected := 0
var _foam_map: ImageTexture
var _rng := RandomNumberGenerator.new()
var _elapsed := PackedFloat32Array([0.,0.,0.])
var _time := 0.
var _stopped := PackedFloat32Array([1.,1.,1.])
var _idle := 0


func build(drain, works: Works) -> void:
	_rng.seed = 75123
	low = drain.get_viewport().scaling_3d_scale<.99
	budget = 1024 if low else 2048
	for index in CENTRES.size():
		_build_outlet(drain,works,index)
	_build_particles(drain)


func _build_outlet(drain,works: Works,index: int) -> void:
	var centre: float = CENTRES[index]
	var fountain := MeshInstance3D.new()
	outlets.append(fountain)
	var a := Art.new()
	a.box(Vector3(centre,2.52,6.04),Vector3(2.98,.26,.56),Works.WOOD)
	a.box(Vector3(centre,3.16,6.34),Vector3(2.82,.32,.18),Works.TAR)
	a.box(Vector3(centre,3.04,6.),Vector3(2.87,.86,.27),Works.IRON)
	for x in [centre-1.47,centre+1.47]:
		if index>0 and absf(x-7.)<2.:
			continue
		a.box(Vector3(x,1.88,6.18),Vector3(.28,3.78,.41),Works.WOOD)
		works._solid(Transform3D(Basis.IDENTITY,Vector3(x,1.88,6.18)),Vector3(.28,3.78,.41),drain)
		for y in [.48,2.4,3.46]:
			a.box(Vector3(x,y,6.18),Vector3(.33,.13,.46),Works.BRASS)
	for i in 12:
		a.box(Vector3(centre-1.22+i*.22,3.04,6.17),Vector3(.079,.8,.085),Works.STEEL)
	works._batch(a,drain)
	works._sign("SPILLWAY   /   0%d"%(4+index),drain.to_global(Vector3(centre,3.16,6.445)),drain.global_basis.z,.0025)
	var curtain := SurfaceTool.new()
	curtain.begin(Mesh.PRIMITIVE_TRIANGLES)
	for i in 22:
		for j in 18:
			for corner in [0,1,2,2,1,3]:
				var u := (i+float(corner%2))/22.
				curtain.set_uv(Vector2(u,(j+float(corner/2))/18.))
				curtain.set_normal(Vector3.BACK)
				curtain.add_vertex(Vector3((u-.5)*2.65,0.,0.))
	fountain.mesh = curtain.commit()
	fountain.position.x = centre
	fountain.extra_cull_margin = 10.
	fountain.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	var mat := ShaderMaterial.new()
	mat.shader = preload("res://mine/fall.gdshader")
	fountain.material_override = mat
	fountain.visible = false
	drain.add_child(fountain)


func _build_particles(drain) -> void:
	if not enabled:
		return
	foam.resize(drain.water.size())
	_foam_map = ImageTexture.create_from_image(Image.create_empty(drain.WIDTH,drain.LENGTH,false,Image.FORMAT_R8))
	drain.flow.set_shader_parameter("bubbles",_foam_map)
	var mist := ShaderMaterial.new()
	mist.shader = preload("res://mine/parcel.gdshader")
	var quad := QuadMesh.new()
	quad.size = Vector2(2,2)
	quad.material = mist
	batch.mesh = quad
	batch.transform_format = MultiMesh.TRANSFORM_3D
	batch.use_custom_data = true
	batch.instance_count = budget
	batch.visible_instance_count = 0
	batch.custom_aabb = AABB(Vector3(-1,0,-1),Vector3(18,6,26))
	var node := MultiMeshInstance3D.new()
	node.multimesh = batch
	node.position.x = -3.5
	node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	drain.add_child(node)


func prime(active: bool) -> void:
	var fountain := outlets[0]
	fountain.visible = active
	fountain.material_override.set_shader_parameter("elapsed",1. if active else 0.)
	if not enabled:
		return
	if active:
		upload.submit(batch,PackedFloat32Array([1,0,0,10.5,0,1,0,1.5,0,0,1,6.9,0,1,1,1]))
	else:
		batch.visible_instance_count = 0


func _launch(p: Vector3,v: Vector3,ml: int,kind: int) -> bool:
	if ml<=0 or particles.size()>=budget*8:
		rejected += int(ml>0)
		return false
	particles.append_array(PackedFloat32Array([p.x,p.y,p.z,v.x,v.y,v.z,ml,kind]))
	emitted[kind] += ml
	return true


func jet(p: Vector2, head: float, tail: float, ml: int, i: int, n: int, tick: int) -> int:
	# Round-robin across the wet columns. Any rejected volume follows the grid jet.
	if not enabled or p.y<=tail+.025 or p.y>=head or (i+tick)%maxi(1,ceili(n/(7. if low else 14.)))!=0:
		return 0
	var speed := sqrt(19.62*(head-p.y))*.65
	var v := Vector3(_rng.randf_range(-.92,.92),_rng.randf_range(.04,1.33),speed*_rng.randf_range(.81,1.12))
	var amount := mini(ml/5,450)
	return amount if _launch(Vector3(clampf(p.x+3.5,1.01,5.99),p.y,.035),v,amount,JET) else 0


func spill(drain,dt: float) -> void:
	var count := 3 if triple else 1
	# Rotate priority on each tick when capacity or the lake runs low.
	for j in count:
		_pour(drain,dt,(j+drain.tick)%count)


func _pour(drain,dt: float,index: int) -> void:
	var centre: float = CENTRES[index]
	var fountain := outlets[index]
	var head: float = drain.store/(drain.AREA*1e6)
	var bottom: float = drain.depth_at(Vector3(centre,0,7.5))
	var wet := minf(.32,head-LIP)
	var pouring := sluice and wet>0. and bottom<LIP
	var mat := fountain.material_override as ShaderMaterial
	if not pouring:
		_stopped[index] += dt
		fountain.visible = _stopped[index]<.8
		if fountain.visible:
			_elapsed[index] += dt
			mat.set_shader_parameter("stopped",_stopped[index])
			mat.set_shader_parameter("elapsed",_elapsed[index])
			mat.set_shader_parameter("seconds",_time)
		else:
			_elapsed[index] = 0.
		return
	fountain.visible = true
	_stopped[index] = 0.
	_elapsed[index] += dt
	mat.set_shader_parameter("stopped",0.)
	mat.set_shader_parameter("seconds",_time)
	mat.set_shader_parameter("elapsed",_elapsed[index])
	mat.set_shader_parameter("bottom",bottom)
	var rate := .62*2.65*wet*sqrt(19.62*(head-LIP-wet*.5))
	var ml := mini(roundi(rate*dt*1e6),floori((head-LIP)*drain.AREA*1e6))
	# Full flow is ballistic here. If no slot is free the lake keeps that share.
	var count := 9 if low else 18
	if triple:
		count = 4 if low else 8
	for j in count:
		var share := ml/count+int(j<ml%count)
		var x := centre+3.5+2.65*((j+_rng.randf())/count-.5)
		if enabled:
			var v := Vector3(_rng.randf_range(-.54,.54),_rng.randf_range(-.2,.3),_rng.randf_range(1.46,2.21))
			if not _launch(Vector3(x,LIP,6.31),v,share,FALL):
				continue
		else:
			var z := 6.31+1.85*sqrt(2.*(LIP-bottom)/9.81)
			drain.water[floori(z/.5)*drain.WIDTH+floori(x/.5)] += share
		drain.store -= share
		diverted += share
		outlet_ml[index] += share


func wake(drain,samples: PackedFloat32Array) -> void:
	if not enabled or samples.is_empty():
		return
	var count := samples.size()/10
	var remaining := 5 if low else 10
	for j in count:
		var k: int = ((j+drain.tick*11)%count)*10
		var cell: int = floori(samples[k+2]/.5)*drain.WIDTH+floori(samples[k]/.5)
		var depth: float = drain.water[cell]/drain.CELL_ML
		if absf(samples[k+1]-depth)>samples[k+6]*.5+.08:
			continue
		var relative := Vector3(drain.field[4*cell+2]-samples[k+3],-samples[k+4],drain.field[4*cell+3]-samples[k+5])
		if relative.length_squared()<.56:
			continue
		var p := Vector3(samples[k],depth+.035,samples[k+2])
		var v := Vector3(samples[k+3],0,samples[k+5])+relative*.45
		v.x += _rng.randf_range(-1.3,1.3)
		v.y = minf(3.3,.76+relative.length()*.58+_rng.randf()*.65)
		v.z += _rng.randf_range(-.6,.6)
		var ml := mini(75,drain.water[cell]/100)
		if _launch(p,v,ml,WAKE):
			drain.water[cell] -= ml
			remaining -= 1
			if remaining==0:
				break


func advance(drain,dt: float) -> void:
	_time += dt
	if not enabled:
		return
	if particles.is_empty() and _idle>240:
		return
	_idle = _idle+1 if particles.is_empty() else 0
	var result: Dictionary
	if adaptive:
		result = RivenVolume.water_adaptive_step(drain.WIDTH,drain.STEP,drain.water,drain.field,particles,foam,dt,budget)
	else:
		result = RivenVolume.water_flight_step(drain.WIDTH,drain.STEP,drain.water,drain.field,particles,foam,dt)
	if result.is_empty():
		drain.error = true
		return
	if adaptive:
		merged += result.merged
		split += result.split
		deferred += result.deferred
	particles = result.particles
	foam = result.foam
	flying = result.flying
	drain.water = result.water
	drain.field = result.field
	for kind in 3:
		returned[kind] += result.landed[kind]
	upload.submit(batch,result.instances)
	var image := Image.create_from_data(drain.WIDTH,drain.LENGTH,false,Image.FORMAT_RF,foam.to_byte_array())
	image.convert(Image.FORMAT_R8)
	_foam_map.update(image)
