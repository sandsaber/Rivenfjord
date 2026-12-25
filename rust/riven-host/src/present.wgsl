@group(0) @binding(0) var frame: texture_2d<f32>;
@group(0) @binding(1) var linear_filter: sampler;

struct Screen {
    @builtin(position) clip: vec4f,
    @location(0) uv: vec2f,
}

@vertex
fn vs(@builtin(vertex_index) i: u32) -> Screen {
    let uv=vec2f(f32((i<<1u)&2u),f32(i&2u));
    return Screen(vec4f(uv*vec2f(2.0,-2.0)+vec2f(-1.0,1.0),0.0,1.0),uv);
}

@fragment
fn fs(s:Screen) -> @location(0) vec4f {
    return textureSample(frame,linear_filter,s.uv);
}

@fragment
fn srgb(s:Screen) -> @location(0) vec4f {
    let rgb=textureSample(frame,linear_filter,s.uv).rgb;
    return vec4f(select(pow((rgb+0.055)/1.055,vec3f(2.4)),rgb/12.92,rgb<=vec3f(0.04045)),1.0);
}
