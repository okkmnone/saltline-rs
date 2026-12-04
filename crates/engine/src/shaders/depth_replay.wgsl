// OpenGL fallback: repeat the exact scene vertex path with only a depth fragment.
// The location(1) world position is part of the engine's mesh shader interface.
struct Camera {
    view_proj:mat4x4<f32>,
    eye:vec4<f32>,
    fog:vec4<f32>,
    sun:vec4<f32>,
    inverse_view_proj:mat4x4<f32>,
};
@group(0) @binding(0) var<uniform> camera:Camera;
@fragment fn fs_depth(@location(1) world_pos:vec3<f32>)->@location(0) f32{
    return select(
        select(min(distance(camera.eye.xyz,world_pos),60.0),60.0,camera.sun.w>0.5),
        select((camera.view_proj*vec4<f32>(world_pos,1.0)).w,0.0,camera.sun.w>0.5),
        camera.eye.w>1.5
    );
}
