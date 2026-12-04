// Source N_() PAC-9 additive muzzle material.
struct MuzzleOut {
    @builtin(position) position:vec4<f32>,
    @location(0) uv:vec2<f32>,
    @location(1) @interpolate(flat) kind:f32,
    @location(2) @interpolate(flat) params:vec4<f32>,
};
@vertex fn vs_viewmodel_effect(v:VertexIn)->MuzzleOut {
    let model=mat4x4<f32>(v.model0,v.model1,v.model2,v.model3);
    return MuzzleOut(camera.view_proj*model*vec4<f32>(v.pos,1.0),v.uv,v.color.r,v.tint);
}
fn muzzle_hash(n:f32,seed:f32)->f32 {
    return fract(sin(n*127.1+seed*311.7)*43758.5453);
}
@fragment fn fs_viewmodel_effect(v:MuzzleOut)->@location(0) vec4<f32> {
    let seed=v.params.r;
    let p=v.uv*2.0-1.0;
    let r=length(p);
    let a=atan2(p.y,p.x);
    var intensity=0.0;
    var tint=vec3<f32>(1.0,0.50,0.16);
    if v.kind<0.5 {
        let n1=3.0+floor(muzzle_hash(1.0,seed)*3.0);
        let n2=5.0+floor(muzzle_hash(2.0,seed)*4.0);
        var pet=pow(abs(cos(a*n1*0.5+muzzle_hash(3.0,seed)*6.283)),5.0)*(0.55+0.45*muzzle_hash(4.0,seed));
        pet+=pow(abs(cos(a*n2*0.5+muzzle_hash(5.0,seed)*6.283)),14.0)*0.55;
        let reach=0.35+0.65*pet;
        intensity=(0.25+pet)*(1.0-smoothstep(reach*0.15,reach,r))*(0.75+0.25*sin(r*26.0+muzzle_hash(6.0,seed)*20.0));
    } else if v.kind<1.5 {
        let y=v.uv.y;
        let x=p.x*(1.0+0.5*sin(y*17.0+muzzle_hash(7.0,seed)*30.0)*y);
        let w=mix(0.20,0.75,smoothstep(0.0,0.35,y))*(1.0-y*0.75);
        intensity=exp(-x*x/(w*w*0.35))*pow(1.0-y,1.4)*(0.7+0.3*sin(y*31.0+muzzle_hash(8.0,seed)*9.0))*0.9;
    } else if v.kind<2.5 {
        let u=abs(p.x);
        let len=0.55+0.45*muzzle_hash(9.0+step(0.0,p.x),seed);
        let wv=p.y*(1.0+u*3.0)+0.12*sin(u*14.0+muzzle_hash(10.0,seed)*20.0)*u;
        intensity=exp(-wv*wv*22.0)*(1.0-smoothstep(0.06,len,u))*smoothstep(0.02,0.10,u)*0.85*v.params.b;
    } else if v.kind<3.5 {
        intensity=exp(-r*r*5.0)*2.4*(1.0-smoothstep(0.6,1.0,r));
        tint=vec3<f32>(1.0,0.82,0.58);
    } else {
        return vec4<f32>(vec3<f32>(1.0,0.28,0.06)*exp(-r*r*4.0)*(1.0-smoothstep(0.5,1.0,r))*v.params.g,1.0);
    }
    let col=mix(tint,vec3<f32>(1.0,0.90,0.70),clamp(intensity*intensity*0.7,0.0,1.0))*intensity*v.params.a;
    return vec4<f32>(col,1.0);
}
