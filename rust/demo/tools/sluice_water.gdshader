shader_type spatial;
render_mode cull_disabled, specular_schlick_ggx;

uniform float clock;
uniform bool jet;
uniform float spread = -1.0;
uniform bool drift;
uniform vec3 cargo0;
uniform vec3 cargo1;
uniform vec3 cargo2;
uniform vec3 cargo3;
uniform vec3 impact0;
uniform vec3 impact1;
uniform vec3 impact2;

float wake(vec2 p, vec3 hit) {
    float r = length(p - hit.xy);
    return hit.z * exp(-1.35*r) * (0.5 + 0.5*cos(24.0*r - 12.0*clock));
}
varying vec3 world;
varying float face_y;

void vertex() {
    face_y = NORMAL.y;
    world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
    vec2 p = world.xz;
    float t = clock;
    float a = sin(6.7 * p.x + 3.9 * p.y - t * 3.2);
    float b = cos(4.0 * p.x - 10.1 * p.y + t * 4.5);
    float ripple = sin(19.0 * length(p-vec2(0.35,1.35)) - 10.0*t);
    float wave = sin(19.0*p.y + sin(p.x*11.+t)*2.-t*3.);
    float shine = .43*smoothstep(1.65, 2.7, a + .6*b + .55*ripple + .53*wave);
    vec3 tint = mix(vec3(.009,.12,.19), vec3(.03,.34,.39), .42+.13*a+.1*b+.12*wave);
    float wet = 1.0;
    if (spread >= 0.0) {
        if (face_y < -0.5) {
            discard;
        }
        // Feather the leading edge of the first shallow sheet on dry boards.
        float distance_to_jet = 10.0;
        if (impact0.z > 0.0) { distance_to_jet = min(distance_to_jet, length(p-impact0.xy)); }
        if (impact1.z > 0.0) { distance_to_jet = min(distance_to_jet, length(p-impact1.xy)); }
        if (impact2.z > 0.0) { distance_to_jet = min(distance_to_jet, length(p-impact2.xy)); }
        if (spread < 8.0) {
            wet = 1.0 - smoothstep(spread-.15, spread+.1, distance_to_jet + .08*wave);
        }
        if (face_y > 0.5) {
            float rings = wake(p, impact0) + wake(p, impact1) + wake(p, impact2);
            if (drift) {
                rings += .56*(wake(p,cargo0)+wake(p,cargo1)+wake(p,cargo2)+wake(p,cargo3));
            }
            shine = min(1.0, shine + rings*(.62 + .18*a));
        } else {
            shine *= .22;
            tint *= vec3(.6,.72,.86);
        }
    }
    if (jet) {
        float streak = sin(129.0*UV.x+2.6*sin(UV.y*9.0 - t*12.5)+t+3.*wave);
        float mist = sin(52.*UV.y-31.*t+6.*streak);
        shine = .16+.22*smoothstep(.58,.98,streak) + .36*UV.y+.11*mist;
    }
    ALBEDO = mix(tint, vec3(.61,.95,1.),shine);
    EMISSION = .20*ALBEDO;
    ROUGHNESS = .18;
    METALLIC = .14;
    ALPHA = jet ? .76 : (drift ? .64 : .82)*wet;
}
