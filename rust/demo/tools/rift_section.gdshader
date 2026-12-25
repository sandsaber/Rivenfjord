shader_type spatial;
render_mode unshaded;
uniform float seconds;
varying vec3 world;
varying float depth;
void vertex() {
    world = (MODEL_MATRIX * vec4(VERTEX, 1.)).xyz;
    depth = (.5 - VERTEX.y) * length(MODEL_MATRIX[1].xyz);
}
void fragment() {
    // Peel the front of the liquid away to expose the live rigid bodies.
    if (world.y < 7.5 && world.x < 23. && world.z > 1.51) { discard; }
    float ripple = sin(19.*world.y + 6.*seconds + sin(5.*world.x));
    float foam = 1.-smoothstep(.004,.045,depth);
    vec3 surface = world.x > 23. && world.y < 6. ? vec3(.06,.68,.39) : vec3(.015,.55,.88);
    ALBEDO = surface*(.32+.51*exp(-depth*1.7)+.09*ripple)+foam*vec3(.46,.51,.49);
}
