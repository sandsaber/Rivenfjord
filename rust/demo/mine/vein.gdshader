shader_type spatial;
varying vec3 cell;
void vertex() {
	cell = VERTEX;
}
void fragment() {
	float gold = step(.8,COLOR.r);
	vec3 grain = floor(cell*5.);
	float noise = fract(sin(dot(grain,vec3(3.71,7.37,11.19)))*117.3);
	vec3 color = pow(COLOR.rgb,vec3(2.2))*mix(1.,.61,gold);
	ALBEDO = color*(.68+.37*noise);
	METALLIC = gold*.32;
	ROUGHNESS = mix(.94,.56,gold);
	EMISSION = gold*color*(.18+.48*step(.93,noise));
}
