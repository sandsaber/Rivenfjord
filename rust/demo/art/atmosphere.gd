extends Node3D
## A shared noise field ties the coast, wave crests and cloud banks together.
var environment := Environment.new()
var water := MeshInstance3D.new()
var terrain_material := ShaderMaterial.new()
var lamp := OmniLight3D.new()


func setup(mobile := false) -> void:
	var noise := FastNoiseLite.new()
	noise.seed = 975
	noise.frequency = 0.021
	noise.fractal_octaves = 5
	var grain := NoiseTexture2D.new()
	grain.width = 512
	grain.height = 512
	grain.seamless = true
	grain.noise = noise
	var sky := Sky.new()
	var atmosphere := ShaderMaterial.new()
	atmosphere.shader = preload("res://art/sky.gdshader")
	atmosphere.set_shader_parameter("grain", grain)
	sky.sky_material = atmosphere
	sky.process_mode = Sky.PROCESS_MODE_QUALITY
	sky.radiance_size = Sky.RADIANCE_SIZE_64
	environment.background_mode = Environment.BG_SKY
	environment.sky = sky
	environment.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	environment.ambient_light_color = Color("b7d9ff")
	environment.ambient_light_energy = 0.60
	environment.reflected_light_source = Environment.REFLECTION_SOURCE_DISABLED
	environment.tonemap_mode = Environment.TONE_MAPPER_FILMIC
	environment.tonemap_exposure = 0.81
	environment.adjustment_enabled = true
	environment.adjustment_contrast = 1.07
	environment.adjustment_saturation = 0.99
	environment.fog_enabled = true
	environment.fog_mode = Environment.FOG_MODE_DEPTH
	environment.fog_depth_begin = 48
	environment.fog_depth_end = 342
	environment.fog_depth_curve = 1.25
	environment.fog_light_color = Color("92bbcf")
	environment.fog_sky_affect = 0.0
	var env := WorldEnvironment.new()
	env.environment = environment
	add_child(env)
	var sun := DirectionalLight3D.new()
	sun.light_energy = 1.60
	sun.light_color = Color("ffecd2")
	# Keep directional shadows on the nearby masonry. A single smaller
	# map avoids the second cascade and limits distant casters on mobile.
	if mobile:
		RenderingServer.directional_shadow_atlas_set_size(1024, true)
		RenderingServer.directional_soft_shadow_filter_set_quality(RenderingServer.SHADOW_QUALITY_HARD)
	sun.shadow_enabled = true
	sun.directional_shadow_max_distance = 42 if mobile else 100
	sun.directional_shadow_mode = DirectionalLight3D.SHADOW_ORTHOGONAL if mobile else DirectionalLight3D.SHADOW_PARALLEL_2_SPLITS
	sun.directional_shadow_split_1 = .28
	sun.shadow_bias = .055
	sun.shadow_normal_bias = 1.0
	add_child(sun)
	sun.look_at(Vector3(-0.74, -0.92, -0.47), Vector3.UP)
	terrain_material.shader = preload("res://art/land.gdshader")
	terrain_material.set_shader_parameter("grain", grain)
	var plane := PlaneMesh.new()
	# 384 m minus the 32 m snap still reaches beyond the 342 m fog.
	# Keep the ripple shader, spend fewer vertices on distant water.
	var extent := 768 if mobile else 1024
	plane.size = Vector2(extent, extent)
	plane.subdivide_depth = 96 if mobile else 180
	plane.subdivide_width = plane.subdivide_depth
	var tide := ShaderMaterial.new()
	tide.shader = preload("res://art/tide.gdshader")
	tide.set_shader_parameter("grain", grain)
	water.mesh = _to_horizon(plane)
	water.material_override = tide
	water.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(water)
	lamp.light_color = Color("ffcd8b")
	lamp.omni_range = 22
	lamp.omni_attenuation = 0.9
	lamp.light_energy = 3.2
	lamp.visible = false
	add_child(lamp)


## The plane with its rim drawn out past the far plane of the camera. All of
## the added water is in the fog, and no corner of it shows from a height.
static func _to_horizon(plane: PlaneMesh) -> ArrayMesh:
	var arrays := plane.get_mesh_arrays()
	var vertices: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
	var rim := plane.size.x * 0.5 - 0.01
	for i in vertices.size():
		var p := vertices[i]
		if absf(p.x) > rim or absf(p.z) > rim:
			vertices[i] = p * 4.0
	arrays[Mesh.ARRAY_VERTEX] = vertices
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh


func follow(eye: Vector3) -> void:
	water.position = Vector3(snappedf(eye.x, 64.0), 0.0, snappedf(eye.z, 64.0))
	lamp.position = eye
	var below := eye.y < 0.0
	environment.fog_light_color = Color("197785") if below else Color("92bbcf")
	environment.fog_depth_begin = 0 if below else 48
	environment.fog_depth_end = 21 if below else 342
	environment.fog_sky_affect = 1.0 if below else 0.0


func set_depth(strength: float) -> void:
	environment.ambient_light_energy = lerpf(.60, .12, strength)


func add_cave_lights() -> void:
	for p in [Vector3(-52,7,-22), Vector3(-68,8,-37), Vector3(-84,7,-33)]:
		var light := OmniLight3D.new()
		light.light_color = Color("55e4f2")
		light.position = p
		light.omni_range = 10.0
		light.light_energy = 2.8
		add_child(light)
		var crystal := StandardMaterial3D.new()
		crystal.albedo_color = Color("2294ac")
		crystal.emission_enabled = true
		crystal.emission = Color("2397a8")
		crystal.emission_energy_multiplier = .65
		for i in 5:
			var shard := MeshInstance3D.new()
			var shape := CylinderMesh.new()
			shape.radial_segments = 5
			shape.rings = 0
			shape.bottom_radius = .38 if i == 0 else .19
			shape.top_radius = .025
			shape.height = 3.8 if i == 0 else 1.5 + .18*i
			shard.mesh = shape
			shard.material_override = crystal
			shard.position = p + Vector3(cos(i*2.7)*.63, -2.55 + shape.height*.5, sin(i*2.7)*.63)
			shard.rotation = Vector3(.35*sin(i),i,-.44*cos(i))
			add_child(shard)
