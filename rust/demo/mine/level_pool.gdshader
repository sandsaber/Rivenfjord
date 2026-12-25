shader_type spatial;
render_mode depth_prepass_alpha;
uniform sampler2D levels : filter_linear, repeat_disable;
uniform vec3 deep : source_color;
uniform float seconds;
varying vec3 local;
varying float edge;
varying float depth;
varying float speed;

void vertex() {
	vec2 cell = (VERTEX.xz + vec2(8.,3.75)) / vec2(16.,6.);
	vec4 water = textureLod(levels, clamp(cell,vec2(1.5,4.5)/vec2(32.,12.),vec2(30.5,10.5)/vec2(32.,12.)),0.);
	depth = water.g;
	speed = min(length(water.ba),2.);
	edge = VERTEX.y+.5;
	float wave = sin(4.*VERTEX.x+seconds*2.)*cos(5.*VERTEX.z+seconds*3.1);
	VERTEX.y = edge*max(.001,depth+wave*min(.02+.025*speed,depth*.14));
	local = VERTEX;
}



float noise2(vec2 p) {
	vec2 f = fract(p);
	f = f*f*(3.-2.*f);
	vec2 i = floor(p);
	vec4 k = dot(i,vec2(1.,57.))+vec4(0.,1.,57.,58.);
	vec4 h = fract(sin(k)*437.13);
	return mix(mix(h.x,h.y,f.x),mix(h.z,h.w,f.x),f.y);
}

void fragment() {
	if (depth<.004) discard;
	vec2 p = local.xz*vec2(2.6,6.1)+local.y*vec2(.4,4.);
	float a = noise2(p+vec2(seconds*.68,sin(p.x*.62+seconds)));
	float b = noise2(p*2.43+vec2(-.37,.91)*seconds+2.6*a);
	float lace = 1.-smoothstep(.0,.09,abs(a*.58+b*.42-.47));
	float rim = smoothstep(.91,1.,edge);
	float foam = rim*(.04+lace*.25+.16*speed);
	vec3 tint = mix(deep,vec3(.015,.39,.53),.08+.55*edge+.25*(a-.5));
	tint = mix(tint,vec3(.61,.97,1.),foam);
	ALBEDO = tint;
	EMISSION = tint*(.4+.12*rim);
	ROUGHNESS = .31;
	ALPHA = .76+.12*rim;
}
