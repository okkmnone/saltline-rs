struct GaussianPass {
    region:vec4<f32>,
    pole_angle:vec4<f32>,
    taps:vec4<u32>,
    weights:array<vec4<f32>,5>,
};
@group(0) @binding(0) var cube_environment:texture_2d<f32>;
@group(0) @binding(1) var cube_filter:sampler;
@group(0) @binding(2) var<uniform> pass_:GaussianPass;

struct Out {
    @builtin(position) position:vec4<f32>,
    @location(0) uv:vec2<f32>,
};
@vertex fn vs_main(@builtin(vertex_index) id:u32)->Out {
    let triangle=array<vec2<f32>,3>(vec2<f32>(-1.0,-1.0),vec2<f32>(3.0,-1.0),vec2<f32>(-1.0,3.0));
    return Out(vec4<f32>(triangle[id],0.0,1.0),triangle[id]*0.5+0.5);
}

@fragment fn fs_main(@builtin(position) pixel:vec4<f32>)->@location(0) vec4<f32> {
    let direction=cube_uv_direction(pixel.xy-pass_.region.xy,pass_.region.z,1.0);
    let pole=pass_.pole_angle.xyz;
    var axis=select(cross(pole,direction),pole,pass_.taps.y!=0u);
    if dot(axis,axis)<1e-12 {axis=vec3<f32>(direction.z,0.0,-direction.x);}
    axis=normalize(axis);
    let tangent=cross(axis,direction);
    let parallel=axis*dot(axis,direction);
    let level=pass_.region.w;
    var color=cube_uv_lookup(cube_environment,cube_filter,direction,level)*pass_.weights[0].x;
    for(var i=1u;i<pass_.taps.x;i++) {
        let angle=f32(i)*pass_.pole_angle.w;
        let c=cos(angle);
        let arc=direction*c+parallel*(1.0-c);
        let swing=tangent*sin(angle);
        let weight=pass_.weights[i/4u][i%4u];
        color+=(cube_uv_lookup(cube_environment,cube_filter,arc-swing,level)
            +cube_uv_lookup(cube_environment,cube_filter,arc+swing,level))*weight;
    }
    return vec4<f32>(color,1.0);
}

@fragment fn fs_repack(in:Out)->@location(0) vec4<f32> {
    let lon=(in.uv.x-0.5)*6.283185307179586;
    let lat=(in.uv.y-0.5)*3.141592653589793;
    let direction=vec3<f32>(sin(lon)*cos(lat),sin(lat),cos(lon)*cos(lat));
    let color=cube_uv_radiance(cube_environment,cube_filter,direction,pass_.region.w);
    return vec4<f32>(color,1.0);
}
