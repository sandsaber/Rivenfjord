shader_type spatial;
render_mode unshaded;
uniform float seconds;
varying vec3 world;
varying float depth;
varying float height;

void vertex() {
	world = (MODEL_MATRIX * vec4(VERTEX, 1.)).xyz;
	height = length(MODEL_MATRIX[1].xyz);
	depth = (.5 - VERTEX.y) * height;
}

void fragment() {
	vec3 p = world;
	float flow = sin(21.*p.y+seconds*4.2+sin(4.7*p.x+seconds))
		* sin(13.*p.y+seconds*2.7+sin(2.1*p.x));
	float edge = 1.-smoothstep(.01,.055,depth);
	float caustic = pow(abs(flow), 5.);
	vec3 deep = vec3(.009,.076,.24);
	vec3 shallow = vec3(.025,.56,.78);
	if (p.x>23. && p.y<6.) {
		deep = vec3(.015,.14,.15);
		shallow = vec3(.10,.71,.46);
	}
	vec3 tone = mix(deep,shallow,.13+.78*exp(-depth*1.6));
	float stream = (1.-smoothstep(.39,.5,abs(p.x-16.))) * step(3.9,p.y) * step(p.y,7.5);
	float streak = pow(.5+.5*sin(p.x*95.+sin(4.*p.y+seconds*12.)),4.);
	tone += vec3(.035,.17,.22) * (flow*.25 + caustic + stream*(.6+streak));
	ALBEDO = tone + edge*vec3(.39,.52,.52) + vec3(.015,.035,.075)*sin(p.x*2.+seconds);
}
