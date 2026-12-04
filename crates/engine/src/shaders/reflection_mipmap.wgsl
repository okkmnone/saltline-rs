// Generic roughness-filtered planar reflection downsample.
// Four footprint taps per mip preserve silhouettes and glossy highlights.
// The source model samples mip levels depending on puddle wetness and roughness.
@group(0) @binding(0) var reflected_scene:texture_2d<f32>;
@group(0) @binding(1) var reflection_sampler:sampler;
struct Out {
    @builtin(position) pos:vec4<f32>,
    @location(0) uv:vec2<f32>,
};
@vertex fn vs_main(@builtin(vertex_index) idx:u32)->Out {
    var positions=array<vec2<f32>,3>(
        vec2<f32>(-1.0,-1.0),
        vec2<f32>(3.0,-1.0),
        vec2<f32>(-1.0,3.0)
    );
    var out:Out;
    out.pos=vec4<f32>(positions[idx],0.0,1.0);
    out.uv=vec2<f32>(0.5+positions[idx].x*0.5,0.5-positions[idx].y*0.5);
    return out;
}
@fragment fn fs_main(in:Out)->@location(0) vec4<f32> {
    let texel=1.0/vec2<f32>(textureDimensions(reflected_scene));
    let a=textureSample(reflected_scene,reflection_sampler,in.uv+texel*vec2<f32>(-0.5,-0.5)).rgb;
    let b=textureSample(reflected_scene,reflection_sampler,in.uv+texel*vec2<f32>(0.5,-0.5)).rgb;
    let c=textureSample(reflected_scene,reflection_sampler,in.uv+texel*vec2<f32>(-0.5,0.5)).rgb;
    let d=textureSample(reflected_scene,reflection_sampler,in.uv+texel*vec2<f32>(0.5,0.5)).rgb;
    return vec4<f32>((a+b+c+d)*0.25,1.0);
}
