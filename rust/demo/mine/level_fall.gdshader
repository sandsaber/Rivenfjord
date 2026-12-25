shader_type spatial;
uniform float seconds;
varying vec3 world;
void vertex() {
	world = (MODEL_MATRIX*vec4(VERTEX,1.)).xyz;
}
void fragment() {
	float ripple = sin(world.x*22.+sin(2.1*world.y+seconds*6.)*1.7+world.z*18.);
	float drops = cos(world.y*18.+seconds*52.+cos(world.x*11.)*6.);
	float a = smoothstep(-1.,1.,ripple*.7+drops*.32);
	ALBEDO = mix(vec3(.008,.22,.38),vec3(.26,.65,.82),a);
	EMISSION = ALBEDO*.32;
	ROUGHNESS = .24;
}
