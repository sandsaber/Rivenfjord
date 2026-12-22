shader_type spatial;
render_mode cull_disabled, specular_schlick_ggx;

uniform float clock;
uniform bool jet;
varying vec3 world;

void vertex() {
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
    if (jet) {
        float streak = sin(129.0*UV.x+2.6*sin(UV.y*9.0 - t*12.5)+t+3.*wave);
        float mist = sin(52.*UV.y-31.*t+6.*streak);
        shine = .16+.22*smoothstep(.58,.98,streak) + .36*UV.y+.11*mist;
    }
    ALBEDO = mix(tint, vec3(.61,.95,1.),shine);
    EMISSION = .20*ALBEDO;
    ROUGHNESS = .18;
    METALLIC = .14;
    ALPHA = jet ? .76 : .82;
}
