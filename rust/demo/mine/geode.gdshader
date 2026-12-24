shader_type spatial;
render_mode cull_disabled;
varying vec3 local_position;

void vertex() {
	local_position = VERTEX;
}

void fragment() {
	float inner = 1.-abs(dot(normalize(NORMAL),normalize(VIEW)));
	float stria = pow(abs(sin(local_position.y*7.0+local_position.x*2.7)),18.);
	vec3 mineral = pow(COLOR.rgb,vec3(2.2));
	ALBEDO = mineral*.58;
	ROUGHNESS = .18;
	METALLIC = .22;
	EMISSION = mineral*(.55+1.6*UV.x+inner*inner+.29*stria) + vec3(.38,.62,.65)*pow(UV.x,8.);
}
