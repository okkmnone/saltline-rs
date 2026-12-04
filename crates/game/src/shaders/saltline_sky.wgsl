// Camera-locked maritime dawn: source-family horizon and cloud field with
// real world-space sun and view-ray direction. This is not post-processing.
struct Camera {
    view_proj:mat4x4<f32>,
    eye:vec4<f32>,
    fog:vec4<f32>,
    sun:vec4<f32>,
    inverse_view_proj:mat4x4<f32>,
    viewport:vec4<f32>,
};
@group(0) @binding(0) var<uniform> camera:Camera;
@group(1) @binding(0) var sky_noise_texture:texture_2d<f32>;
@group(1) @binding(1) var sky_noise_sampler:sampler;
struct Output {
    @builtin(position) position:vec4<f32>,
    @location(0) uv:vec2<f32>,
};
@vertex fn vs_main(@builtin(vertex_index) id:u32)->Output {
    var p=array<vec2<f32>,3>(
        vec2<f32>(-1.0,-1.0),vec2<f32>(3.0,-1.0),vec2<f32>(-1.0,3.0)
    );
    var out:Output;
    out.position=vec4<f32>(p[id],0.0,1.0);
    out.uv=p[id]*0.5+vec2<f32>(0.5,0.5);
    return out;
}
// Browser Oy()/Ug()/n2(): a seeded 256x256 xorshift texture, sampled
// linear/repeat with cubic intra-cell coordinates and no mip chain.
fn clouds(v:vec2<f32>)->f32 {
    let cell=floor(v);
    let f=fract(v);
    let blend=f*f*(3.0-2.0*f);
    let uv=(cell+blend+vec2<f32>(0.5))/256.0;
    return textureSampleLevel(
        sky_noise_texture,sky_noise_sampler,uv,0.0
    ).r;
}
// Source H6()/fbm5: five rotated scales produce one continuous
// maritime overcast instead of angular 2-3 octave silhouette fragments.
// Small high-frequency terms are low amplitude so they cannot cut holes.
fn cloud_fbm5(position:vec2<f32>)->f32 {
    var p=position;
    var value=0.0;
    var amplitude=0.5;
    for (var i=0; i<5; i=i+1) {
        value+=clouds(p)*amplitude;
        p=mat2x2<f32>(vec2<f32>(1.6,1.2),
            vec2<f32>(-1.2,1.6))*p+vec2<f32>(17.3);
        amplitude*=0.5;
    }
    return value/0.96875;
}
// Browser H6() uses the same rotated gradient-noise basis at three and
// five octaves. Keep the low-frequency domain warp separate from cloud
// density; reusing five octaves for both made the native deck form sharp,
// glass-like radial shards absent from the reference.
fn cloud_fbm3(position:vec2<f32>)->f32 {
    var p=position;
    var value=0.0;
    var amplitude=0.5;
    for (var i=0; i<3; i=i+1) {
        value+=clouds(p)*amplitude;
        p=mat2x2<f32>(vec2<f32>(1.6,1.2),
            vec2<f32>(-1.2,1.6))*p+vec2<f32>(17.3);
        amplitude*=0.5;
    }
    return value/0.875;
}
fn shade_sky(d:vec3<f32>,environment_capture:bool)->vec4<f32> {
    let h=max(d.y,0.0);
    let sun_dir=normalize(camera.sun.xyz);
    let mu=dot(d,sun_dir);
    let s=max(mu,0.0);
    let ts=clamp(dot(normalize(d.xz+vec2<f32>(0.00001)),
        normalize(sun_dir.xz))*0.5+0.5,0.0,1.0);
    let horizon_sun=vec3<f32>(0.95,0.55,0.28);
    let horizon_away=vec3<f32>(0.16,0.22,0.30);
    let sun_color=vec3<f32>(1.0,0.72,0.42);
    // Source Ng() horizonColor(): warm slit only toward the low sun.
    var hc=mix(horizon_away,
        horizon_away*1.25+vec3<f32>(0.05,0.03,0.02),
        smoothstep(0.2,0.75,ts));
    hc=mix(hc,horizon_sun*vec3<f32>(1.9,1.55,1.2),pow(ts,6.0));
    hc=mix(hc,vec3<f32>(3.4,2.04,0.816),pow(ts,34.0));
    let mid=mix(vec3<f32>(0.15,0.24,0.36),
        vec3<f32>(0.72,0.50,0.34),pow(ts,3.0));
    var clear=mix(hc,mid,smoothstep(0.0,0.17,h));
    clear=mix(clear,vec3<f32>(0.085,0.145,0.24),
        smoothstep(0.10,0.50,h));
    clear+=sun_color*vec3<f32>(1.0,0.86,0.68)
        *(pow(s,8.0)*0.14+pow(s,64.0)*0.55
        +pow(s,600.0)*2.2+pow(s,6000.0)*14.0);
    // Cloud strata use the browser's directional UV and windy domain warp.
    let q=d.xz/(h+0.10)*vec2<f32>(0.62,0.95)
        +vec2<f32>(-0.012,0.004)*camera.fog.w;
    let warp=cloud_fbm3(q*0.45+vec2<f32>(7.1));
    let qq=q+vec2<f32>((warp-0.5)*1.3);
    var dens=cloud_fbm5(qq);
    let ridged=1.0-abs(2.0*cloud_fbm3(qq*3.1+vec2<f32>(5.0))-1.0);
    dens=dens*0.86+(ridged-0.6)*0.16*smoothstep(0.03,0.25,h);
    let big=clouds(q*0.19+vec2<f32>(3.7));
    let body=dens*0.74+big*0.36;
    var cov=smoothstep(0.31,0.50,body);
    let edge=mix(0.030,0.285,pow(ts,1.7));
    let rag=(clouds(q*0.9+vec2<f32>(11.0))-0.5)*0.16
        +(dens-0.5)*0.10;
    let deck=smoothstep(edge-0.035,edge+0.11,
        h+rag*(0.35+ts));
    cov*=deck;
    let hole=smoothstep(0.972,0.9985,mu+(dens-0.5)*0.012);
    cov*=1.0-0.93*hole;
    let sun_xz=normalize(sun_dir.xz);
    let toward_light=cloud_fbm5(qq+sun_xz*0.22);
    let relief=clamp((dens-toward_light)*4.5+0.5,0.0,1.0);
    let thick=smoothstep(0.40,0.72,body);
    var cool=mix(vec3<f32>(0.155,0.195,0.255),
        vec3<f32>(0.030,0.042,0.064),thick);
    cool*=0.55+0.90*relief*relief;
    cool+=vec3<f32>(0.07,0.10,0.15)*pow(1.0-thick,3.0);
    let near_sun=pow(ts,5.0)*exp(-max(h-edge,0.0)*4.5)*0.9
        +pow(s,7.0)*0.9;
    var warm=horizon_sun*vec3<f32>(1.30,0.66,0.40)
        *near_sun*(0.05+2.2*relief*relief*relief)*1.15;
    let rim=cov*(1.0-cov)*4.0;
    warm+=sun_color*rim*pow(ts,4.0)
        *(0.5+1.6*pow(s,6.0))*(1.0-0.85*hole);
    var cloud_color=cool+warm;
    cloud_color=mix(cloud_color,hc*0.55+cloud_color*0.45,
        exp(-h*11.0));
    var sky=mix(clear,cloud_color,cov*0.985);
    let scud=smoothstep(0.55,0.85,
        cloud_fbm3(q*vec2<f32>(0.55,1.9)+vec2<f32>(31.0)))
        *(1.0-deck)*smoothstep(0.02,0.10,h)*0.55
        *(1.0-0.8*hole);
    let scud_color=mix(vec3<f32>(0.10,0.11,0.14),
        horizon_sun*1.5,pow(ts,3.0))
        +sun_color*pow(s,24.0)*2.0;
    sky=mix(sky,scud_color,scud);
    let veil=(1.0-cov*0.92)*(1.0-scud*0.7);
    if !environment_capture {
        let disk=smoothstep(0.999905,0.999955,mu);
        sky+=vec3<f32>(1.0,0.80,0.52)*disk*110.0*veil;
    }
    if d.y<0.0 {
        let t=clamp(-d.y*5.0,0.0,1.0);
        let low=mix(
            horizon_away*0.42,
            vec3<f32>(0.060,0.064,0.070),
            select(0.0,1.0,environment_capture)
        )+horizon_sun*0.55*pow(ts,6.0)*exp(d.y*7.0);
        sky=mix(hc+sun_color*pow(s,48.0)*1.5,low,
            smoothstep(0.0,1.0,t));
    }
    if environment_capture {
        // Browser Vy(): uEnv=1 caps the PMREM source radiance at 6 and
        // suppresses the tiny direct solar disk before prefiltering.
        sky=min(sky,vec3<f32>(6.0));
    }
    return vec4<f32>(max(sky,vec3<f32>(0.0)),1.0);
}

@fragment fn fs_main(in:Output)->@location(0) vec4<f32> {
    let ndc=vec4<f32>(in.uv*2.0-vec2<f32>(1.0),1.0,1.0);
    let world=camera.inverse_view_proj*ndc;
    let d=normalize(world.xyz/world.w-camera.eye.xyz);
    return shade_sky(d,false);
}

// Vy() captures untone-mapped sky radiance on six 90-degree faces.
@fragment fn fs_environment(in:Output)->@location(0) vec4<f32> {
    let direction=cube_uv_direction(in.position.xy,camera.viewport.x,0.0);
    return shade_sky(direction,true);
}
