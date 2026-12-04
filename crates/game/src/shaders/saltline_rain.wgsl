
// Source Nb()/kR()/UR() particles, drawn additively against opaque world depth.
struct RainOut {
    @builtin(position) position:vec4<f32>,
    @location(0) uv:vec2<f32>,
    @location(1) color:vec4<f32>,
    @location(2) @interpolate(flat) splash:vec2<f32>,
};
const RAIN_LEVEL:f32 = 0.6;
const WEATHER_BOX:vec3<f32> = vec3<f32>(26.0,15.0,26.0);
const SHED_MIN:vec3<f32> = vec3<f32>(-16.15,-1.0,-28.15);
const SHED_MAX:vec3<f32> = vec3<f32>(12.15,9.8,-10.85);
const SKYLIGHTS:array<vec4<f32>,8> = array<vec4<f32>,8>(
    vec4<f32>(-9.865,-14.1875,0.715,1.0625),
    vec4<f32>(-8.435,-16.3125,0.715,1.0625),
    vec4<f32>(0.145,-14.1875,0.715,1.0625),
    vec4<f32>(5.865,-16.3125,0.715,1.0625),
    vec4<f32>(-4.145,-18.4375,0.715,1.0625),
    vec4<f32>(-5.575,-22.6875,0.715,1.0625),
    vec4<f32>(3.005,-24.8125,0.715,1.0625),
    vec4<f32>(8.725,-20.5625,0.715,1.0625)
);

