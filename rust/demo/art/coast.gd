extends Node3D

var birds: Array[MeshInstance3D] = []
var vapor := GPUParticles3D.new()


func _ready() -> void:
	var wings := ImmediateMesh.new()
	var feather := ShaderMaterial.new()
	feather.shader = preload("res://art/gulls.gdshader")
	wings.surface_begin(Mesh.PRIMITIVE_TRIANGLES,feather)
	for sign_x in [-1,1]:
		var shoulder := Vector3(.38*sign_x,.21,-.19)
		var rear := Vector3(.36*sign_x,.20,.055)
		var tip := Vector3(.97*sign_x,.27,.15)
		var tail := Vector3(.13*sign_x,0,.37)
		for p in [Vector3(0,0,-.17),shoulder,rear, Vector3(0,0,-.17),rear,Vector3(0,0,.12),
				shoulder, tip, rear, Vector3(0,0,-.36), Vector3(.09*sign_x,.06,0), tail,
				Vector3(0,0,-.36), Vector3(0,-.08,.05), tail]:
			wings.surface_add_vertex(p)
	wings.surface_end()
	for i in 7:
		var gull := MeshInstance3D.new()
		gull.mesh = wings
		gull.extra_cull_margin = 1.0
		gull.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		add_child(gull)
		birds.append(gull)
	var motion := ParticleProcessMaterial.new()
	motion.direction = Vector3(.42,1,-.2)
	motion.gravity = Vector3(.27,.12,0)
	motion.spread = 12
	motion.initial_velocity_min = .85
	motion.initial_velocity_max = 1.3
	motion.scale_min = .3
	motion.scale_max = .65
	var fade := GradientTexture1D.new()
	fade.gradient = Gradient.new()
	fade.gradient.colors = PackedColorArray([Color(.86,.78,.70,.46),Color(.96,.93,.88,0)])
	motion.color_ramp = fade
	var grow := CurveTexture.new()
	grow.curve = Curve.new()
	grow.curve.add_point(Vector2(0,.35))
	grow.curve.add_point(Vector2(1,1))
	motion.scale_curve = grow
	vapor.process_material = motion
	vapor.position = Vector3(-2.33,20.56,-2.5)
	vapor.lifetime = 3.8
	vapor.amount = 18
	vapor.preprocess = 3.8
	vapor.visibility_aabb = AABB(-Vector3.ONE,Vector3(8,10,5))
	var cloud := SphereMesh.new()
	cloud.radial_segments = 6
	cloud.rings = 3
	cloud.radius = .94
	cloud.height = 1.88
	var material := StandardMaterial3D.new()
	material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	material.vertex_color_use_as_albedo = true
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	cloud.material = material
	vapor.draw_pass_1 = cloud
	vapor.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(vapor)


func _process(_delta: float) -> void:
	var eye := get_viewport().get_camera_3d()
	if not eye:
		return
	visible = eye.global_position.distance_squared_to(Vector3(0,15,-52)) < 230*230
	if not visible:
		return
	var t := Time.get_ticks_msec() * .001
	for i in birds.size():
		var a := t * .19 + i*.12 + .72
		var r := 22.0 + i % 3 * 3
		var bird := birds[i]
		bird.position = Vector3(r*cos(a),16+sin(t*.72+i)*1.5+i*.63,-61+r*sin(a))
		bird.rotation = Vector3(0,PI-a,-.24+.09*sin(t+i))
