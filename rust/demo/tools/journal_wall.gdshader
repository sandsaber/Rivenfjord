shader_type spatial;
uniform bool free_span = false;
varying vec3 local;
void vertex() { local = VERTEX; }
void fragment() {
	vec3 d = abs(fract(local)-0.5);
	float edge = max(min(d.x,d.y),max(min(d.x,d.z),min(d.y,d.z)));
	float grain = fract(sin(dot(floor(local*6.),vec3(3.21,6.51,9.71)))*1823.23);
	vec3 tint = pow(COLOR.rgb,vec3(2.2));
	ALBEDO = tint * (.81+.19*grain) * (1.-.55*smoothstep(.441,.493,edge));
	EMISSION = tint*step(.74,max(COLOR.r,COLOR.g))*.66;
	if (free_span) { EMISSION += vec3(.46,.055,.01); }
	ROUGHNESS = .78;
}