fn under_roof(p:vec3<f32>)->bool {
    return all(p>SHED_MIN) && all(p<SHED_MAX);
}
fn under_skylight(p:vec3<f32>)->bool {
    for(var i=0u;i<8u;i++) {
        let light=SKYLIGHTS[i];
        if all(abs(p.xz-light.xy)<light.zw) {return true;}
    }
    return false;
}
fn rain_color(ray:vec3<f32>,strength:f32)->vec3<f32> {
    let cosine=dot(normalize(ray),normalize(camera.sun.xyz));
    let g=0.72;
    let phase=(1.0-g*g)/(12.566*pow(1.0+g*g-2.0*g*cosine,1.5));
    return camera.fog.rgb*(0.15*mix(1.0,1.4,strength))
        +vec3<f32>(1.0,0.72,0.42)*1.9*phase*mix(1.0,0.8,strength);
}
fn rain_streak(uv:vec2<f32>,seed:vec4<f32>,drip:bool)->RainOut {
    let eye=camera.eye.xyz;
    let time=camera.fog.w;
    var velocity=vec3<f32>(-2.6,-9.4,1.1)*(0.82+0.36*seed.w);
    var p=seed.xyz*WEATHER_BOX+velocity*time;
    p=fract((p-eye)/WEATHER_BOX+0.5)*WEATHER_BOX-WEATHER_BOX*0.5+eye;
    var len=0.03*length(velocity);
    var kill=fract(seed.w*7.13+seed.x)>RAIN_LEVEL || (under_roof(p) && !under_skylight(p));
    var width_seed=seed.w;
    if drip {
        let t=fract(time/1.19*(0.9+0.2*seed.y)+seed.z)*1.19;
        p=vec3<f32>(mix(-16.0,12.0,seed.x),7.0-4.9*t*t,-10.72+0.05*sin(seed.x*911.0));
        velocity=vec3<f32>(0.0,-9.81*t-0.3,0.0);
        len=0.022*length(velocity)+0.03;
        kill=fract(seed.x*37.7)>0.55+0.45*RAIN_LEVEL;
        width_seed=-1.0;
    }
    if kill || p.y<select(0.0,-1.6,p.x>30.0) {
        return RainOut(vec4<f32>(2.0,2.0,2.0,1.0),uv,vec4<f32>(0.0),vec2<f32>(0.0));
    }
    let ray=p-eye;
    let dist=length(ray);
    let dir=normalize(velocity);
    let across=cross(dir,ray);
    let side=across*inverseSqrt(max(dot(across,across),1e-8));
    let focal=length(vec3<f32>(camera.view_proj[0].y,camera.view_proj[1].y,camera.view_proj[2].y));
    let world_per_pixel=2.0/max(focal*camera.viewport.y,1.0);
    let width=0.005+0.004*fract(width_seed*3.7);
    let raster_width=max(width,dist*world_per_pixel*0.75);
    let point=p+dir*len*(uv.y-0.5)+side*raster_width*uv.x;
    let a=(width/raster_width)*smoothstep(0.7,2.6,dist)
        *(1.0-smoothstep(0.38,0.5,dist/WEATHER_BOX.x))
        *(0.55+0.45*fract(width_seed*13.3));
    return RainOut(camera.view_proj*vec4<f32>(point,1.0),uv,
        vec4<f32>(rain_color(ray,0.0),a),vec2<f32>(0.0));
}
fn rain_splash(uv:vec2<f32>,seed:vec4<f32>)->RainOut {
    let time=camera.fog.w/(0.26+0.14*seed.z)+seed.w*10.0;
    let cycle=floor(time);
    let life=fract(time);
    var q=fract((seed.xy*91.7+cycle*0.371).xyx*vec3<f32>(0.1031,0.1030,0.0973));
    q+=dot(q,q.yzx+33.33);
    var random=fract((q.xx+q.yz)*q.zy)-0.5;
    random*=0.35+1.3*abs(random);
    let xz=floor(camera.eye.xz*0.25)*4.0+random*30.0;
    let p=vec3<f32>(xz.x,0.0,xz.y);
    let mask_uv=(xz+vec2<f32>(44.0,40.0))/80.0;
    let wet=textureSampleLevel(water_mask,water_sampler,mask_uv,0.0).r<0.49
        && all(mask_uv>=vec2<f32>(0.0)) && all(mask_uv<=vec2<f32>(1.0));
    let chance=fract(seed.w*5.3+cycle*0.17);
    if (!wet && chance>0.3) || chance>0.2+0.8*RAIN_LEVEL || p.x>29.7
        || under_roof(p+vec3<f32>(0.0,0.2,0.0)) {
        return RainOut(vec4<f32>(2.0,2.0,2.0,1.0),uv,vec4<f32>(0.0),vec2<f32>(1.0,life));
    }
    let size=mix(0.04,0.08,seed.z)*select(0.65,1.0,wet);
    let w=size*(0.7+1.5*life);
    let h=size*(0.4+1.3*sin(life*3.14159265));
    let ray=p-camera.eye.xyz;
    let vector=vec3<f32>(ray.z,0.0,-ray.x);
    let side=vector*inverseSqrt(max(dot(vector,vector),1e-8));
    let point=p+side*w*uv.x*2.0+vec3<f32>(0.0,h*uv.y+0.004,0.0);
    let alpha=(1.0-life)*(1.0-smoothstep(11.0,15.0,length(ray)))*select(0.5,1.0,wet);
    return RainOut(camera.view_proj*vec4<f32>(point,1.0),uv,
        vec4<f32>(rain_color(ray,1.0),alpha),vec2<f32>(1.0,life));
}
@vertex fn vs_effect(v:VertexIn)->RainOut {
    if v.surface.w>2.5 {
        let p=v.model3.xyz;
        let ray=normalize(p-camera.eye.xyz);
        var axis=normalize(v.model1.xyz);
        if v.surface.w>3.5 {
            axis=normalize(vec3<f32>(camera.view_proj[0].y,camera.view_proj[1].y,camera.view_proj[2].y));
        }
        let across=cross(axis,ray);
        let side=across*inverseSqrt(max(dot(across,across),1e-8));
        let focal=length(vec3<f32>(camera.view_proj[0].y,camera.view_proj[1].y,camera.view_proj[2].y));
        let width=max(v.model0.x,distance(p,camera.eye.xyz)*2.0/max(focal*camera.viewport.y,1.0));
        let point=p+side*width*v.pos.x+axis*v.model0.y*(v.pos.y-0.5);
        let alpha=v.tint.a*v.model0.x/width;
        return RainOut(camera.view_proj*vec4<f32>(point,1.0),v.pos.xy,
            vec4<f32>(v.tint.rgb,alpha),vec2<f32>(v.surface.w,0.0));
    }
    if v.surface.w>1.5 {return rain_splash(v.pos.xy,v.tint);}
    return rain_streak(v.pos.xy,v.tint,v.surface.w>0.5);
}
@fragment fn fs_effect(v:RainOut)->@location(0) vec4<f32> {
    let y=v.uv.y;
    let x=v.uv.x*2.0;
    if v.splash.x>2.5 {
        let p=vec2<f32>(x,y*2.0-1.0);
        var mask=exp(-p.x*p.x*5.0)*max(0.0,1.0-abs(p.y));
        if v.splash.x>3.5 { mask=exp(-dot(p,p)*5.0)*(1.0-smoothstep(0.6,1.0,length(p))); }
        return vec4<f32>(v.color.rgb,v.color.a*mask);
    }
    if v.splash.x>0.5 {
        let dome=1.0-smoothstep(0.25,1.0,length(vec2<f32>(x*1.15,y*1.5)));
        let crown=dome*(0.35+0.65*smoothstep(0.25,0.75,length(vec2<f32>(x,y*1.4))));
        let core=(1.0-smoothstep(0.0,0.5,length(vec2<f32>(x*1.6,(y-0.25)*1.6))))*(1.0-v.splash.y);
        return vec4<f32>(v.color.rgb,clamp(crown*0.5+core*0.8,0.0,1.0)*v.color.a*0.6);
    }
    let envelope=smoothstep(0.0,0.12,y)*(1.0-smoothstep(0.55,1.0,y));
    return vec4<f32>(v.color.rgb,v.color.a*(1.0-abs(x))*envelope);
}
