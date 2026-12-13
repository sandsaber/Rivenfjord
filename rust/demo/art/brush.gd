extends Node3D
## A unit circle in local XZ, oriented to the selected surface.
var ring := MeshInstance3D.new()
var chips: Array[GPUParticles3D] = []


func _ready() -> void:
	var material := StandardMaterial3D.new()
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	material.albedo_color = Color(1.0,.90,.63,.94)
	material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	material.cull_mode = BaseMaterial3D.CULL_DISABLED
	var outline := ImmediateMesh.new()
	outline.surface_begin(Mesh.PRIMITIVE_TRIANGLES,material)
	for i in 64:
		var a := i*TAU/64
		var b := (i+1)*TAU/64
		var v := Vector3(cos(a),0,sin(a))
		var w := Vector3(cos(b),0,sin(b))
		for p in [v, w, v*.976, v*.976, w, w*.976]:
			outline.surface_add_vertex(p)
	outline.surface_end()
	ring.mesh = outline
	ring.visible = false
	ring.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(ring)
	for tint in [Color("987e60"),Color("dc854a")]:
		var dust := GPUParticles3D.new()
		dust.amount = 18
		dust.lifetime = .55
		dust.one_shot = true
		dust.explosiveness = 1.0
		dust.emitting = false
		dust.visibility_aabb = AABB(Vector3(-4,-4,-4),Vector3.ONE*8)
		var motion := ParticleProcessMaterial.new()
		motion.spread = 78
		motion.direction = Vector3.UP
		motion.initial_velocity_min = 1
		motion.initial_velocity_max = 4
		motion.angular_velocity_max = 540
		motion.scale_min = .32
		motion.scale_max = 1.1
		motion.gravity = Vector3.DOWN*10
		dust.process_material = motion
		var cube := BoxMesh.new()
		cube.size = Vector3(.105,.085,.075)
		var paint := StandardMaterial3D.new()
		paint.albedo_color = tint
		cube.material = paint
		dust.draw_pass_1 = cube
		dust.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		add_child(dust)
		chips.append(dust)


func point(hit: Dictionary, radius: float) -> void:
	ring.visible = not hit.is_empty()
	if hit.is_empty():
		return
	var normal: Vector3 = hit.normal
	var axis := Vector3.RIGHT if absf(normal.x) < .9 else Vector3.FORWARD
	var z := axis.cross(normal).normalized()
	ring.transform = Transform3D(Basis(normal.cross(z),normal,z).scaled(Vector3.ONE*radius),
			hit.position + normal*.04)


func burst(pos: Vector3, wood: bool) -> void:
	var dust := chips[int(wood)]
	dust.position = pos
	dust.restart()
