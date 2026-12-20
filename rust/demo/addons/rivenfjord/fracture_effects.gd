extends RefCounted
## Per-material cut finishes and short-lived visual fragments. Physics debris
## uses the assigned pool or the caller's fragments_ready handler.

const TINT := [
	Color.WHITE, Color("968d7e"), Color("c48853"), Color("b76242"),
	Color("afa996"), Color("73818b"), Color("b6e4ec"), Color("382a27")
]
static var _finishes: Dictionary[int, StandardMaterial3D] = {}


static func finish(id: int) -> StandardMaterial3D:
	if id in _finishes:
		return _finishes[id]
	var mat := StandardMaterial3D.new()
	mat.albedo_color = TINT[id]
	mat.roughness = 0.9
	if id == 5:
		mat.metallic = 0.83
		mat.roughness = 0.37
	elif id == 6:
		mat.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
		mat.albedo_color.a = 0.46
		mat.roughness = 0.12
		mat.cull_mode = BaseMaterial3D.CULL_DISABLED
	_finishes[id] = mat
	return mat


static func _dust_mesh() -> QuadMesh:
	var mesh := QuadMesh.new()
	var mat := StandardMaterial3D.new()
	mat.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	mat.billboard_mode = BaseMaterial3D.BILLBOARD_PARTICLES
	mat.vertex_color_use_as_albedo = true
	var fade := GradientTexture2D.new()
	fade.fill = GradientTexture2D.FILL_RADIAL
	fade.fill_from = Vector2(0.5, 0.5)
	fade.fill_to = Vector2(1.0, 0.5)
	fade.width = 32
	fade.height = 32
	fade.gradient = Gradient.new()
	fade.gradient.colors = PackedColorArray([Color(1, 1, 1, 0.4), Color(1, 1, 1, 0)])
	mat.albedo_texture = fade
	mesh.material = mat
	return mesh


static var _dust: QuadMesh
static var _chips: Dictionary[int, BoxMesh] = {}


static func burst(parent: Node3D, at: Vector3, id: int, radius: float, count: int, dust: bool,
		axis: Vector3 = Vector3.UP, strength: float = 0.0) -> void:
	var emitter := CPUParticles3D.new()
	emitter.emitting = false
	emitter.one_shot = true
	emitter.explosiveness = 0.92
	emitter.amount = count
	emitter.lifetime = (0.78 + strength * 1.12) if dust else (0.54 + strength * .44)
	# All emitters are stationary. Set the transform before entering the
	# tree so the first particle batch starts on the fracture plane.
	emitter.local_coords = true
	emitter.position = parent.to_local(at)
	emitter.spread = lerpf(104.0, 68.0, strength)
	emitter.direction = (parent.global_basis.inverse() * axis).normalized() if not axis.is_zero_approx() else Vector3.UP
	emitter.gravity = Vector3.DOWN * (0.6 if dust else 9.81)
	emitter.initial_velocity_min = 0.6 + strength * 1.4
	emitter.initial_velocity_max = (1.8 + strength * 3.2) if dust else (4.0 + strength * 3.0)
	emitter.scale_amount_min = radius * (0.36 if dust else 0.025)
	emitter.scale_amount_max = radius * (0.85 + strength * 1.1 if dust else 0.13)
	if strength > 0:
		emitter.emission_shape = CPUParticles3D.EMISSION_SHAPE_SPHERE
		emitter.emission_sphere_radius = radius * .55
	emitter.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	if dust:
		if not _dust:
			_dust = _dust_mesh()
		emitter.mesh = _dust
		emitter.color_ramp = Gradient.new()
		var tint: Color = TINT[id].lightened(.28 * strength)
		emitter.color_ramp.colors = PackedColorArray([tint, Color(tint, 0)])
	else:
		if id not in _chips:
			var chip := BoxMesh.new()
			chip.size = Vector3(1.8, .26, .17) if id in [2, 7] else Vector3(1.0, 0.64, 0.44)
			chip.material = finish(id)
			_chips[id] = chip
		emitter.mesh = _chips[id]
		emitter.particle_flag_rotate_y = true
		emitter.angle_min = -180.0
		emitter.angle_max = 180.0
		emitter.angular_velocity_min = -360.0
		emitter.angular_velocity_max = 360.0
	emitter.finished.connect(emitter.queue_free)
	parent.add_child(emitter)
	emitter.emitting = true


## Draw the particle pipelines once behind a loading screen to keep their
## first shader compilation away from interactive edits. Free this node
## before revealing the viewport.
static func warm_up(camera: Camera3D) -> Node3D:
	var holder := Node3D.new()
	camera.add_child(holder)
	for id in [1, 5, 6]:
		var point := camera.to_global(Vector3(0, 0, -2))
		burst(holder, point, id, 0.1, 1, false)
		if id == 1:
			burst(holder, point, id, 0.1, 1, true)
	return holder
