// Procedural source-inspired bullet atlas, applied to contact-aligned quads.
struct ImpactOut {
    @builtin(position) position:vec4<f32>,
    @location(0) uv:vec2<f32>,
    @location(1) @interpolate(flat) kind:f32,
    @location(2) @interpolate(flat) seed:f32,
};
@vertex fn vs_world_alpha(v:VertexIn)->ImpactOut {
    let p=vec2<f32>(v.pos.x*2.0,v.pos.y*2.0-1.0);
    let model=mat4x4<f32>(v.model0,v.model1,v.model2,v.model3);
    return ImpactOut(camera.view_proj*model*vec4<f32>(p.x,0.0,p.y,1.0),p,v.surface.w,v.tint.r);
}
@fragment fn fs_world_alpha(v:ImpactOut)->@location(0) vec4<f32> {
    let p=v.uv;
    let r=length(p);
    let a=atan2(p.y,p.x);
    let irregular=r/(1.0+0.12*sin(a*11.0+v.seed*6.28)+0.06*sin(a*7.0));
    let aa=max(fwidth(r),0.002);
    var color=vec3<f32>(0.035);
    var alpha=0.0;
    if v.kind<0.5 {
        alpha=0.27*(1.0-smoothstep(0.13,0.60,r));
        if irregular<0.30 {
            color=vec3<f32>(0.32,0.33,0.35);
            alpha=0.97;
            if irregular>0.26 {color=vec3<f32>(0.10,0.045,0.025);}
            if irregular<0.11 {color=vec3<f32>(0.004);}
        }
    } else if v.kind<1.5 {
        alpha=0.18*(1.0-smoothstep(0.35,0.90,r));
        color=vec3<f32>(0.46,0.43,0.38);
        if irregular<0.39 {
            color=mix(vec3<f32>(0.08),vec3<f32>(0.34,0.31,0.27),smoothstep(0.12,0.39,r));
            alpha=0.95;
            if irregular<0.12 {color=vec3<f32>(0.006);}
        }
        let crack=abs(sin(a*3.0+v.seed*5.0+r*2.0));
        if r>0.25 && r<0.82 && crack<0.035 {color=vec3<f32>(0.025);alpha=0.65;}
    } else if v.kind<2.5 {
        let ell=length(p*vec2<f32>(1.0,0.68));
        if ell<0.28 {
            color=mix(vec3<f32>(0.16,0.09,0.04),vec3<f32>(0.76,0.62,0.41),0.5+0.5*sin(p.x*170.0));
            alpha=0.90;
        }
        if ell<0.10 {color=vec3<f32>(0.008,0.005,0.003);alpha=1.0;}
    } else if v.kind<3.5 {
        color=vec3<f32>(0.006);
        alpha=0.8*(1.0-smoothstep(0.10,0.60,irregular));
    } else {
        let spoke=abs(sin(a*6.5+0.5*sin(a*5.0)+v.seed*3.0));
        let cracks=(1.0-smoothstep(0.015,0.015+aa*3.0,spoke))*smoothstep(0.05,0.12,r)*(1.0-smoothstep(0.65,0.98,r));
        color=vec3<f32>(0.78,0.84,0.87);
        alpha=max(cracks*0.85,0.4*(1.0-smoothstep(0.0,0.5,r)));
        if irregular<0.07 {color=vec3<f32>(0.005);alpha=1.0;}
    }
    if alpha<0.003 {discard;}
    return vec4<f32>(color,alpha);
}
