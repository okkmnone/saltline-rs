// Generic world composite. Source-compatible filmic tone mapping is always
// applied to the HDR scene; edge AA and contact AO remain independently gated.
// The retained HUD is composited afterwards in display-linear space.

@group(0) @binding(0) var world_texture:texture_2d<f32>;
@group(0) @binding(1) var world_sampler:sampler;
struct PostParams {
    flags:vec4<f32>,
    adaptation:vec4<f32>,
    bloom:vec4<f32>,
};
@group(0) @binding(2) var<uniform> post_params:PostParams;
@group(0) @binding(3) var scene_depth:texture_2d<f32>;
@group(0) @binding(4) var scene_luminance:texture_2d<f32>;
@group(0) @binding(5) var bloom_texture:texture_2d<f32>;
struct SunParams { screen:vec4<f32>, color_strength:vec4<f32> };
@group(0) @binding(6) var<uniform> sun:SunParams;
@group(0) @binding(7) var lens_dirt:texture_2d<f32>;
@group(0) @binding(8) var lens_streak:texture_2d<f32>;

// Browser nA() flare: diffraction spikes, four ghosts, and an opposing halo.
// Flip screen Y so the source's GLSL angles remain intact.
fn source_flare(uv:vec2<f32>,visibility:f32)->vec3<f32> {
    let aspect=vec2<f32>(sun.screen.w,-1.0);
    let p=(uv-0.5)*aspect;
    let s=(sun.screen.xy-0.5)*aspect;
    let delta=p-s;
    let r=length(delta);
    let theta=atan2(delta.y,delta.x);
    let tint=sun.color_strength.rgb;
    let spikes=pow(abs(cos(theta*3.0+0.4)),24.0)+0.6*pow(abs(cos(theta*4.0-1.1)),40.0);
    var c=tint*(0.020/(r*r*9.0+0.010)+0.10*exp(-r*3.2));
    c+=tint*spikes*0.30*exp(-r*5.5);
    let k0=length(p+s*0.38);
    let k1=length(p+s*0.82);
    let k2=length(p+s*1.35);
    let k3=length(p-s*0.45);
    var g=vec3<f32>(0.30,0.75,0.55)*(1.0-smoothstep(0.06,0.085,k0))*0.050;
    g+=vec3<f32>(0.85,0.45,0.25)*(1.0-smoothstep(0.030,0.045,k1))*0.075;
    g+=vec3<f32>(0.35,0.50,0.95)*(1.0-smoothstep(0.12,0.17,k2))*(0.4+0.6*smoothstep(0.05,0.16,k2))*0.040;
    g+=vec3<f32>(0.80,0.70,0.35)*(1.0-smoothstep(0.018,0.030,k3))*0.060;
    let hr=length(p+s*0.15);
    let ring=(hr-0.52)*16.0;
    g+=vec3<f32>(0.45,0.55,0.85)*exp(-ring*ring)*0.035*smoothstep(0.1,0.5,length(s));
    c+=g*tint*2.4;
    return c*visibility;
}


struct Out {
    @builtin(position) position:vec4<f32>,
    @location(0) uv:vec2<f32>,
};
@vertex fn vs_main(@builtin(vertex_index) id:u32)->Out {
    var vertices=array<vec2<f32>,3>(
        vec2<f32>(-1.0,-1.0),vec2<f32>(3.0,-1.0),vec2<f32>(-1.0,3.0)
    );
    var result:Out;
    result.position=vec4<f32>(vertices[id],0.0,1.0);
    result.uv=vec2<f32>(0.5+vertices[id].x*0.5,0.5-vertices[id].y*0.5);
    return result;
}
fn luminance(c:vec3<f32>)->f32 {
    return dot(c,vec3<f32>(0.2126,0.7152,0.0722));
}
fn depth_at(pixel:vec2<i32>, dims:vec2<i32>)->f32 {
    let d=textureLoad(
        scene_depth, clamp(pixel,vec2<i32>(0),dims-vec2<i32>(1)), 0
    ).r;
    return select(min(d,60.0),60.0,d<0.05);
}
fn ambient_occlusion(uv:vec2<f32>)->f32 {
    let dims=vec2<i32>(textureDimensions(scene_depth,0));
    let coord=clamp(vec2<i32>(uv*vec2<f32>(dims)),vec2<i32>(0),dims-vec2<i32>(1));
    let center=textureLoad(scene_depth,coord,0).r;
    if center>=59.9 || center<=0.00001 { return 1.0; }
    let offsets=array<vec2<i32>,4>(
        vec2<i32>(3,0),vec2<i32>(0,3),
        vec2<i32>(7,5),vec2<i32>(-5,7)
    );
    var blocked=0.0;
    for (var i=0u;i<4u;i=i+1u) {
        let a=depth_at(coord+offsets[i],dims);
        let b=depth_at(coord-offsets[i],dims);
        let slope=abs(a-b)*0.38;
        let approach=max(center-min(a,b)-slope,0.0);
        let close=smoothstep(0.035,0.38,approach)
            *(1.0-smoothstep(0.9,2.25,approach));
        blocked+=close;
    }
    return 1.0-clamp(blocked*0.125,0.0,0.49);
}

