shader_type spatial;
render_mode cull_back;
uniform vec3 tint : source_color;
uniform float edge_z = 8.;
varying float shade;
void vertex() {
    vec3 center = MODEL_MATRIX[3].xyz;
    if (center.z > edge_z) {
        VERTEX = vec3(0.);
    }
    float fleck = fract(sin(dot(center,vec3(31.52,18.75,97.24)))*4375.32);
    shade = (0.56 + 0.54*fleck) * (0.78 + 0.22*smoothstep(0.,2.1,center.y));
}
void fragment() {
    ALBEDO = tint * shade;
    ROUGHNESS = .91;
}
