shader_type spatial;
render_mode cull_disabled, specular_schlick_ggx;

uniform sampler2D height_field : filter_linear, repeat_disable;
uniform float clock;
uniform bool cut_face = false;
varying vec2 field_uv;
varying float water_level;
varying float turbulence;
varying float section_height;

float height_at(vec2 p) {
	vec2 rg = texture(height_field, p).rg;
	return 2.0 * dot(rg, vec2(256.0/257.0, 1.0/257.0));
}

void vertex() {
	field_uv = VERTEX.xz / vec2(8.0, 4.0) + 0.5;
	water_level = height_at(field_uv);
	turbulence = texture(height_field, field_uv).b;
	vec2 p = field_uv * vec2(8.0, 4.0);
	float ripple = sin(17.0*p.x + 7.0*p.y - 9.0*clock) * cos(10.0*p.y + 3.0*clock);
	section_height = cut_face ? VERTEX.y : 1.0;
	VERTEX.y = (water_level + 0.004 + 0.008*smoothstep(0.01, 0.08, water_level)*ripple)*section_height;
}

void fragment() {
	if (water_level < 0.008) {
		discard;
	}
	vec2 p = field_uv*vec2(8.0, 4.0);
	float ribbons = sin(25.0*p.y + 0.85*sin(5.8*p.x - 4.0*clock) + 0.7*cos(2.0*p.x - 2.1*clock));
	float folds = sin(12.0*p.x + 15.0*p.y - 13.0*clock) + 0.52*sin(26.0*p.x - 18.0*p.y - 20.0*clock);
	float flecks = smoothstep(1.52, 2.28, folds + 0.83*ribbons);
	float relief = max(abs(dFdx(water_level)), abs(dFdy(water_level)));
	float breaking = clamp(turbulence*1.3 + 10.0*relief, 0.0, 1.0);
	float foam = flecks * (0.18 + 0.68*breaking);
	float edge = 1.0 - smoothstep(0.012, 0.06, water_level);
	float fresnel = pow(1.0 - abs(dot(normalize(NORMAL), normalize(VIEW))), 2.5);
	float deep = smoothstep(0.015, 0.94, water_level);
	vec3 tint = mix(vec3(0.015, 0.30, 0.31), vec3(0.012, 0.114, 0.23), deep);
	tint += 0.021*ribbons + vec3(0.04, 0.18, 0.20)*fresnel;
	ALBEDO = mix(tint, vec3(0.57, 0.95, 0.91), foam + 0.11*edge);
	EMISSION = ALBEDO*(0.20 + 0.28*foam);
	ROUGHNESS = 0.26;
	SPECULAR = 0.34;
	ALPHA = clamp(0.57 + 0.18*deep + 0.15*foam + 0.08*fresnel - 0.3*edge, 0.0, 0.94);
	if (cut_face) {
		float meniscus = smoothstep(0.86, 1.0, section_height);
		ALBEDO *= 0.58 + 0.37*meniscus;
		ALPHA *= 0.36 + 0.24*meniscus;
	}
}
