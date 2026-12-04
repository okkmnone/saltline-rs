// Saltline j6 camera reprojection and iA edge-directed FXAA.
struct Out { @builtin(position) pos:vec4<f32>, @location(0) uv:vec2<f32> };
struct Motion { inverse:mat4x4<f32>, previous:mat4x4<f32>, params:vec4<f32> };
@group(0) @binding(0) var source:texture_2d<f32>;
@group(0) @binding(1) var linear_sampler:sampler;
@group(0) @binding(2) var depth:texture_2d<f32>;
@group(0) @binding(3) var<uniform> motion:Motion;
@group(0) @binding(4) var<uniform> finish:vec4<f32>;
@vertex fn vs_main(@builtin(vertex_index) id:u32)->Out {
    let v=array<vec2<f32>,3>(vec2<f32>(-1.0,-1.0),vec2<f32>(3.0,-1.0),vec2<f32>(-1.0,3.0))[id];
    return Out(vec4<f32>(v,0.0,1.0),v*vec2<f32>(0.5,-0.5)+0.5);
}
fn z_at(uv:vec2<f32>)->f32 {
    let dims=vec2<i32>(textureDimensions(depth));
    return textureLoad(depth,clamp(vec2<i32>(uv*vec2<f32>(dims)),vec2<i32>(0),dims-1),0).r;
}
@fragment fn fs_motion(v:Out)->@location(0) vec4<f32>{
    let c=textureSampleLevel(source,linear_sampler,v.uv,0.0);
    let z=z_at(v.uv);
    if motion.params.x<=0.0 || z<0.05 {return c;}
    let d=clamp(900.0/(900.0-0.06)*(1.0-0.06/z),0.0,1.0);
    let point=motion.inverse*vec4<f32>(v.uv*vec2<f32>(2.0,-2.0)+vec2<f32>(-1.0,1.0),d,1.0);
    let pc=motion.previous*(point/point.w);
    let puv=pc.xy/max(pc.w,0.0001)*vec2<f32>(0.5,-0.5)+0.5;
    var vel=(v.uv-puv)*motion.params.x;
    let len=length(vel);
    if pc.w<=0.0 || len*f32(textureDimensions(source).y)<0.75 {return c;}
    // Limit the shutter footprint in screen-height units on wide viewports.
    let dims_ratio=f32(textureDimensions(source).x)/f32(textureDimensions(source).y);
    let screen_len=length(vel*vec2<f32>(dims_ratio,1.0));
    vel*=min(1.0,0.012/max(screen_len,0.00001));
    let coord=vec2<f32>(v.pos.x,f32(textureDimensions(source).y)-v.pos.y);
    let j=fract(52.9829189*fract(dot(coord,vec2<f32>(0.06711056,0.00583715))))-0.5;
    // Resolved color can include MSAA coverage from both sides of a depth edge.
    // Protect the receiver's whole pixel neighbourhood, not only the taps.
    let depth_margin=max(0.015,z*0.02);
    let dims=vec2<f32>(textureDimensions(depth));
    let pixel=1.0/dims;
    for(var y=-1;y<=1;y++) {
        for(var x=-1;x<=1;x++) {
            let neighbour=z_at(v.uv+vec2<f32>(f32(x),f32(y))*pixel);
            if neighbour<0.05 || (neighbour>=899.0)!=(z>=899.0)
                || abs(neighbour-z)>depth_margin {return c;}
        }
    }
    var accum=c.rgb;var weights=1.0;
    for(var i=0u;i<9u;i++){
        let uv=v.uv+vel*((f32(i)+0.5+j)/9.0-0.5);
        if any(uv<pixel*0.5) || any(uv>1.0-pixel*0.5) {continue;}
        // Validate the entire bilinear footprint so bright background and
        // first-person pixels cannot bleed across a moving silhouette.
        let depths=textureGather(0,depth,linear_sampler,uv);
        if all(depths>=vec4<f32>(0.05))
            && all((depths>=vec4<f32>(899.0))==vec4<bool>(z>=899.0))
            && all(abs(depths-z)<=vec4<f32>(depth_margin)) {
            accum+=textureSampleLevel(source,linear_sampler,uv,0.0).rgb;weights+=1.0;
        }
    }
    return vec4<f32>(accum/weights,c.a);
}
fn linear(c:vec3<f32>)->vec3<f32>{
    let x=clamp(c,vec3<f32>(0.0),vec3<f32>(1.0));
    return select(x/12.92,pow((x+0.055)/1.055,vec3<f32>(2.4)),x>vec3<f32>(0.04045));
}
fn rgba_luma(uv:vec2<f32>)->vec4<f32>{
    return textureSampleLevel(source,linear_sampler,uv,0.0);
}
fn hash12(p:vec2<f32>)->f32{
    var p3=fract(p.xyx*0.1031);
    p3+=dot(p3,p3.yzx+33.33);
    return fract((p3.x+p3.y)*p3.z);
}
fn fxaa(v:Out)->vec3<f32>{
    let tx=1.0/vec2<f32>(textureDimensions(source));
    let m=rgba_luma(v.uv);
    let nw=rgba_luma(v.uv+vec2<f32>(-1.0,-1.0)*tx);
    let ne=rgba_luma(v.uv+vec2<f32>(1.0,-1.0)*tx);
    let sw=rgba_luma(v.uv+vec2<f32>(-1.0,1.0)*tx);
    let se=rgba_luma(v.uv+vec2<f32>(1.0,1.0)*tx);
    let lo=min(m.a,min(min(nw.a,ne.a),min(sw.a,se.a)));
    let hi=max(m.a,max(max(nw.a,ne.a),max(sw.a,se.a)));
    let contrast=hi-lo;var col=m.rgb;
    if contrast>max(0.0312,hi*0.10) {
        var dir=vec2<f32>(-((nw.a+ne.a)-(sw.a+se.a)),(nw.a+sw.a)-(ne.a+se.a));
        let reduce=max((nw.a+ne.a+sw.a+se.a)*0.03125,0.0078125);
        dir=clamp(dir/(min(abs(dir.x),abs(dir.y))+reduce),vec2<f32>(-8.0),vec2<f32>(8.0))*tx;
        let a=0.5*(rgba_luma(v.uv-dir/6.0)+rgba_luma(v.uv+dir/6.0));
        let b=a*0.5+0.25*(rgba_luma(v.uv-dir*0.5)+rgba_luma(v.uv+dir*0.5));
        col=select(b.rgb,a.rgb,b.a<lo||b.a>hi);
    }
    let blur=(nw.rgb+ne.rgb+sw.rgb+se.rgb)*0.25;
    col+=(m.rgb-blur)*finish.z*(1.0-smoothstep(0.04,0.22,contrast));
    // Source iA uses the output framebuffer's fragment coordinates, not
    // the scaled LDR texture coordinates. Y is flipped by the WGPU viewport.
    let coord=vec2<f32>(v.pos.x,finish.w-v.pos.y);
    let seed=coord+fract(finish.x*vec2<f32>(7.31,3.17))*vec2<f32>(311.7,173.3);
    let g=hash12(seed)+hash12(seed+57.3)-1.0;
    let l=dot(col,vec3<f32>(0.299,0.587,0.114));
    col+=g*finish.y*mix(1.0,0.30,smoothstep(0.25,0.9,l))*(0.35+0.65*smoothstep(0.0,0.08,l));
    col+=(hash12(coord*1.37+11.0)+hash12(coord*0.71+3.0)-1.0)/255.0;
    return clamp(col,vec3<f32>(0.0),vec3<f32>(1.0));
}
@fragment fn fs_fxaa_srgb(v:Out)->@location(0) vec4<f32>{
    return vec4<f32>(linear(fxaa(v)),1.0);
}
@fragment fn fs_fxaa_unorm(v:Out)->@location(0) vec4<f32>{
    return vec4<f32>(fxaa(v),1.0);
}
