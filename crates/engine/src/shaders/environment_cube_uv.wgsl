// Right-handed cube-UV packing for radiance captured on six faces.
fn cube_uv_direction(pixel:vec2<f32>,face_size:f32,gutter:f32)->vec3<f32> {
    let tile=vec2<u32>(floor(pixel/face_size));
    let st=(pixel-vec2<f32>(tile)*face_size-gutter)/(face_size-2.0*gutter)*2.0-1.0;
    var direction=vec3<f32>(0.0);
    switch tile.x+tile.y*3u {
        case 0u: {direction=vec3<f32>(1.0,st.y,st.x);}
        case 1u: {direction=vec3<f32>(-st.x,1.0,-st.y);}
        case 2u: {direction=vec3<f32>(-st.x,st.y,1.0);}
        case 3u: {direction=vec3<f32>(-1.0,st.y,-st.x);}
        case 4u: {direction=vec3<f32>(-st.x,-1.0,st.y);}
        default: {direction=vec3<f32>(st.x,st.y,-1.0);}
    }
    return normalize(direction);
}

fn cube_uv_lookup(texture_:texture_2d<f32>,filter_:sampler,direction:vec3<f32>,level:f32)->vec3<f32> {
    let a=abs(direction);
    var face=vec2<f32>(0.0);
    var st=vec2<f32>(0.0);
    if a.y>=max(a.x,a.z) {
        face=vec2<f32>(1.0,select(1.0,0.0,direction.y>0.0));
        st=vec2<f32>(-direction.x,select(direction.z,-direction.z,direction.y>0.0))/a.y;
    } else if a.x>a.z {
        face=vec2<f32>(0.0,select(1.0,0.0,direction.x>0.0));
        st=vec2<f32>(select(-direction.z,direction.z,direction.x>0.0),direction.y)/a.x;
    } else {
        face=vec2<f32>(2.0,select(1.0,0.0,direction.z>0.0));
        st=vec2<f32>(select(direction.x,-direction.x,direction.z>0.0),direction.y)/a.z;
    }
    let dims=vec2<f32>(768.0,1024.0);
    let base_size=dims.y*0.25;
    let size=exp2(max(4.0,level));
    let extra=max(4.0-level,0.0);
    let origin=vec2<f32>(extra*48.0,4.0*(base_size-size));
    let uv=(origin+face*size+1.0+(st*0.5+0.5)*(size-2.0))/dims;
    return textureSampleLevel(texture_,filter_,uv,0.0).rgb;
}

fn cube_uv_roughness_mip(roughness:f32)->f32 {
    if roughness>=0.8 {return (1.0-roughness)/0.2-2.0;}
    if roughness>=0.4 {return (0.8-roughness)*7.5-1.0;}
    if roughness>=0.305 {return (0.4-roughness)/0.095+2.0;}
    if roughness>=0.21 {return (0.305-roughness)/0.095+3.0;}
    return -2.0*log2(max(1.16*roughness,1e-6));
}

fn cube_uv_radiance(texture_:texture_2d<f32>,filter_:sampler,direction:vec3<f32>,roughness:f32)->vec3<f32> {
    let max_level=8.0;
    let mip=clamp(cube_uv_roughness_mip(roughness),-2.0,max_level);
    let level=floor(mip);
    let a=cube_uv_lookup(texture_,filter_,direction,level);
    if mip==level { return a; }
    let b=cube_uv_lookup(texture_,filter_,direction,level+1.0);
    return mix(a,b,fract(mip));
}
