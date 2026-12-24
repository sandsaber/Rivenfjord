extends "res://tools/selection_stage.gd"
## Both schedules install the same face instances and two water levels.
const Cavern = preload("res://tools/wet_deck_stage.gd")
var cave: Cavern
var basin: MeshInstance3D
var mine := false


func arrange(underground: bool) -> void:
	mine = underground
	setup()
	if mine:
		for node in get_children():
			if node!=view_mesh and node!=camera:
				node.free()
		cave = Cavern.new()
		add_child(cave)
		cave.setup()
		view_mesh.position = Vector3(-2.4,0.,-4.4)
	else:
		basin = MeshInstance3D.new()
		var pool := BoxMesh.new()
		pool.size = Vector3(3.2,1.,2.8)
		basin.mesh = pool
		basin.position = Vector3(0.,0.,4.4)
		var water := ShaderMaterial.new()
		water.shader = Shader.new()
		water.shader.code = """
shader_type spatial;
uniform float time;
varying vec3 world;
void vertex() { world = (MODEL_MATRIX * vec4(VERTEX, 1.)).xyz; }
void fragment() {
	float ripple = sin(world.z*19.-time*6.+sin(world.x*7.))*.55
		+ cos(world.x*15.+world.z*31.-time*4.)*.35;
	ALBEDO = mix(vec3(.016,.16,.22),vec3(.11,.61,.66),.48+ripple*.29);
	ALBEDO += vec3(.32,.54,.48)*smoothstep(.76,.88,ripple);
	ROUGHNESS = .18;
}
"""
		basin.material_override = water
		add_child(basin)


func show_step(t: float, ml: int) -> void:
	var depth := ml/20000000.
	if mine:
		var heights := PackedFloat32Array()
		heights.resize(512)
		for j in 512:
			heights[j] = (33000000.-ml)/20000000. if j<320 else depth
		cave.show_tick(roundi(t*22),heights,PackedInt32Array(),false,t>=10)
		cave.camera.position = Vector3(6.-.15*t,6.1,10.6)
		cave.camera.look_at(Vector3(4.,1.02,1.9))
	else:
		basin.material_override.set_shader_parameter("time",t*.25)
		basin.scale.y = depth
		basin.position.y = depth*.5
		var focus := smoothstep(0.,6.,t)-smoothstep(10.,17.,t)
		var aim := Vector3(1.+focus*1.9,3.55,2.5)
		camera.position = aim+Vector3(8.8-t*.59,5.25,18.3-focus*4.)
		camera.look_at(aim)
