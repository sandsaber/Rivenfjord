extends Node3D
## Render the exact selected masks with the existing cube instance layout.
const SkyRig = preload("res://art/atmosphere.gd")
const Art = preload("res://tools/town_art.gd")
var camera := Camera3D.new()
var view_mesh := MultiMeshInstance3D.new()
var quad := QuadMesh.new()


func setup() -> void:
	var sky := SkyRig.new()
	add_child(sky)
	sky.setup(true)
	sky.water.position.y = .045
	add_child(camera)
	camera.current = true
	camera.fov = 43.
	var mat := ShaderMaterial.new()
	mat.shader = Shader.new()
	mat.shader.code = """
shader_type spatial;
uniform vec3 palette[10];
varying vec3 paint;
varying float lamp;
void vertex() {
	int cell = int(INSTANCE_CUSTOM.x);
	int n = int(INSTANCE_CUSTOM.w);
	int id = int(INSTANCE_CUSTOM.z);
	int tone = (cell*17+(cell/n)*13+cell/(n*n)*7)%5;
	paint = palette[clamp(id,0,9)]*(1.0-0.058*float(tone));
	lamp = float(id==6);
}
void fragment() {
	ALBEDO = paint;
	EMISSION = paint*lamp*1.65;
	ROUGHNESS = 0.83;
}
"""
	var colours := PackedVector3Array()
	for hex in ["000000","626177","68986a","e2c29c","fff4d0","187379","ffb82e","ca4533","433444","9b563b"]:
		var c := Color(hex).srgb_to_linear()
		colours.append(Vector3(c.r,c.g,c.b))
	mat.set_shader_parameter("palette",colours)
	quad.material = mat
	add_child(view_mesh)
	view_mesh.transform = Transform3D(Basis.IDENTITY.scaled(Vector3.ONE*.2),Vector3(-6.4,0,-6.4))
	var landscape := Art.new()
	var rng := RandomNumberGenerator.new()
	rng.seed = 4399
	for dir in [-1,1]:
		for i in 12:
			var p := Vector3(dir*(8.4+rng.randf()*1.7),-.54,i*.86-4.8)
			landscape.box(p,Vector3(5.8,1.48,2.1),Art.STONE)
			landscape.box(p+Vector3.UP*.74,Vector3(5.74,.22,2.),Color("628d59"))
			if i%2==0:
				var pos := p+Vector3(dir*.5,1.35,0)
				landscape.box(pos,Vector3(.32,1.5,.32),Art.BEAM)
				for k in 5:
					var d := 1.65-.26*k
					landscape.box(pos+Vector3.UP*(.42+.41*k),Vector3(d,.58,d),Color("2b6255").lightened(.05*k))
	for i in 18:
		var x := i*4.-34.
		var h := rng.randf_range(3.,11.)
		for j in 6:
			landscape.box(Vector3(x,h*.1*j,-29.-5.*sin(i)),Vector3(8.-j,h*(1.-j*.09),9.-j),
				Color("66798c").lightened(.055*j))
	var paint := StandardMaterial3D.new()
	paint.vertex_color_use_as_albedo = true
	paint.vertex_color_is_srgb = true
	var islands := MeshInstance3D.new()
	islands.mesh = landscape.finish()
	islands.material_override = paint
	add_child(islands)
	view(0)


func draw_faces(records: PackedFloat32Array) -> void:
	var mesh := MultiMesh.new()
	mesh.transform_format = MultiMesh.TRANSFORM_3D
	mesh.use_custom_data = true
	mesh.mesh = quad
	mesh.instance_count = records.size()/16
	mesh.custom_aabb = AABB(Vector3.ZERO,Vector3.ONE*64)
	mesh.buffer = records
	view_mesh.multimesh = mesh


func view(t: int) -> void:
	var approach := smoothstep(0.,104.,t)-smoothstep(122.,182.,t)
	var bridge := smoothstep(174.,238.,t)-smoothstep(300.,390.,t)
	var yaw := lerpf(.55,-.56,smoothstep(0.,376.,t))
	var target := Vector3(0,4.16,0).lerp(Vector3(0,2.75,2.71),approach).lerp(Vector3(0,2.96,0),bridge)
	var radius := 20.8-approach*6.2-bridge*3.6
	camera.position = target+Vector3(sin(yaw)*radius,6.1-approach*5.2-bridge*3.35,cos(yaw)*radius)
	camera.look_at(target)