// Three.js/Filament AgX fit used by the reference post-grade.
fn agx_contrast(x:vec3<f32>)->vec3<f32> {
    let x2=x*x;
    let x4=x2*x2;
    return 15.5*x4*x2-40.14*x4*x+31.96*x4
        -6.868*x2*x+0.4298*x2+0.1191*x-0.00232;
}
fn agx_tonemap(input_color:vec3<f32>)->vec3<f32> {
    let srgb_to_rec2020=mat3x3<f32>(
        vec3<f32>(0.6274,0.0691,0.0164),
        vec3<f32>(0.3293,0.9195,0.0880),
        vec3<f32>(0.0433,0.0113,0.8956)
    );
    let rec2020_to_srgb=mat3x3<f32>(
        vec3<f32>(1.6605,-0.1246,-0.0182),
        vec3<f32>(-0.5876,1.1329,-0.1006),
        vec3<f32>(-0.0728,-0.0083,1.1187)
    );
    let inset=mat3x3<f32>(
        vec3<f32>(0.856627153315983,0.137318972929847,0.11189821299995),
        vec3<f32>(0.0951212405381588,0.761241990602591,0.0767994186031903),
        vec3<f32>(0.0482516061458583,0.101439036467562,0.811302368396859)
    );
    let outset=mat3x3<f32>(
        vec3<f32>(1.1271005818144368,-0.1413297634984383,-0.14132976349843826),
        vec3<f32>(-0.11060664309660323,1.157823702216272,-0.11060664309660294),
        vec3<f32>(-0.016493938717834573,-0.016493938717834257,1.2519364065950405)
    );
    let min_ev=-12.47393;
    let max_ev=4.026069;
    var color=inset*(srgb_to_rec2020*input_color);
    color=clamp(
        (log2(max(color,vec3<f32>(1e-10)))-min_ev)/(max_ev-min_ev),
        vec3<f32>(0.0),vec3<f32>(1.0)
    );
    color=agx_contrast(color);
    let l=luminance(color);
    color=pow(max(color,vec3<f32>(0.0)),vec3<f32>(1.18));
    color=l+(color-vec3<f32>(l))*1.22;
    color=outset*color;
    color=pow(max(color,vec3<f32>(0.0)),vec3<f32>(2.2));
    return clamp(rec2020_to_srgb*color,vec3<f32>(0.0),vec3<f32>(1.0));
}

// ACES Hill/RRT fit used by the reference; the final grade blends 25% AgX.
fn aces_rtt_odt(v:vec3<f32>)->vec3<f32> {
    let a=v*(v+0.0245786)-0.000090537;
    let b=v*(0.983729*v+0.4329510)+0.238081;
    return a/b;
}
fn aces_tonemap(color:vec3<f32>)->vec3<f32> {
    let input_matrix=mat3x3<f32>(
        vec3<f32>(0.59719,0.07600,0.02840),
        vec3<f32>(0.35458,0.90834,0.13383),
        vec3<f32>(0.04823,0.01566,0.83777)
    );
    let output_matrix=mat3x3<f32>(
        vec3<f32>(1.60475,-0.10208,-0.00327),
        vec3<f32>(-0.53108,1.10813,-0.07276),
        vec3<f32>(-0.07367,-0.00605,1.07602)
    );
    return clamp(
        output_matrix*aces_rtt_odt(input_matrix*(color*1.3)),
        vec3<f32>(0.0),vec3<f32>(1.0)
    );
}

