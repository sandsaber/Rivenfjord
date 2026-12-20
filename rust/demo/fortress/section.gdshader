shader_type spatial;
render_mode unshaded, fog_disabled, shadows_disabled, depth_draw_never;

// A temporary overlay in model space. Adjacent tiles share the same
// section and seed, regardless of the exterior UV chart or material.
uniform vec3 centre;
uniform vec2 axis;
uniform float strain;
uniform float phase;
varying vec3 local_point;
varying float slope;

void vertex() {
	local_point = VERTEX;
	slope = abs(NORMAL.y);
}

float noise1(float x) {
	float k = floor(x);
	float a = fract(sin(k * 13.18 + phase) * 4521.7);
	float b = fract(sin((k + 1.0) * 13.18 + phase) * 4521.7);
	return mix(a, b, fract(x)) - 0.5;
}

void fragment() {
	vec3 v = local_point - centre;
	float side = dot(v.xz, axis);
	float s = dot(v.xz, vec2(axis.y, -axis.x)) + side * 0.37;
	float h = v.y - 0.08 + 0.055 * side;
	// On the exposed bed an elevation contour would cover the entire
	// horizontal face. Run the fissure outwards instead.
	if (slope > 0.65) {
		if (abs(v.y) > 0.45) { discard; }
		h = s - side * 0.22;
		s = side;
	}
	float ridge = h + noise1(s * 2.8) * 0.31 + noise1(s * 10.0) * 0.095;
	float branch = abs(fract(s * 0.79 + h * 0.48 + phase + noise1(h * 6.0) * 0.09) - 0.5);
	float reach = 0.42 + strain * 3.9;
	float d = abs(ridge);
	if (abs(h) < 0.18 + strain * 0.62 && abs(s) < reach * 0.9) {
		d = min(d, branch * 2.8 + abs(h) * 0.06);
	}
	float width = mix(0.012, 0.087, strain) * (1.0 - smoothstep(reach * 0.75, reach, abs(s)));
	float aa = clamp(fwidth(d), 0.003, 0.045);
	if (width <= 0.0 || d > width + aa) { discard; }
	ALBEDO = mix(vec3(0.017, 0.009, 0.006), vec3(0.39, 0.26, 0.14), smoothstep(width * 0.68, width, d));
	ALPHA = (1.0 - smoothstep(width, width + aa, d)) * (0.65 + 0.35 * strain);
}
