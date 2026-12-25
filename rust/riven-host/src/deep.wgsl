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
fn vs(@location(0) p:vec3f,@location(1) n:vec3f,@location(2) c:vec3f,@location(3) kind:f32)->Varying{
    var at = p;
    if kind==4.0 { at = p*1.86+vec3f(3.2,0.08,view.motion.w); }
    return Varying(view.projection*vec4f(at,1.0),at,n,c,kind);
}

@fragment
fn fs(input:Varying)->@location(0) vec4f {
    let n=normalize(input.n);
    let p=input.p;
    let local=p.xz-6.4*floor(p.xz/6.4)-3.2;
    let fly=view.motion.z;
    let delta=view.eye.xyz-p;
    let d=length(delta);
    let diff=max(dot(normalize(delta),n),0.0);
    let lamp=vec3f(sign(local.x)*1.55-local.x,2.42-p.y,0.19-local.y);
    let light=vec3f(1.0,0.59,0.21)*(0.36+max(dot(n,normalize(lamp)),0.0))/(0.41+0.54*dot(lamp,lamp));
    let gem=vec3f(-1.6-local.x,0.91-p.y,1.62-local.y);
    let blue=vec3f(0.16,0.6,1.0)/(0.28+0.4*dot(gem,gem));
    let halo=vec3f(1.0,0.8,0.63)*diff*0.88/(0.58+d*d*0.12);
    var c=input.tint*(vec3f(0.4,0.46,0.72)+0.29*n.y+light+blue+halo+fly*0.34);
    if input.kind==1.0 {
        let q=fract(p*2.5);
        let border=min(q,1.0-q)+abs(n);
        let edge=min(border.x,min(border.y,border.z));
        c*=mix(0.75+0.25*smoothstep(0.0,0.033,edge),1.0,fly);
        if p.y>0.0 {c*=0.69+0.31*smoothstep(0.0,0.44,p.y);}
        if input.tint.r>0.78 {
            c=c*0.88+vec3f(0.18,0.075,0.008)*(0.55+0.45*sin(5.3*floor(p.x*2.5)+15.1*floor(p.y*2.5)+floor(p.z*2.5)));
        }
        if n.y>0.99 {
            let seam=min(abs(abs(local.x)-3.2),abs(abs(local.y)-3.2));
            c=mix(c,vec3f(0.3,1.0,0.92),fly*(1.0-smoothstep(0.015,0.07,seam)));
        }
    }
    if input.kind==2.0 {c=vec3f(1.0,0.95,0.68);}
    if input.kind==3.0 {c=input.tint*(0.68+0.4*n.x+0.33*n.y+0.34*p.y)+blue*0.21;}
    if input.kind==4.0 {
        c*=0.76;
        if p.y>0.45 && p.y<1.17 {c*=0.55+0.45*smoothstep(0.0,0.12,fract((p.y-0.45)/0.177));}
    }
    let uv=input.clip.xy/vec2f(1280.0,720.0)-0.5;
    c*=1.08-0.56*dot(uv,uv);
    let fog=smoothstep(5.5+fly*21.0,14.0+fly*36.0,d);
    return vec4f(mix(c,vec3f(0.052,0.081,0.151),fog),1.0);
}
