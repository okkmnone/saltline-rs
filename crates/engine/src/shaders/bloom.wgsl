@group(0) @binding(0) var low:texture_2d<f32>;
@group(0) @binding(1) var high:texture_2d<f32>;
@group(0) @binding(2) var linear_sampler:sampler;
@group(0) @binding(3) var<uniform> params:vec4<f32>;
struct Out { @builtin(position) position:vec4<f32>, @location(0) uv:vec2<f32> };
@vertex fn vs_main(@builtin(vertex_index) id:u32)->Out {
    let p=array<vec2<f32>,3>(vec2<f32>(-1.0,-1.0),vec2<f32>(3.0,-1.0),vec2<f32>(-1.0,3.0))[id];
    var o:Out;o.position=vec4<f32>(p,0.0,1.0);o.uv=p*vec2<f32>(0.5,-0.5)+vec2<f32>(0.5);return o;
}
fn tap(uv:vec2<f32>,offset:vec2<f32>)->vec3<f32> {return clamp(textureSampleLevel(low,linear_sampler,uv+offset/vec2<f32>(textureDimensions(low)),0.0).rgb,vec3<f32>(0.0),vec3<f32>(400.0));}
fn weight(c:vec3<f32>)->f32 {return 1.0/(1.0+dot(c,vec3<f32>(0.2126,0.7152,0.0722))*0.08);}
@fragment fn fs_down(v:Out)->@location(0) vec4<f32> {
    let a=tap(v.uv,vec2<f32>(-2.0,2.0));let b=tap(v.uv,vec2<f32>(0.0,2.0));let c=tap(v.uv,vec2<f32>(2.0,2.0));
    let d=tap(v.uv,vec2<f32>(-2.0,0.0));let e=tap(v.uv,vec2<f32>(0.0));let f=tap(v.uv,vec2<f32>(2.0,0.0));
    let g=tap(v.uv,vec2<f32>(-2.0,-2.0));let h=tap(v.uv,vec2<f32>(0.0,-2.0));let i=tap(v.uv,vec2<f32>(2.0,-2.0));
    let j=tap(v.uv,vec2<f32>(-1.0,1.0));let k=tap(v.uv,vec2<f32>(1.0,1.0));let l=tap(v.uv,vec2<f32>(-1.0,-1.0));let m=tap(v.uv,vec2<f32>(1.0,-1.0));
    var color=e*0.125+(a+c+g+i)*0.03125+(b+d+f+h)*0.0625+(j+k+l+m)*0.125;
    if params.x>0.5 {
        let groups=array<vec3<f32>,5>((a+b+d+e)*0.25,(b+c+e+f)*0.25,(d+e+g+h)*0.25,(e+f+h+i)*0.25,(j+k+l+m)*0.25);
        var sum=vec3<f32>(0.0);var total=0.0;
        for(var n=0u;n<5u;n++){let w=weight(groups[n])*select(0.125,0.5,n==4u);sum+=groups[n]*w;total+=w;}
        color=sum/total;
    }
    // Retain a common explicit resource layout for both filter entry points.
    if params.z>0.5 {color+=textureSampleLevel(high,linear_sampler,v.uv,0.0).rgb;}
    return vec4<f32>(color,1.0);
}
@fragment fn fs_up(v:Out)->@location(0) vec4<f32> {
    var sum=tap(v.uv,vec2<f32>(0.0))*4.0;
    sum+=(tap(v.uv,vec2<f32>(1.0,0.0))+tap(v.uv,vec2<f32>(-1.0,0.0))+tap(v.uv,vec2<f32>(0.0,1.0))+tap(v.uv,vec2<f32>(0.0,-1.0)))*2.0;
    sum+=tap(v.uv,vec2<f32>(1.0,1.0))+tap(v.uv,vec2<f32>(-1.0,-1.0))+tap(v.uv,vec2<f32>(1.0,-1.0))+tap(v.uv,vec2<f32>(-1.0,1.0));
    return vec4<f32>(mix(textureSampleLevel(high,linear_sampler,v.uv,0.0).rgb,sum/16.0,params.y),1.0);
}
