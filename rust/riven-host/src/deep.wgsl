struct View {
    projection: mat4x4f,
    eye: vec4f,
    motion: vec4f,
    selected: vec4f,
    roofs: vec4f,
    ties: array<vec4f,4>,
    pieces: array<mat3x4f,28>,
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
    if kind==5.0 {return Varying(vec4f(p,1.0),p,n,c,kind);}
    var at = p;
    var normal=n;
    if kind>=20.0 {
        let beam=view.pieces[u32(kind)-20u];
        let axis=beam[1].xyz;
        let up=beam[2].xyz;
        let basis=mat3x3f(axis,up,cross(axis,up));
        at=beam[0].xyz+basis*vec3f(p.x*beam[0].w,p.yz);
        normal=basis*n;
    }
    if kind>=10.0 && kind<14.0 {
        let tie=view.ties[u32(kind)-10u];
        at+=vec3f(0.0,tie.y,tie.x);
    }
    if kind==14.0 {
        if view.roofs.w<0.0 {at.y-=32.0;}
        else {
            let angle=view.roofs.w*1.67;
            at.y=p.y*cos(angle);
            at.z+=p.y*sin(angle);
        }
    }
    if kind==6.0 {at.y+=view.roofs.x;}
    if kind==7.0 {at.y+=view.roofs.y;}
    if (kind==8.0 && view.roofs.x<0.0) || (kind==9.0 && view.roofs.y<0.0) {
        at.y-=32.0;
    }
    if kind==4.0 { at = p*1.86+vec3f(3.2,0.08,view.motion.w); }
    return Varying(view.projection*vec4f(at,1.0),at,normal,c,kind);
}

@fragment
fn fs(input:Varying)->@location(0) vec4f {
    if input.kind==5.0 {
        let delta=abs(input.clip.xy-vec2f(640.0,360.0));
        if view.motion.x!=0.0 && delta.x<16.0 && abs(input.clip.y-385.0)<2.0 {
            let ink=select(vec3f(1.0,0.68,0.14),vec3f(0.26,1.0,0.74),view.motion.x==2.0);
            return vec4f(select(ink,vec3f(1.0,0.15,0.12),view.motion.x<0.0),1.0);
        }
        let arm=max(delta.x,delta.y);
        let width=min(delta.x,delta.y);
        if arm<2.0 || (arm>5.0 && arm<15.0+9.0*view.motion.y && width<2.5) {
            let ink=select(vec3f(1.0),vec3f(0.26,1.0,0.88),view.selected.x>=0.0);
            return vec4f(select(vec3f(0.03),ink,width<1.5),1.0);
        }
        discard;
    }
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
    if input.kind>=10.0 {
        c*=0.86;
        if input.tint.r>0.6 && input.kind!=14.0 {
            c*=0.9+0.12*sin(117.0*p.y+103.0*p.z+2.7*sin(p.x*7.0));
        }
    } else if input.kind>=8.0 {
        c*=0.69;
    } else if input.kind>=6.0 {
        c*=1.24;
        if input.tint.b>0.38 {c*=0.83+0.15*fract(floor(p.x*2.5)*0.63);}
    }
    if view.selected.w>0.0 && p.y<0.24 {
        let span=select(view.roofs.x,view.roofs.y,p.z>25.6);
        let edge=abs(p.xz-vec2f(3.2,select(19.2,32.0,p.z>25.6)))-vec2f(2.0,0.8);
        if span>=0.0 {
            c*=1.0-(0.64-0.15*span)*(1.0-smoothstep(0.0,0.35+0.22*span,max(edge.x,edge.y)));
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
    c=mix(c,vec3f(0.052,0.081,0.151),fog);
    if view.selected.w>0.0 {
        c*=1.0+0.12*view.motion.y;
        if input.kind==1.0 {
            let hash=fract(dot(floor((p-0.002*n)*2.5),vec3f(0.317,0.835,0.529)));
            c*=0.86+0.21*hash;
        }
        let cell=(p-0.002*n)*2.5+vec3f(0.0,1.0,0.0);
        if input.kind==1.0 && all(floor(cell)==view.selected.xyz) {
            let edge=min(fract(cell),1.0-fract(cell))+abs(n);
            c=mix(c,vec3f(0.26,1.0,0.88),0.14+0.8*(1.0-smoothstep(0.02,0.045,min(edge.x,min(edge.y,edge.z)))));
        }
    }
    return vec4f(c,1.0);
}
