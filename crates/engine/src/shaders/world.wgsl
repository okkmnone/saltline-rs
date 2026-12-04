// General-purpose lit mesh fallback. Games may supply shader programs.
struct Camera {
    view_proj:mat4x4<f32>,
    eye:vec4<f32>,
    fog:vec4<f32>,
    sun:vec4<f32>,
    inverse_view_proj:mat4x4<f32>,
};
@group(0) @binding(0) var<uniform> camera:Camera;
// Neutral procedural texture from the engine's built-in PCG texture recipe.
@group(1) @binding(0) var common_texture: texture_2d<f32>;
@group(1) @binding(1) var common_sampler: sampler;
struct VertexIn {
    @location(0) pos:vec3<f32>,
    @location(1) normal:vec3<f32>,
    @location(2) color:vec3<f32>,
    @location(3) model0:vec4<f32>,
    @location(4) model1:vec4<f32>,
    @location(5) model2:vec4<f32>,
    @location(6) model3:vec4<f32>,
    @location(7) tint:vec4<f32>,
    @location(8) surface:vec4<f32>,
};
struct VertexOut {
    @builtin(position) position:vec4<f32>,
    @location(0) normal:vec3<f32>,
    @location(1) world_pos:vec3<f32>,
    @location(2) tint:vec4<f32>,
    @location(3) surface:vec4<f32>,
    @location(4) local_pos:vec3<f32>,
    @location(5) lens_forward:vec3<f32>,
    @location(6) lens_right:vec3<f32>,
    @location(7) lens_up:vec3<f32>,
    @location(8) lens_normal:vec3<f32>,
};
@vertex fn vs_main(v:VertexIn)->VertexOut {
    let model=mat4x4<f32>(v.model0,v.model1,v.model2,v.model3);
    let world=model*vec4<f32>(v.pos,1.0);
    let transform=mat3x3<f32>(normalize(v.model0.xyz),normalize(v.model1.xyz),normalize(v.model2.xyz));
    let n=normalize(transform*v.normal);
    var out:VertexOut;
    out.position=camera.view_proj*world;
    out.normal=n;
    out.world_pos=world.xyz;
    out.tint=v.tint*vec4<f32>(v.color,1.0);
    out.surface=v.surface;
    out.local_pos=v.pos;
    out.lens_forward=normalize(transform*vec3<f32>(0.0,0.0,-1.0));
    out.lens_right=normalize(transform*vec3<f32>(1.0,0.0,0.0));
    out.lens_up=normalize(transform*vec3<f32>(0.0,1.0,0.0));
    out.lens_normal=normalize(transform*vec3<f32>(0.0,-0.1,1.0));
    return out;
}
struct MaterialOutput {
    @location(0) color:vec4<f32>,
    @location(1) depth:f32,
};
@fragment fn fs_main(v:VertexOut)->MaterialOutput {
    let light=normalize(camera.sun.xyz);
    let d=max(dot(normalize(v.normal),light),0.0);
    let roughness=clamp(v.surface.x,0.02,1.0);
    let metal=clamp(v.surface.y,0.0,1.0);
    let wet=clamp(v.surface.z,0.0,1.0);
    let pattern=clamp(v.surface.w,0.0,16.0);
    let diffuse=0.19+0.72*d*(1.0-metal*0.4);
    let specular=pow(max(dot(normalize(v.normal),normalize(light+normalize(camera.eye.xyz-v.world_pos))),0.0),8.0+40.0*(1.0-roughness));
    let uv=fract((v.world_pos.xy + v.world_pos.xz)*0.25);
    let texel=textureSample(common_texture,common_sampler,uv).rgb;
    let texture_factor=0.70+0.45*dot(texel,vec3<f32>(0.3333));
    let color=v.tint.rgb*(diffuse+0.06*wet+0.001*pattern)*texture_factor
        +specular*0.12*(1.0-roughness)+v.tint.rgb*v.tint.a*0.4;
    return MaterialOutput(
        vec4<f32>(max(color,vec3<f32>(0.0)),1.0),
        select(select(min(distance(camera.eye.xyz,v.world_pos),60.0),60.0,camera.sun.w>0.5),select((camera.view_proj*vec4<f32>(v.world_pos,1.0)).w,0.0,camera.sun.w>0.5),camera.eye.w>1.5)
    );
}
@fragment fn fs_translucent(v:VertexOut)->@location(0) vec4<f32> {
    let facing=abs(dot(normalize(v.normal),normalize(camera.eye.xyz-v.world_pos)));
    return vec4<f32>(v.tint.rgb*(0.65+0.35*facing),0.25*clamp(v.tint.a,0.0,1.0));
}
