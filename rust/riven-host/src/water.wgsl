// The core owns volumes and face velocities. Reconstruct a shared corner
// once per vertex from adjacent wet samples, never spanning a dry cell.
struct View {
    projection: mat4x4f,
    eye: vec4f,
    motion: vec4f,
    selected: vec4f,
    roofs: vec4f,
}
@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<storage, read> levels: array<vec4f>;

struct Surface {
    @builtin(position) clip: vec4f,
    @location(0) point: vec3f,
    @location(1) flow: vec3f,
    @location(2) slope: vec2f,
}

fn sample_cell(p: vec2i) -> vec4f {
    if any(p < vec2i(0)) || p.x>=32 || p.y>=128 { return vec4f(0.0); }
    return levels[p.y*32+p.x];
}

@vertex
fn vs(@builtin(vertex_index) vertex:u32, @builtin(instance_index) index:u32) -> Surface {
    let offsets = array<vec2i,6>(vec2i(0,0),vec2i(0,1),vec2i(1,1),
                                  vec2i(0,0),vec2i(1,1),vec2i(1,0));
    if levels[index].y<0.002 {
        return Surface(vec4f(2.0,2.0,2.0,1.0),vec3f(0.0),vec3f(0.0),vec2f(0.0));
    }
    let corner=vec2i(i32(index)%32,i32(index)/32)+offsets[vertex];
    let a=sample_cell(corner-vec2i(1,1));
    let b=sample_cell(corner-vec2i(0,1));
    let c=sample_cell(corner-vec2i(1,0));
    let d=sample_cell(corner);
    let count=dot(vec4f(1.0),step(vec4f(0.002),vec4f(a.y,b.y,c.y,d.y)));
    let mean=(a+b+c+d)/max(count,1.0);
    let p=vec2f(corner)*0.4;
    let t=view.roofs.z;
    let wave=sin(p.x*4.3+t*2.7)*cos(p.y*6.2-t*3.1);
    let height=mean.x+min(0.018,mean.y*0.15)*(1.0+0.6*wave);
    let pos=vec3f(p.x,height,p.y);
    let grad=vec2f(b.x+d.x-a.x-c.x,c.x+d.x-a.x-b.x)*1.25;
    return Surface(view.projection*vec4f(pos,1.0),pos,mean.yzw,grad);
}

fn noise(p:vec2f)->f32 {
    let cell=floor(p);
    let f=smoothstep(vec2f(0.0),vec2f(1.0),fract(p));
    let seed=dot(cell,vec2f(1.0,57.0));
    let h=fract(sin(seed+vec4f(0.0,1.0,57.0,58.0))*437.13);
    return mix(mix(h.x,h.y,f.x),mix(h.z,h.w,f.x),f.y);
}

@fragment
fn fs(s:Surface)->@location(0) vec4f {
    let depth=s.flow.x;
    let velocity=s.flow.yz;
    let speed=length(velocity);
    let dir=velocity/max(0.45,speed);
    let p=s.point.xz;
    let t=view.roofs.z;
    let phase=t*0.88;
    let q=p*vec2f(5.2,8.0)+0.54*vec2f(sin(p.y*3.3+t),cos(p.x*5.2-t));
    let a=noise(q-2.0*dir*fract(phase));
    let b=noise(q-2.0*dir*fract(phase+0.5));
    let fine=noise(2.5*q-dir*1.1*t);
    let ripple=0.76*mix(a,b,abs(fract(phase)*2.0-1.0))+0.24*fine;
    let agitation=clamp(length(s.slope)+speed*0.24,0.0,1.0);
    let n=normalize(vec3f(-s.slope.x+0.19*(ripple-0.5),1.0,
                          -s.slope.y+0.07*sin(2.4*q.y+q.x-t*3.0+ripple*4.0)));
    let eye=view.eye.xyz-s.point;
    let rim=pow(1.0-clamp(abs(dot(n,normalize(eye))),0.0,1.0),3.0);
    let foam=clamp(agitation*smoothstep(0.56,0.84,ripple)
                   +0.45*(1.0-smoothstep(0.01,0.14,depth))*(0.3+ripple),0.0,1.0);
    let local=p-6.4*floor(p/6.4)-3.2;
    let light=vec3f(sign(local.x)*1.55-local.x,2.42-s.point.y,0.19-local.y);
    let spec=pow(max(0.0,dot(n,normalize(normalize(light)+normalize(eye)))),32.0);
    var water=mix(vec3f(0.035,0.49,0.55),vec3f(0.01,0.105,0.22),smoothstep(0.04,1.6,depth));
    water+=vec3f(0.12,0.24,0.38)*(rim+ripple*0.34)+spec*vec3f(1.0,0.73,0.4);
    let glint=sin(q.y*4.4-2.8*t+q.x+5.0*ripple);
    water+=vec3f(0.26,0.42,0.48)*smoothstep(0.85,1.0,glint)*smoothstep(0.51,0.82,ripple);
    water=mix(water,vec3f(0.75,0.98,1.0),foam);
    water=mix(water,vec3f(0.052,0.081,0.151),smoothstep(5.5,14.0,length(eye)));
    return vec4f(water,clamp(0.35+0.74*depth+foam+0.33*rim,0.3,0.97));
}