fn source_film_grade(hdr_color:vec3<f32>)->vec3<f32> {
    let aces=aces_tonemap(hdr_color);
    let agx=agx_tonemap(hdr_color);
    var color=mix(aces,agx,0.25);
    let l=luminance(color);
    let shadows=vec3<f32>(0.80,1.01,1.13);
    let highlights=vec3<f32>(1.07,1.0,0.90);
    color*=mix(shadows,highlights,smoothstep(0.03,0.55,l));
    color=mix(color,color*color*(vec3<f32>(3.0)-2.0*color),0.22);
    color=color*0.988+vec3<f32>(0.006,0.0085,0.011);
    return clamp(color,vec3<f32>(0.0),vec3<f32>(1.0));
}

@fragment fn fs_main(in:Out)->@location(0) vec4<f32> {
    let base=textureSample(world_texture,world_sampler,in.uv);
    let uv=clamp(in.uv,vec2<f32>(0.001),vec2<f32>(0.999));
    var color=base.rgb;
    if post_params.flags.x>0.5 {
        let pixel=1.0/vec2<f32>(textureDimensions(world_texture,0));
        let a=textureSample(world_texture,world_sampler,uv+pixel*vec2<f32>(-0.8,-0.8)).rgb;
        let b=textureSample(world_texture,world_sampler,uv+pixel*vec2<f32>(0.8,-0.8)).rgb;
        let c=textureSample(world_texture,world_sampler,uv+pixel*vec2<f32>(-0.8,0.8)).rgb;
        let d=textureSample(world_texture,world_sampler,uv+pixel*vec2<f32>(0.8,0.8)).rgb;
        let average=(a+b+c+d)*0.25;
        let difference=abs(luminance(base.rgb)-luminance(average));
        let aa=smoothstep(0.045,0.24,difference)*0.33;
        color=mix(color,average,aa);
    }
    if post_params.flags.y>0.5 {
        color*=ambient_occlusion(uv);
    }
    let metered_luminance=max(
        textureLoad(scene_luminance,vec2<i32>(0,0),0).r,0.0001
    );
    // Game-owned parameters match the browser's key=.12, clamp=[.6,2],
    // exponent .85. Generic renderers can disable automatic exposure.
    let adapted=clamp(
        pow(post_params.adaptation.x/metered_luminance,0.85),
        post_params.adaptation.y,
        post_params.adaptation.z
    );
    let exposure=max(post_params.flags.z,0.1)
        *mix(1.0,adapted,post_params.adaptation.w);
    let contrast=max(post_params.flags.w,0.5);
    let bloom=textureSample(bloom_texture,world_sampler,uv).rgb;
    color=mix(color,bloom,post_params.bloom.x);
    var dirt=vec3<f32>(0.0);
    if post_params.bloom.y>0.0 {
        dirt=textureSample(lens_dirt,world_sampler,uv).rgb;
        color+=bloom*dirt*post_params.bloom.y;
    }
    if post_params.bloom.z>0.0 {
        color+=textureSample(lens_streak,world_sampler,uv).rgb*vec3<f32>(0.45,0.62,1.0)*post_params.bloom.z;
    }
    let vis=textureLoad(scene_luminance,vec2<i32>(0,0),0).g*sun.screen.z;
    if vis>0.002 && sun.color_strength.w>0.0 {
        color+=source_flare(uv,vis)*sun.color_strength.w*(1.0+dirt*1.5);
    }
    color=source_film_grade(color*exposure);
    color=pow(clamp(color,vec3<f32>(0.0),vec3<f32>(1.0)),vec3<f32>(contrast));
    let dims=vec2<f32>(textureDimensions(world_texture,0));
    let aspect=dims.x/max(dims.y,1.0);
    let centered=(uv-vec2<f32>(0.5))*vec2<f32>(aspect,1.0);
    let radius_squared=dot(centered,centered)/(0.25*(aspect*aspect+1.0));
    let vignette_radius=smoothstep(0.15,1.05,radius_squared);
    let vignette=1.0-0.30*vignette_radius*vignette_radius*(3.0-2.0*vignette_radius);
    color*=vignette;
    if post_params.bloom.w>0.5 {
        // Browser nA writes encoded display color, with luma in alpha, for iA.
        let c=clamp(color,vec3<f32>(0.0),vec3<f32>(1.0));
        let encoded=select(c*12.92,1.055*pow(c,vec3<f32>(1.0/2.4))-0.055,c>vec3<f32>(0.0031308));
        return vec4<f32>(encoded,dot(encoded,vec3<f32>(0.299,0.587,0.114)));
    }
    return vec4<f32>(color,base.a);
}
