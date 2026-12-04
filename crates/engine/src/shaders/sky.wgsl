// Generic environment gradient fallback; applications can supply a sky shader.
struct Camera {
    view_proj:mat4x4<f32>,
    eye:vec4<f32>,
    fog:vec4<f32>,
    sun:vec4<f32>,
    inverse_view_proj:mat4x4<f32>,
};
@group(0) @binding(0) var<uniform> camera:Camera;
struct VertexOut {
    @builtin(position) position:vec4<f32>,
    @location(0) uv:vec2<f32>,
};
@vertex fn vs_main(@builtin(vertex_index) id:u32)->VertexOut {
    var positions=array<vec2<f32>,3>(vec2<f32>(-1.0,-1.0),vec2<f32>(3.0,-1.0),vec2<f32>(-1.0,3.0));
    var result:VertexOut;
    result.position=vec4<f32>(positions[id],0.0,1.0);
    result.uv=positions[id]*0.5+vec2<f32>(0.5);
    return result;
}
@fragment fn fs_main(v:VertexOut)->@location(0) vec4<f32> {
    let wp=camera.inverse_view_proj*vec4<f32>(v.uv*2.0-vec2<f32>(1.0),1.0,1.0);
    let dir=normalize(wp.xyz/wp.w-camera.eye.xyz);
    let sky=mix(camera.fog.rgb,vec3<f32>(0.13,0.19,0.29),clamp(dir.y*1.2,0.0,1.0));
    return vec4<f32>(sky,1.0);
}
