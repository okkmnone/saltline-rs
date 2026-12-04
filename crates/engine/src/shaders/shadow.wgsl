struct SunShadow {
    light_view_proj:mat4x4<f32>,
    params:vec4<f32>,
};
@group(0) @binding(0) var<uniform> sun_shadow:SunShadow;
struct VertexIn {
    @location(0) pos:vec3<f32>,
    @location(2) model0:vec4<f32>,
    @location(3) model1:vec4<f32>,
    @location(4) model2:vec4<f32>,
    @location(5) model3:vec4<f32>,
};
@vertex fn vs_main(v:VertexIn)->@builtin(position) vec4<f32> {
    let world=mat4x4<f32>(v.model0,v.model1,v.model2,v.model3)*vec4<f32>(v.pos,1.0);
    return sun_shadow.light_view_proj*world;
}

@fragment fn fs_depth(@builtin(position) position:vec4<f32>)->@location(0) f32 {
    return position.z;
}
