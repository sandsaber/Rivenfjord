shader_type spatial;
render_mode cull_disabled, unshaded;
varying vec3 plumage;
void vertex() {
	float t = TIME + MODEL_MATRIX[3].x * 0.13;
	float beat = smoothstep(0.35,0.94,sin(1.7*t))*sin(t*12.);
	VERTEX.y += beat*.64*abs(VERTEX.x);
	plumage = mix(vec3(1.,.945,.84),vec3(.055,.107,.157),smoothstep(.59,.82,abs(VERTEX.x)));
}
void fragment() {
	ALBEDO = plumage;
}
