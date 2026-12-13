shader_type spatial;
render_mode cull_disabled, diffuse_lambert, specular_disabled;

uniform vec2 fade_range = vec2(124.0, 152.0);

void vertex() {
	// Keep wind coherent across neighboring plants. UV.x stores flexibility.
	vec3 root = MODEL_MATRIX[3].xyz;
	float distance_xz = length(root.xz - CAMERA_POSITION_WORLD.xz);
	float growth = 1.0 - smoothstep(fade_range.x, fade_range.y, distance_xz);
	if (UV.x > 0.0) {
		float phase = dot(root.xz, vec2(0.42, 0.26)) - TIME * 1.8;
		float wind = 0.07 * sin(phase) + 0.033 * sin(phase * 2.4 + root.z);
		vec2 offset = wind * UV.x * vec2(1.0, 0.3);
		// Apply the bend in world space even when plants have random yaw.
		VERTEX += transpose(mat3(MODEL_MATRIX)) * vec3(offset.x, 0.0, offset.y);
	}
	VERTEX *= growth;
	COLOR.rgb *= INSTANCE_CUSTOM.rgb;
}

void fragment() {
	// Both sides of a leaf receive the same light.
	if (!FRONT_FACING) {
		NORMAL = -NORMAL;
	}
	ALBEDO = OUTPUT_IS_SRGB ? sqrt(COLOR.rgb) : COLOR.rgb;
	ROUGHNESS = 0.94;
}
