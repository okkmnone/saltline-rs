// Source Saltline Q6/tA: exposure-aware streaks and procedural lens dirt.
struct Out { @builtin(position) pos:vec4<f32>, @location(0) uv:vec2<f32> };
struct PostParams { flags:vec4<f32>, exposure:vec4<f32>, bloom:vec4<f32> };
@group(0) @binding(0) var source:texture_2d<f32>;
@group(0) @binding(1) var linear_sampler:sampler;
@group(0) @binding(2) var previous:texture_2d<f32>;
@group(0) @binding(3) var<uniform> post:PostParams;
@group(0) @binding(4) var<uniform> axis:vec4<f32>;
@group(0) @binding(5) var<storage,read> noise:array<u32>;
@vertex fn vs_main(@builtin(vertex_index) id:u32)->Out {
    let xy=array<vec2<f32>,3>(vec2<f32>(-1.0,-1.0),vec2<f32>(3.0,-1.0),vec2<f32>(-1.0,3.0))[id];
    return Out(vec4<f32>(xy,0.0,1.0),xy*vec2<f32>(0.5,-0.5)+0.5);
}
@fragment fn fs_streak(v:Out)->@location(0) vec4<f32>{
    let lum=max(textureLoad(previous,vec2<i32>(0),0).r,0.0001);
    let adapted=clamp(pow(post.exposure.x/lum,0.85),post.exposure.y,post.exposure.z);
    let exposure=max(post.flags.z,0.1)*mix(1.0,adapted,post.exposure.w);
    let threshold=axis.y/max(exposure,0.2);
    var acc=vec3<f32>(0.0);var ws=0.0;
    for(var i=-7;i<=7;i++){
        let x=f32(i);let w=exp(-x*x/18.0);
        let c=textureSampleLevel(source,linear_sampler,v.uv+vec2<f32>(axis.x*x,0.0),0.0).rgb;
        acc+=max(c-vec3<f32>(threshold),vec3<f32>(0.0))*w;ws+=w;
    }
    return vec4<f32>(acc/ws,1.0);
}
fn hash12(p:vec2<f32>)->f32{
    var p3=fract(vec3<f32>(p.x,p.y,p.x)*0.1031);
    p3+=dot(p3,p3.yzx+33.33);
    return fract((p3.x+p3.y)*p3.z);
}
fn texel(q:vec2<i32>)->f32{
    let x=u32(q.x)&255u;let y=u32(q.y)&255u;
    return f32(noise[y*256u+x])/255.0;
}
fn n2(p:vec2<f32>)->f32{
    let i=vec2<i32>(floor(p));var f=fract(p);f=f*f*(3.0-2.0*f);
    return mix(mix(texel(i),texel(i+vec2<i32>(1,0)),f.x),mix(texel(i+vec2<i32>(0,1)),texel(i+vec2<i32>(1,1)),f.x),f.y);
}
fn fbm(p0:vec2<f32>,octaves:u32)->f32{
    var p=p0;var a=0.5;var s=0.0;
    for(var i=0u;i<octaves;i++){
        s+=a*n2(p);p=mat2x2<f32>(vec2<f32>(1.6,1.2),vec2<f32>(-1.2,1.6))*p+17.3;a*=0.5;
    }
    return s/select(0.875,0.96875,octaves==5u);
}
@fragment fn fs_dirt(v:Out)->@location(0) vec4<f32>{
    let uv=vec2<f32>(v.uv.x,1.0-v.uv.y);
    let aspect=vec2<f32>(16.0/9.0,1.0);
    let p=uv*aspect;var acc=0.0;
    for(var i=0u;i<70u;i++){
        let fi=f32(i);let c=vec2<f32>(hash12(vec2<f32>(fi,1.7)),hash12(vec2<f32>(fi,9.2)))*aspect;
        let sz=mix(0.012,0.085,pow(hash12(vec2<f32>(fi,4.4)),3.0));
        let r=length(p-c)/sz;
        let disc=(1.0-smoothstep(0.86,1.0,r))*(0.35+0.65*smoothstep(0.35,0.98,r));
        acc+=disc*mix(0.15,0.7,hash12(vec2<f32>(fi,6.1)));
    }
    let smudge=fbm(uv*vec2<f32>(5.0,9.0)+3.0,5u)*fbm(uv*2.3+9.0,3u);
    let streaks=pow(n2(uv*vec2<f32>(90.0,2.0)),4.0)*0.25;
    let value=(acc*0.55+smudge*0.9+streaks)*(0.45+0.9*smoothstep(0.15,0.75,length(uv-0.5)));
    return vec4<f32>(value*vec3<f32>(1.0,0.96,0.9),1.0);
}
