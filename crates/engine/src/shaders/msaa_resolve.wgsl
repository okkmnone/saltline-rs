// Copy an actual sample, never the average of foreground and background depth.
@group(0) @binding(0) var scalar:texture_multisampled_2d<f32>;
@group(0) @binding(1) var hardware:texture_depth_multisampled_2d;
@vertex fn vs_main(@builtin(vertex_index) id:u32)->@builtin(position) vec4<f32>{
    let v=array<vec2<f32>,3>(vec2<f32>(-1.0,-1.0),vec2<f32>(3.0,-1.0),vec2<f32>(-1.0,3.0));
    return vec4<f32>(v[id],0.0,1.0);
}
@fragment fn fs_linear(@builtin(position) pos:vec4<f32>)->@location(0) f32{
    return textureLoad(scalar,vec2<i32>(pos.xy),0).r;
}
@fragment fn fs_hardware_depth(@builtin(position) pos:vec4<f32>)->@builtin(frag_depth) f32{
    return textureLoad(hardware,vec2<i32>(pos.xy),0);
}
