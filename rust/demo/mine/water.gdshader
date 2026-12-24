shader_type spatial;
render_mode cull_disabled;
uniform float seconds;
varying vec2 point;

void vertex() {
	point = VERTEX.xz;
	VERTEX.y += .038*sin(seconds*1.7+point.x*1.3)*sin(point.y*1.6-seconds);
}

void fragment() {
	float wave = sin(point.x*3.1+seconds+cos(point.y*2.2-seconds*.64))+sin(point.y*4.8+seconds);
	float rim = pow(1.-abs(dot(NORMAL,VIEW)),3.);
	NORMAL = normalize(NORMAL+vec3(.12*sin(point.y*6.2+seconds),.06*wave,.075*cos(point.x*6.7-seconds)));
	ALBEDO = mix(vec3(.008,.066,.094),vec3(.028,.31,.32),rim);
	ROUGHNESS = .18;
	METALLIC = .18;
	EMISSION = vec3(.009,.17,.23)*(.25+.55*rim+.27*smoothstep(1.76,2.,wave));
}
