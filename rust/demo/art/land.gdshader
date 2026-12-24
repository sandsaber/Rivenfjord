shader_type spatial;
render_mode diffuse_lambert, specular_disabled;
instance uniform int u_transition_mask = 0;
uniform bool underground = false;
uniform sampler2D grain : repeat_enable, filter_linear_mipmap;
varying vec3 world;
varying vec3 slope;

void vertex() {
	// Transvoxel supplies a second position and three packed face selectors.
	int bits = floatBitsToInt(CUSTOM0.w);
	int side = (bits >> 16) & 255;
	int edge = (bits >> 8) & 63;
	if ((bits & u_transition_mask & 63) != 0 && (edge & ~u_transition_mask) == 0) {
		VERTEX = CUSTOM0.xyz;
	}
	if (side != 0 && (side & u_transition_mask) == 0) { VERTEX = vec3(0.0); }
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	slope = normalize(MODEL_NORMAL_MATRIX * NORMAL);
}

float segment(vec2 v, vec2 a, vec2 b) {
	vec2 d = b - a;
	return length(v - a - d * clamp(dot(v - a, d) / dot(d, d), 0.0, 1.0));
}

void fragment() {
	vec3 p = world;
	vec3 face = normalize(cross(dFdx(p), dFdy(p)));
	face *= sign(dot(face, slope));
	vec3 n = normalize(mix(slope,face,0.64));
	NORMAL = (VIEW_MATRIX * vec4(n,0.0)).xyz;
	vec2 uv = p.xz + p.y * vec2(.37, .82);
	float patches = texture(grain, uv * .006).r;
	float detail = texture(grain, uv * .092).r;
	float moss = smoothstep(.60,.82, n.y + patches*.16 + detail*.14 - .145);
	float drift = 5.0*patches + 1.5*detail;
	float sheet = floor((p.y + slope.x*1.1 + drift*.55 + p.x*.13 + p.z*.08)*.71);
	float strata = fract(sheet * .618);
	vec3 stone = mix(vec3(.084,.093,.13), vec3(.385,.31,.255), .59*patches + .28*strata + .13*detail);
	stone *= .80 + .32 * smoothstep(.01,.52,n.y) + .13*detail;
	vec3 turf = mix(vec3(.052,.15,.104), vec3(.57,.59,.114), smoothstep(.21,.80,patches*.73+detail*.27));
	turf = mix(turf,vec3(.51,.302,.073),smoothstep(.59,.85,texture(grain,p.xz*.011).r)*.86);
	vec3 color = mix(stone,turf,moss);
	float path = min(segment(p.xz,vec2(0.,3.8),vec2(0.,7.)),segment(p.xz,vec2(0.,7.),vec2(10.,7.)));
	path = min(path,segment(p.xz,vec2(-7.,-4.),vec2(-32.,-25.)));
	float trail = 1.0-smoothstep(.35,1.14,path+detail*.46);
	color = mix(color,vec3(.49,.29,.118)*(.6+detail*.67),trail * moss);
	color = mix(color,vec3(.63,.53,.31)*(.65+.7*detail), (1.0-smoothstep(.35,2.4,p.y+patches*.9))*smoothstep(.40,.81,n.y));
	color *= mix(vec3(.39,.46,.54),vec3(1.),smoothstep(.03,.73,p.y));
	float axis = -25.0 - 15.0 * smoothstep(47.0,94.0,-p.x);
	float cavern = smoothstep(32.,46.,-p.x) * (1.-smoothstep(102.,114.,-p.x)) * (1.-smoothstep(9.,14.,abs(p.z-axis))) * (1.-smoothstep(11.,18.,p.y));
	color = mix(color,stone*vec3(.39,.55,.73) + .035*vec3(patches,detail,detail),cavern);
	float snow = smoothstep(56.,69.,p.y + drift + 18.*(n.y-.62));
	color = mix(color,vec3(.79,.88,.92), snow * smoothstep(.08,.51,n.y));
	float house = length(max(abs(p.xz)-vec2(4.,3.), vec2(0.)));
	color *= mix(.5,1.,smoothstep(.0,1.6,house));
	if (underground) {
		// Follow the bedding through the walls and the roof of a passage.
		float bed = p.y*1.83 + dot(p.xz,vec2(.24,-.31)) + 2.4*patches + detail*.32;
		float layer = fract(floor(bed)*.618);
		float seam = smoothstep(.015,.095,abs(fract(bed)-.5));
		float grit = texture(grain,uv*.32).r;
		vec3 rock = mix(vec3(.067,.080,.12),vec3(.31,.245,.21),layer*.56+patches*.36);
		rock *= (.60+.48*detail+.30*grit)*(.72+.28*seam);
		float dust = smoothstep(.6,.95,n.y);
		color = mix(rock,vec3(.27,.22,.19)*(.65+.65*grit),dust);
		ROUGHNESS = .65 + .32*detail;
	} else {
		ROUGHNESS = 1.;
	}
	ALBEDO = color * (.84 + .32*detail);
}
