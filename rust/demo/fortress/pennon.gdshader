shader_type spatial;
render_mode cull_disabled;

void vertex() {
	// The spar lies at u=0. Distort the two tails independently at the fly.
	float p = UV.x * 8.0 - TIME * 3.8 + MODEL_MATRIX[3].x;
	VERTEX.z += UV.x * (.32 * sin(p) + .13 * sin(2.2 * p + 1.8 * UV.y));
	VERTEX.y += UV.x * (.18 * cos(p + UV.y) - .17);
	NORMAL.x -= .55 * UV.x * cos(p);
}

void fragment() {
	vec2 q = abs(UV - vec2(.32, .5));
	float diamond = q.x * 1.92 + q.y;
	float border = max(step(.43, q.y), 1.0 - step(.04, UV.x));
	float mark = max(1.0 - step(.049, abs(diamond - .27)), 1.0 - step(.088, diamond));
	mark = max(mark, (1.0 - step(.042, q.y)) * step(.43, UV.x));
	ALBEDO = mix(vec3(.78, .034, .012), vec3(1., .79, .37), max(mark, border));
	ROUGHNESS = .91;
	if (!FRONT_FACING) {
		NORMAL = -NORMAL;
	}
}
