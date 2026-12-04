// Browser eA() center-weighted log-average luminance metering.
// Adaptation is generated from the current HDR scene at the same 7x5
// sample sites; the tone mapper applies source key .12 and clamp [.6, 2].
@group(0) @binding(0) var hdr_scene:texture_2d<f32>;
@group(0) @binding(1) var scene_sampler:sampler;
@group(0) @binding(2) var previous_adaptation:texture_2d<f32>;
@group(0) @binding(3) var<uniform> adaptation_params:vec4<f32>;
@group(0) @binding(4) var world_depth:texture_depth_2d;
struct SunParams { screen:vec4<f32>, color_strength:vec4<f32> };
@group(0) @binding(5) var<uniform> sun:SunParams;
@group(0) @binding(6) var depth_sampler:sampler_comparison;

fn visibility()->f32 {
    if sun.screen.z<=0.0 { return 0.0; }
    var visible=0.0;
    for(var i=0u;i<12u;i++){
        let radius=sqrt((f32(i)+0.5)/12.0)*0.011;
        let angle=f32(i)*2.39996323;
        let uv=sun.screen.xy+vec2<f32>(cos(angle)/sun.screen.w,-sin(angle))*radius;
        if any(uv<vec2<f32>(0.0)) || any(uv>vec2<f32>(1.0)){
            visible+=1.0;
        } else {
            visible+=textureSampleCompareLevel(world_depth,depth_sampler,uv,0.99999);
        }
    }
    return visible/12.0*sun.screen.z;
}

struct Out {
    @builtin(position) position:vec4<f32>,
};
@vertex fn vs_main(@builtin(vertex_index) id:u32)->Out {
    var verts=array<vec2<f32>,3>(
        vec2<f32>(-1.0,-1.0),
        vec2<f32>(3.0,-1.0),
        vec2<f32>(-1.0,3.0)
    );
    var out:Out;
    out.position=vec4<f32>(verts[id],0.0,1.0);
    return out;
}
@fragment fn fs_main()->@location(0) vec4<f32> {
    var ls=0.0;
    var ws=0.0;
    for(var y:i32=0;y<5;y=y+1) {
        for(var x:i32=0;x<7;x=x+1) {
            let uv=(vec2<f32>(f32(x),f32(y))+vec2<f32>(0.5))
                /vec2<f32>(7.0,5.0);
            let c=uv-vec2<f32>(0.5);
            let w=1.0-0.75*smoothstep(0.1,0.55,length(c));
            let color=textureSampleLevel(hdr_scene,scene_sampler,uv,0.0).rgb;
            let luminance=dot(color,vec3<f32>(0.2126,0.7152,0.0722));
            ls+=log(max(luminance,0.0001))*w;
            ws+=w;
        }
    }
    let average=clamp(exp(ls/max(ws,1e-6)),0.002,40.0);
    let history=textureLoad(previous_adaptation,vec2<i32>(0,0),0);
    let previous=history.r;
    // Browser eA(): the first two frames use full adaptation, then
    // measured log-luminance approaches the target at 1-exp(-dt/adaptTau).
    let invalid=!(previous>0.0) || previous>10000.0;
    let first=adaptation_params.y>0.5 || invalid;
    let adapted=select(
        mix(previous,average,clamp(adaptation_params.x,0.0,1.0)),
        average,
        first
    );
    let vis=visibility();
    var stabilized=mix(history.g,vis,clamp(adaptation_params.z,0.0,1.0));
    if first || !(stabilized>=0.0) { stabilized=vis; }
    return vec4<f32>(adapted,stabilized,0.0,1.0);
}
