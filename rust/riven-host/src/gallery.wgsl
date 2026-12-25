struct View {
    projection: mat4x4f,
    eye: vec4f,
    motion: vec4f,
}
@group(0) @binding(0) var<uniform> view: View;

struct Varying {
    @builtin(position) clip: vec4f,
    @location(0) p: vec3f,
    @location(1) n: vec3f,
    @location(2) tint: vec3f,
    @location(3) kind: f32,
}

@vertex
fn vs(@location(0) pos: vec3f, @location(1) normal: vec3f,
      @location(2) color: vec3f, @location(3) kind: f32) -> Varying {
    var p = pos;
    if kind == 4.0 { p.z += view.motion.x; }
    return Varying(view.projection * vec4f(p,1.0), p, normal, color, kind);
}

fn lamp(p: vec3f, n: vec3f, side: f32) -> vec3f {
    let v = vec3f(side*1.4,1.69,-0.58) - p;
    let flame = 1.0 + 0.027*sin(view.motion.y*0.17+side);
    return vec3f(1.0,0.64,0.32)*flame*(0.24+max(0.0,dot(n,normalize(v))))/(0.22+dot(v,v)*0.84);
}

@fragment
fn fs(input: Varying) -> @location(0) vec4f {
    let p=input.p;
    let n=normalize(input.n);
    let lamp_light=lamp(p,n,1.0)+lamp(p,n,-1.0);
    let portal=vec3f(0.0,1.0,1.9)-p;
    let glow=vec3f(0.09,0.76,1.0)*(0.58+max(dot(normalize(portal),n),0.0))/(0.59+dot(portal,portal)*0.25);
    var c=input.tint*(vec3f(0.44,0.46,0.65)+lamp_light+glow+0.21*n.y);
    if input.kind == 1.0 {
        let q = fract((p.xy+vec2f(1.6,0.0))*5.0);
        let edge = min(min(q.x,q.y),min(1.0-q.x,1.0-q.y));
        if abs(n.z)>0.5 {
            c *= 0.74+0.26*smoothstep(0.0,0.036,edge);
            c += vec3f(0.055)*(1.0-smoothstep(0.0,0.048,1.0-q.y));
            if view.motion.z==2.0 && p.z<0.0 {
                let box=abs(vec2f(p.x,p.y-0.6))-vec2f(0.6);
                if abs(max(box.x,box.y))<0.011 { c=vec3f(1.0,0.79,0.36); }
            }
        }
        c *= 0.74+0.26*smoothstep(0.0,0.32,p.y);
    } else if input.kind == 2.0 {
        c=vec3f(1.0,0.93,0.67);
    } else if input.kind==3.0 {
        c=input.tint*(0.65+0.21*n.x+0.35*n.y+0.32*p.y)+0.21*glow;
    } else if input.kind==0.0 && p.y<0.08 {
        let d=vec2f(p.x,p.z-view.motion.x);
        c*=1.0-0.63*exp(-dot(d,d)*4.5);
    }
    let dir=normalize(p-view.eye.xyz);
    for(var k=0;k<2;k++) {
        let l=vec3f(f32(k)*2.8-1.4,1.69,-0.58)-view.eye.xyz;
        let delta=l-dir*dot(l,dir);
        if p.z > -1.0 { c+=vec3f(0.43,0.21,0.047)*exp(-dot(delta,delta)*6.8); }
    }
    let uv=input.clip.xy/vec2f(1280.0,720.0)-0.5;
    c*=1.045-0.59*dot(uv,uv);
    return vec4f(c,1.0);
}
