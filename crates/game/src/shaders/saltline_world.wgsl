// Procedural physically motivated materials. No images, normal maps, or external assets.
struct Camera {
    view_proj:mat4x4<f32>,
    eye:vec4<f32>,
    fog:vec4<f32>,
    sun:vec4<f32>,
    inverse_view_proj:mat4x4<f32>,
    viewport:vec4<f32>,
};
@group(0) @binding(0) var<uniform> camera:Camera;
@group(1) @binding(0) var water_mask:texture_2d<f32>;
@group(1) @binding(1) var water_sampler:sampler;
@group(2) @binding(0) var sun_shadow_texture:texture_depth_2d;
@group(2) @binding(1) var sun_shadow_sampler:sampler_comparison;
struct SunShadow {
    light_view_proj:mat4x4<f32>,
    params:vec4<f32>,
};
@group(2) @binding(2) var<uniform> sun_shadow:SunShadow;
@group(2) @binding(3) var sun_shadow_raw:texture_2d<f32>;
struct GpuLight {
    position_radius:vec4<f32>,
    color_intensity:vec4<f32>,
};
struct PortLights {
    lights:array<GpuLight,8>,
    count:vec4<u32>,
};
@group(3) @binding(0) var<uniform> port_lights:PortLights;
// Spherically filtered sky radiance, resampled for the native PBR pass.
@group(1) @binding(9) var prefiltered_environment:texture_2d<f32>;
@group(1) @binding(10) var environment_sampler:sampler;
@group(1) @binding(11) var diffuse_environment:texture_2d<f32>;

fn environment_uv(direction:vec3<f32>)->vec2<f32> {
    let d=normalize(direction);
    return vec2<f32>(
        fract(atan2(d.x,d.z)/6.283185307179586+0.5),
        0.5-asin(clamp(d.y,-1.0,1.0))/3.141592653589793
    );
}
// Three.js GGX uses the correlated Smith visibility and a Schlick Fresnel fit.
fn direct_ggx(n:vec3<f32>,v:vec3<f32>,l:vec3<f32>,f0:vec3<f32>,rough:f32)->vec3<f32> {
    let sum=v+l;
    let h=sum*inverseSqrt(max(dot(sum,sum),1e-8));
    let nv=clamp(dot(n,v),0.0,1.0);
    let nl=clamp(dot(n,l),0.0,1.0);
    let nh=clamp(dot(n,h),0.0,1.0);
    let vh=clamp(dot(v,h),0.0,1.0);
    let alpha=rough*rough;
    let alpha2=alpha*alpha;
    let denom=(1.0-nh*nh)+alpha2*nh*nh;
    let distribution=alpha2/(3.141592653589793*denom*denom);
    let visibility=0.5/max(
        nl*sqrt(alpha2+(1.0-alpha2)*nv*nv)+nv*sqrt(alpha2+(1.0-alpha2)*nl*nl),
        1e-6
    );
    let fresnel=exp2((-5.55473*vh-6.98316)*vh);
    return mix(f0,vec3<f32>(1.0),fresnel)*(visibility*distribution);
}
fn environment_brdf_approx(n_dot_v:f32,roughness:f32)->vec2<f32> {
    let c0=vec4<f32>(-1.0,-0.0275,-0.572,0.022);
    let c1=vec4<f32>(1.0,0.0425,1.04,-0.04);
    let r=roughness*c0+c1;
    let a004=min(r.x*r.x,exp2(-9.28*n_dot_v))*r.x+r.y;
    return vec2<f32>(-1.04,1.04)*a004+r.zw;
}
struct SourceMaterial {
    color:vec4<f32>,
    wet:vec4<f32>,
    macro_params:vec4<f32>,
    texture_params:vec4<f32>,
    pbr_params:vec4<f32>,
    flags:vec4<u32>,
};
@group(1) @binding(8) var<storage,read> source_materials:array<SourceMaterial>;
struct PlanarReflection {
    reflected_view_proj:mat4x4<f32>,
    params:vec4<f32>,
};
@group(1) @binding(2) var reflected_world:texture_2d<f32>;
@group(1) @binding(3) var reflected_sampler:sampler;
@group(1) @binding(4) var<uniform> mirror:PlanarReflection;
@group(1) @binding(5) var detail_atlas:texture_2d<f32>;
@group(1) @binding(6) var detail_sampler:sampler;
@group(1) @binding(7) var normal_atlas:texture_2d<f32>;
// Source Tn.paint() fields, baked once from its original paintDmg/noise recipe.
@group(1) @binding(16) var authored_paint_color:texture_2d<f32>;
@group(1) @binding(17) var authored_paint_pbr:texture_2d<f32>;
@group(1) @binding(18) var yard_decals:texture_2d<f32>;


fn shadow_offset(index:u32,count:u32,phase:f32)->vec2<f32> {
    let radius=sqrt((f32(index)+0.5)/f32(count));
    let theta=f32(index)*2.39996323+phase;
    // Source qy() generates its offsets in bottom-left shadow-map coordinates.
    return radius*vec2<f32>(cos(theta),-sin(theta));
}

fn shadow_depth(uv:vec2<f32>)->f32 {
    let size=i32(sun_shadow.params.x);
    let texel=clamp(vec2<i32>(uv*f32(size)),vec2<i32>(0),vec2<i32>(size-1));
    return textureLoad(sun_shadow_raw,texel,0).r;
}

// Source qy(): receiver plane bias, blocker search and distance-based penumbra.
fn directional_shadow(pos:vec3<f32>,normal:vec3<f32>,screen:vec2<f32>)->f32 {
    if sun_shadow.params.z<0.5 || camera.sun.w>0.5 { return 1.0; }
    let matrix=sun_shadow.light_view_proj;
    let clip=matrix*vec4<f32>(pos+normal*0.02,1.0);
    let sc=clip.xyz*vec3<f32>(0.5,-0.5,1.0)+vec3<f32>(0.5,0.5,0.0);
    let dx=dpdx(sc);
    let dy=dpdy(sc);
    if any(sc.xy<vec2<f32>(0.0)) || any(sc.xy>vec2<f32>(1.0)) || sc.z<0.0 || sc.z>1.0 {
        return 1.0;
    }
    let texel=sun_shadow.params.y;
    let determinant=dx.x*dy.y-dx.y*dy.x;
    var slope=vec2<f32>(0.0);
    if abs(determinant)>1e-12 {
        slope=vec2<f32>(dy.y*dx.z-dx.y*dy.z,dx.x*dy.z-dy.x*dx.z)/determinant;
    }
    let max_slope=0.003/texel;
    slope=clamp(slope,vec2<f32>(-max_slope),vec2<f32>(max_slope));
    let receiver=sc.z-0.00012-(abs(slope.x)+abs(slope.y))*texel*0.35;
    let uv_per_meter=0.5*vec2<f32>(
        length(vec3<f32>(matrix[0].x,matrix[1].x,matrix[2].x)),
        length(vec3<f32>(matrix[0].y,matrix[1].y,matrix[2].y))
    );
    let meters_per_depth=1.0/length(vec3<f32>(matrix[0].z,matrix[1].z,matrix[2].z));
    let source_x=select(screen.x,camera.viewport.x-screen.x,camera.eye.w<0.0);
    let source_pixel=vec2<f32>(source_x,camera.viewport.y-screen.y);
    let phase=fract(52.9829189*fract(dot(source_pixel,vec2<f32>(0.06711056,0.00583715))))*6.2831853;
    var blockers=0.0;
    var blocker_depth=0.0;
    for (var i=0u;i<8u;i++) {
        let offset=shadow_offset(i,8u,phase)*0.55*uv_per_meter;
        let depth=shadow_depth(sc.xy+offset);
        if depth<receiver+dot(offset,slope) {
            blocker_depth+=depth;
            blockers+=1.0;
        }
    }
    if blockers==0.0 { return 1.0; }
    let separation=max(receiver-blocker_depth/blockers,0.0)*meters_per_depth;
    let penumbra=clamp(separation*0.022,0.012,0.60);
    let radius=max(penumbra*uv_per_meter,vec2<f32>(texel*1.25));
    var visible=0.0;
    let taps=u32(clamp(sun_shadow.params.w,1.0,16.0));
    for (var i=0u;i<taps;i++) {
        let offset=shadow_offset(i,taps,phase+1.7)*radius;
        visible+=step(receiver+dot(offset,slope),shadow_depth(sc.xy+offset));
    }
    let edge=min(sc.xy,1.0-sc.xy);
    return mix(1.0,visible/f32(taps),smoothstep(0.0,0.02,min(edge.x,edge.y)));
}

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
    @location(9) uv:vec2<f32>,
};
struct VertexOut {
    @builtin(position) position:vec4<f32>,
    @location(0) normal:vec3<f32>,
    @location(1) world_pos:vec3<f32>,
    @location(2) tint:vec4<f32>,
    @location(3) surface:vec4<f32>,
    @location(4) local_pos:vec3<f32>,
    // Browser Bf() shader uses original object-space positions/normals.
    // Box primitives are unit geometry in the engine; scale them back into
    // their real model units before applying the reference mm-sized rain.
    @location(5) weapon_object_pos:vec3<f32>,
    @location(6) weapon_object_normal:vec3<f32>,
    @location(7) lens_forward:vec3<f32>,
    @location(8) lens_right:vec3<f32>,
    @location(9) lens_up:vec3<f32>,
    @location(10) lens_normal:vec3<f32>,
    @location(11) object_axis_x:vec3<f32>,
    @location(12) object_axis_y:vec3<f32>,
    @location(13) source_object_normal:vec3<f32>,
    @location(14) vertex_color:vec3<f32>,
    @location(15) uv:vec2<f32>,
};
// A continuous source-inspired 3-phalange skin: the four world-space joint
// locations are supplied by the authored right/left hand animation, while
// each GPU instance bends one nonuniform 16-sided tube through all joints.
struct SkinFrame {
    position:vec4<f32>,
    normal:vec3<f32>,
    axis_x:vec3<f32>,
    axis_y:vec3<f32>,
};
fn skin_finger(v:VertexIn)->SkinFrame {
    let joints=array<vec4<f32>,4>(v.model0,v.model1,v.model2,v.model3);
    let progress=clamp(v.pos.y,0.0,2.99999);
    let i=min(u32(floor(progress)),2u);
    let t=fract(progress);
    let a=joints[i].xyz;
    let b=joints[i+1u].xyz;
    var m0=b-a;
    var m1=b-a;
    if i>0u { m0=(b-joints[i-1u].xyz)*0.5; }
    if i<2u { m1=(joints[i+2u].xyz-a)*0.5; }
    let t2=t*t;
    let t3=t2*t;
    let point=(2.0*t3-3.0*t2+1.0)*a
        +(t3-2.0*t2+t)*m0
        +(-2.0*t3+3.0*t2)*b
        +(t3-t2)*m1;
    let derivative=(6.0*t2-6.0*t)*a
        +(3.0*t2-4.0*t+1.0)*m0
        +(-6.0*t2+6.0*t)*b
        +(3.0*t2-2.0*t)*m1;
    let axis=normalize(derivative);
    // Use the smoothly varying Hermite derivative for BOTH vertices and
    // normals, avoiding visible discontinuities at joint ring stations.
    // Fixed transverse axis avoids arbitrary 90-degree glove rotations
    // when a hand moves between nearly vertical and oblique poses.
    // Fallback applies only to a finger pointing almost exactly along X.
    let reference=select(vec3<f32>(1.0,0.0,0.0),
        vec3<f32>(0.0,1.0,0.0),abs(axis.x)>0.96);
    let right=normalize(cross(axis,reference));
    let upper=normalize(cross(right,axis));
    let radius=mix(joints[i].w,joints[i+1u].w,t);
    let surface=radius*(right*v.pos.x+upper*v.pos.z);
    var n=axis*sign(v.normal.y);
    if abs(v.normal.y)<0.5 {
        n=normalize(right*v.normal.x+upper*v.normal.z);
    }
    return SkinFrame(vec4<f32>(point+surface,1.0),n,right,upper);
}
@vertex fn vs_main(v:VertexIn)->VertexOut {
    var out:VertexOut;
    if v.surface.w>12.5 && v.surface.w<13.5 {
        let skin=skin_finger(v);
        out.position=camera.view_proj*skin.position;
        out.normal=skin.normal;
        out.world_pos=skin.position.xyz;
        out.weapon_object_pos=v.pos;
        out.weapon_object_normal=v.normal;
        out.source_object_normal=v.normal;
        out.object_axis_x=skin.axis_x;
        out.object_axis_y=skin.axis_y;
        out.lens_forward=vec3<f32>(0.0,0.0,-1.0);
        out.lens_right=vec3<f32>(1.0,0.0,0.0);
        out.lens_up=vec3<f32>(0.0,1.0,0.0);
        out.lens_normal=vec3<f32>(0.0,0.0,1.0);
    } else {
        let model=mat4x4<f32>(v.model0,v.model1,v.model2,v.model3);
        let world=model*vec4<f32>(v.pos,1.0);
        let transform=mat3x3<f32>(
            normalize(v.model0.xyz),normalize(v.model1.xyz),normalize(v.model2.xyz)
        );
        out.position=camera.view_proj*world;
        out.normal=normalize(transform*v.normal);
        out.world_pos=world.xyz;
        out.weapon_object_pos=v.pos*vec3<f32>(
            length(v.model0.xyz),length(v.model1.xyz),length(v.model2.xyz)
        );
        out.weapon_object_normal=v.normal;
        out.source_object_normal=v.normal;
        out.object_axis_x=normalize(transform*vec3<f32>(1.0,0.0,0.0));
        out.object_axis_y=normalize(transform*vec3<f32>(0.0,1.0,0.0));
        out.lens_forward=normalize(transform*vec3<f32>(0.0,0.0,-1.0));
        out.lens_right=normalize(transform*vec3<f32>(1.0,0.0,0.0));
        out.lens_up=normalize(transform*vec3<f32>(0.0,1.0,0.0));
        out.lens_normal=normalize(transform*vec3<f32>(0.0,-0.1,1.0));
    }
    out.tint=v.tint;
    out.vertex_color=v.color;
    out.surface=v.surface;
    out.local_pos=v.pos;
    out.uv=v.uv;
    return out;
}
fn hash2(p:vec2<f32>)->f32 {
    return fract(sin(dot(p,vec2<f32>(127.1,311.7)))*43758.5453);
}
fn hash3(p:vec3<f32>)->f32 {
    return fract(sin(dot(p,vec3<f32>(17.31,41.17,13.69)))*43758.5453);
}

// Direct WGSL translation of the browser h3()/slN3() material macro field.
fn source_material_hash(p:vec3<f32>)->f32 {
    var q=fract(p*0.3183099+vec3<f32>(0.71,0.113,0.419));
    q*=17.0;
    return fract(q.x*q.y*q.z*(q.x+q.y+q.z));
}
fn source_material_noise(x:vec3<f32>)->f32 {
    let i=floor(x);
    var f=fract(x);
    f=f*f*(vec3<f32>(3.0)-2.0*f);
    let x00=mix(source_material_hash(i),source_material_hash(i+vec3<f32>(1.0,0.0,0.0)),f.x);
    let x10=mix(source_material_hash(i+vec3<f32>(0.0,1.0,0.0)),source_material_hash(i+vec3<f32>(1.0,1.0,0.0)),f.x);
    let x01=mix(source_material_hash(i+vec3<f32>(0.0,0.0,1.0)),source_material_hash(i+vec3<f32>(1.0,0.0,1.0)),f.x);
    let x11=mix(source_material_hash(i+vec3<f32>(0.0,1.0,1.0)),source_material_hash(i+vec3<f32>(1.0,1.0,1.0)),f.x);
    return mix(mix(x00,x10,f.y),mix(x01,x11,f.y),f.z);
}
struct SourceMaterialSample {
    albedo:vec3<f32>,
    normal:vec3<f32>,
    roughness:f32,
    metallic:f32,
    ao:f32,
    wet:f32,
    alpha:f32,
};
fn source_material_pcg3(input:vec3<u32>)->vec3<u32> {
    var v=input;
    v=v*vec3<u32>(1664525u)+vec3<u32>(1013904223u);
    v.x=v.x+v.y*v.z;
    v.y=v.y+v.z*v.x;
    v.z=v.z+v.x*v.y;
    v=v^(v>>vec3<u32>(16u));
    v.x=v.x+v.y*v.z;
    v.y=v.y+v.z*v.x;
    v.z=v.z+v.x*v.y;
    return v;
}
fn source_material_hash3(cell:vec2<f32>,period:vec2<f32>,seed:f32)->vec3<f32> {
    let wrapped=cell-period*floor(cell/period);
    let random=source_material_pcg3(vec3<u32>(
        u32(wrapped.x+0.5),u32(wrapped.y+0.5),u32(seed+0.5)
    ));
    return vec3<f32>(random)*(1.0/4294967296.0);
}
fn source_material_gradient_noise(p:vec2<f32>,period:vec2<f32>,seed:f32)->f32 {
    let cell=floor(p);
    let f=fract(p);
    let u=f*f*f*(f*(f*6.0-15.0)+10.0);
    let a=source_material_hash3(cell,period,seed).xy*2.0-1.0;
    let b=source_material_hash3(cell+vec2<f32>(1.0,0.0),period,seed).xy*2.0-1.0;
    let c=source_material_hash3(cell+vec2<f32>(0.0,1.0),period,seed).xy*2.0-1.0;
    let d=source_material_hash3(cell+vec2<f32>(1.0,1.0),period,seed).xy*2.0-1.0;
    let n0=mix(dot(a,f),dot(b,f-vec2<f32>(1.0,0.0)),u.x);
    let n1=mix(dot(c,f-vec2<f32>(0.0,1.0)),dot(d,f-vec2<f32>(1.0,1.0)),u.x);
    return mix(n0,n1,u.y);
}
fn source_material_fbm(p:vec2<f32>,frequency:vec2<f32>,octaves:u32,seed:f32)->f32 {
    var f=frequency;
    var amplitude=0.5;
    var value=0.0;
    var total=0.0;
    for(var octave:u32=0u;octave<octaves;octave=octave+1u) {
        value+=amplitude*source_material_gradient_noise(p*f,f,seed+f32(octave)*7.0);
        total+=amplitude;
        amplitude*=0.5;
        f*=2.0;
    }
    return clamp(value/max(total,1e-5)*1.8+0.5,0.0,1.0);
}
fn source_material_voronoi(p:vec2<f32>,period:vec2<f32>,seed:f32)->vec4<f32> {
    let cell=floor(p);
    let local=fract(p);
    var nearest=9.0;
    var second=9.0;
    var identity=vec2<f32>(0.0);
    for(var y:i32=-1;y<=1;y=y+1) {
        for(var x:i32=-1;x<=1;x=x+1) {
            let offset=vec2<f32>(f32(x),f32(y));
            let random=source_material_hash3(cell+offset,period,seed);
            let delta=offset+random.xy-local;
            let distance=dot(delta,delta);
            if distance<nearest {
                second=nearest;
                nearest=distance;
                identity=vec2<f32>(random.z,fract(random.z*37.0+random.x*11.0));
            } else if distance<second {
                second=distance;
            }
        }
    }
    return vec4<f32>(sqrt(nearest),sqrt(second),identity);
}
fn source_material_scratch(uv:vec2<f32>,frequency:f32,seed:f32,width:f32,angle:f32,spread:f32,density:f32)->f32 {
    let p=uv*frequency;
    let cell=floor(p);
    let local=fract(p);
    var result=0.0;
    for(var y:i32=-1;y<=1;y=y+1) {
        for(var x:i32=-1;x<=1;x=x+1) {
            let offset=vec2<f32>(f32(x),f32(y));
            let random=source_material_hash3(cell+offset,vec2<f32>(frequency),seed);
            let random2=source_material_hash3(cell+offset,vec2<f32>(frequency),seed+31.0);
            let delta=offset+random.xy-local;
            let a=angle+(random.z-0.5)*spread;
            let direction=vec2<f32>(cos(a),sin(a));
            let along=dot(delta,direction);
            let across=dot(delta,vec2<f32>(-direction.y,direction.x));
            let length=0.15+random2.x*0.8;
            let line=(1.0-smoothstep(width*0.3,width,abs(across)))
                *(1.0-smoothstep(length*0.7,length,abs(along)))
                *step(random2.y,density)*(0.35+0.65*random2.z);
            result=max(result,line);
        }
    }
    return result;
}
fn source_material_linear(color:vec3<f32>)->vec3<f32> {
    return pow(color,vec3<f32>(2.2));
}
struct SourceMaterialPattern {
    color:vec3<f32>,
    height:f32,
    roughness:f32,
    metallic:f32,
    ao:f32,
    alpha:f32,
};
fn source_material_pattern(
    family:u32,
    tint_mode:u32,
    uv:vec2<f32>,
    parameter:f32,
    seed:f32
)->SourceMaterialPattern {
    var color=vec3<f32>(1.0);
    var height=0.5;
    var roughness=0.92;
    var metallic=0.0;
    var ao=1.0;
    var alpha=1.0;
    if family==0u || family==16u { // source anodized and gunmetal: seeded wear, Voronoi grain and scratches
        let fine=source_material_fbm(uv,vec2<f32>(160.0),3u,1.0+seed);
        let mid=source_material_fbm(uv,vec2<f32>(12.0),4u,2.0+seed);
        let big=source_material_fbm(uv,vec2<f32>(2.0),4u,3.0+seed);
        let grain=source_material_voronoi(uv*200.0,vec2<f32>(200.0),4.0+seed);
        let wear=smoothstep(0.66,0.92,
            source_material_fbm(uv,vec2<f32>(4.0),5u,5.0+seed)+(fine-0.5)*0.1)*parameter;
        let scratch=source_material_scratch(
            uv,24.0,7.0+seed,0.011,1.2,6.3,0.32
        );
        let bright=clamp(wear*0.22+scratch*(0.3+0.4*parameter),0.0,1.0);
        let oil=smoothstep(0.4,0.75,source_material_fbm(uv,vec2<f32>(3.0,5.0),4u,9.0+seed));
        color=mix(vec3<f32>(0.0),vec3<f32>(0.42,0.42,0.44),bright*0.6);
        alpha=0.9*(0.8+0.25*(mid-0.5)+0.2*(grain.w-0.5)+0.15*(big-0.5))*(1.0-bright*0.6);
        roughness=0.58+(grain.w-0.5)*0.12+(mid-0.5)*0.1-oil*0.14-wear*0.14;
        roughness=mix(roughness,0.3,bright*0.8);
        height=0.5+(grain.x-0.5)*0.12+(fine-0.5)*0.1-scratch*0.25-wear*0.05;
        metallic=mix(0.75,1.0,bright);
        ao=1.0-scratch*0.1;
    } else if family==12u { // source glove fabric: 36-cell woven warp/weft
        let frequency=36.0;
        let p=uv*frequency;
        let cell=floor(p);
        let q=fract(p);
        let parity=cell.x+cell.y-2.0*floor((cell.x+cell.y)*0.5);
        let warp=sin(q.x*3.14159);
        let weft=sin(q.y*3.14159);
        let weave_height=select(
            weft*(0.6+0.4*warp)*0.85,
            warp*(0.6+0.4*weft),
            parity>0.5
        );
        let fibre=source_material_fbm(uv,vec2<f32>(150.0),3u,1.0+seed);
        let big=source_material_fbm(uv,vec2<f32>(2.0),4u,2.0+seed);
        let thread_id=source_material_hash3(
            vec2<f32>(select(cell.y,cell.x,parity>0.5),parity),
            vec2<f32>(frequency),3.0+seed
        ).x;
        alpha=0.9*(0.55+0.45*weave_height)*(0.85+0.2*(thread_id-0.5)+0.2*(fibre-0.5)+0.2*(big-0.5));
        height=0.2+weave_height*0.7+(fibre-0.5)*0.15;
        ao=0.5+0.5*weave_height;
    } else if family==2u { // browser asphalt: PCG aggregate, stone, wear and tar
        let a=source_material_voronoi(uv*110.0,vec2<f32>(110.0),1.0+seed);
        let b=source_material_voronoi(uv*230.0+vec2<f32>(3.0),vec2<f32>(230.0),2.0+seed);
        let big=source_material_fbm(uv,vec2<f32>(3.0),4u,5.0+seed);
        let mid=source_material_fbm(uv,vec2<f32>(24.0),4u,6.0+seed);
        let fine=source_material_fbm(uv,vec2<f32>(300.0),2u,7.0+seed);
        let jag=source_material_fbm(uv,vec2<f32>(420.0),2u,8.0+seed)-0.5;
        let stone_a_mask=(1.0-smoothstep(
            0.3,0.46,a.x+jag*0.3-(a.y-a.x)*0.2+(1.0-a.w)*0.12
        ))*step(a.z,0.62);
        let stone_b_mask=(1.0-smoothstep(
            0.3,0.46,b.x+jag*0.2+(1.0-b.w)*0.15
        ))*step(b.z,0.85);
        height=max(
            stone_a_mask*(0.45+0.55*a.w),
            stone_b_mask*0.5*(0.5+0.5*b.w)
        )*0.6+fine*0.3+mid*0.1;
        let wear=smoothstep(0.3,0.7,big);
        let stone=clamp(max(stone_a_mask,stone_b_mask*0.8),0.0,1.0);
        let stone_a=mix(
            source_material_linear(vec3<f32>(0.28,0.28,0.29)),
            source_material_linear(vec3<f32>(0.45,0.43,0.41)),
            a.w
        );
        let warm_stone=mix(
            stone_a,
            source_material_linear(vec3<f32>(0.42,0.35,0.28)),
            step(0.9,a.z*0.5+a.w*0.6)
        );
        let stone_b=mix(
            source_material_linear(vec3<f32>(0.26,0.26,0.28)),
            source_material_linear(vec3<f32>(0.44,0.43,0.42)),
            b.w
        );
        color=source_material_linear(vec3<f32>(0.13,0.13,0.135))*(0.8+0.4*mid);
        color=mix(color,stone_b,stone_b_mask*0.7*(0.45+0.55*wear));
        color=mix(color,warm_stone,stone_a_mask*(0.5+0.45*wear));
        color*=0.8+0.4*big;
        let crack_noise=source_material_fbm(uv+vec2<f32>(0.13,0.4),vec2<f32>(2.0),3u,9.0+seed);
        let band=(1.0-smoothstep(
            0.009,0.016,
            abs(crack_noise-0.5)
                +(source_material_fbm(uv,vec2<f32>(70.0),2u,13.0+seed)-0.5)*0.008
        ))*smoothstep(
            0.4,0.6,source_material_fbm(uv,vec2<f32>(2.0),2u,12.0+seed)
        );
        color=mix(color,source_material_linear(vec3<f32>(0.075,0.075,0.08)),band*0.93);
        height=mix(height,0.74+fine*0.05+stone_a_mask*0.04,band*0.88);
        roughness=mix(0.93,0.74,stone*(0.4+0.6*wear));
        roughness=mix(roughness,0.36,band);
        let oil=smoothstep(
            0.72,0.86,
            source_material_fbm(uv+vec2<f32>(0.5),vec2<f32>(5.0),4u,14.0+seed)
        );
        color*=1.0-oil*0.45;
        roughness=mix(roughness,0.5,oil*0.6);
        ao=mix(0.55,1.0,smoothstep(0.0,0.6,height));
    } else if family==9u {
        let tile_uv=fract(uv);
        let w=tile_uv.x*10.0;
        let cz=0.5+0.5*cos(w*6.28318530718);
        let big=source_material_fbm(tile_uv,vec2<f32>(2.0),4u,1.0);
        let fine=source_material_fbm(tile_uv,vec2<f32>(160.0,480.0),2u,3.0);
        let streak=source_material_fbm(tile_uv,vec2<f32>(40.0,1.0),3u,6.0);
        let streak2=source_material_fbm(tile_uv,vec2<f32>(10.0,1.0),3u,16.0);
        let lap=1.0-smoothstep(0.0015,0.004,abs(tile_uv.y-0.012)*2.286);
        let lap_zone=(1.0-smoothstep(0.0,0.32,(tile_uv.y-0.012)*2.286))*step(0.012,tile_uv.y);
        let fi=floor(w+0.5);
        let on_crest=step(fi-floor(fi/5.0)*5.0,0.5);
        let fd=length(vec2<f32>((w-fi)*0.0762,(tile_uv.y-0.5)*2.286));
        let fast=on_crest*(1.0-smoothstep(0.006,0.008,fd));
        let washer=on_crest*(1.0-smoothstep(0.011,0.014,fd))*(1.0-fast);
        let rg=source_material_fbm(tile_uv,vec2<f32>(90.0,270.0),3u,15.0);
        let which=smoothstep(0.45,0.7,source_material_fbm(tile_uv,vec2<f32>(3.0,1.0),3u,5.0));
        let rust=smoothstep(0.5,0.95,lap_zone*which*(0.55+0.9*streak)+(rg-0.5)*0.22)*(0.5+0.5*rg);
        color=vec3<f32>(0.43,0.47,0.52)*(0.9+0.2*(big-0.5))*(0.95+0.1*(streak2-0.5));
        color=mix(color,vec3<f32>(0.6,0.62,0.64),smoothstep(0.6,0.9,streak)*0.12);
        let dirt=(1.0-cz)*smoothstep(0.4,0.75,source_material_fbm(tile_uv,vec2<f32>(3.0,2.0),4u,7.0))*0.5;
        color=mix(color,source_material_linear(vec3<f32>(0.25,0.24,0.22)),dirt*0.6);
        color=mix(color,mix(source_material_linear(vec3<f32>(0.24,0.16,0.12)),source_material_linear(vec3<f32>(0.42,0.28,0.17)),rg),rust);
        color=mix(color,vec3<f32>(0.5,0.52,0.54),fast)*(1.0-washer*0.4)*(1.0-lap*0.5);
        height=cz*0.9+(fine-0.5)*0.008+fast*0.05-lap*0.03;
        roughness=0.5+(streak2-0.5)*0.14+(big-0.5)*0.12;
        roughness=mix(mix(roughness,0.8,dirt),0.92,rust);
        ao=mix(0.72,1.0,smoothstep(0.0,0.6,cz))*(1.0-lap*0.4);
        metallic=0.72*(1.0-rust*0.9)*(1.0-dirt*0.6);
    } else {
        // Other source families are fully translated in the docs-agent
        // reference port. They are not yet wired into a runtime material
        // assignment; keep an innocuous deterministic fallback meanwhile.
        let grain=source_material_fbm(uv,vec2<f32>(12.0),3u,seed+f32(family));
        // Filtered source zinc response for distant galvanized fixtures:
        // use the source material's average linear color and metallic energy.
        let zinc=family==13u;
        color=select(select(vec3<f32>(0.45),source_material_linear(vec3<f32>(0.53,0.52,0.49)),family==8u),vec3<f32>(0.52,0.54,0.56),zinc)*(0.9+0.2*grain);
        height=0.5+(grain-0.5)*0.02;
        roughness=select(0.8,0.46,zinc);
        metallic=select(0.0,0.9,zinc);
    }
    if tint_mode==1u { color=vec3<f32>(0.0); }
    return SourceMaterialPattern(
        clamp(color,vec3<f32>(0.0),vec3<f32>(1.0)),
        clamp(height,0.0,1.0),
        clamp(roughness,0.03,1.0),
        clamp(metallic,0.0,1.0),
        clamp(ao,0.0,1.0),
        clamp(alpha,0.0,1.0)
    );
}
fn source_material_uv_gradient(height:f32,uv:vec2<f32>)->vec2<f32> {
    let dx=dpdx(uv);
    let dy=dpdy(uv);
    let dhx=dpdx(height);
    let dhy=dpdy(height);
    let determinant=dx.x*dy.y-dy.x*dx.y;
    if abs(determinant)<1e-8 { return vec2<f32>(0.0); }
    return vec2<f32>(
        (dhx*dy.y-dhy*dx.y)/determinant,
        (dx.x*dhy-dy.x*dhx)/determinant
    );
}

// The reference corrugation is a ten-rib cosine height map sampled with
// mipmaps. Screen derivatives of unfiltered procedural height alias when
// the ribs are subpixel. Keep the analytical slope only while resolved.
fn corrugation_visibility(uv:vec2<f32>)->f32 {
    let cycles_per_pixel=10.0*fwidth(uv.x);
    return 1.0-smoothstep(0.18,0.5,cycles_per_pixel);
}
fn corrugation_gradient(uv:vec2<f32>)->vec2<f32> {
    let slope=-0.45*62.8318530718*sin(uv.x*62.8318530718);
    return vec2<f32>(slope*corrugation_visibility(uv),0.0);
}

fn source_material_sample(
    material_id:u32,
    local_pos:vec3<f32>,
    object_normal:vec3<f32>,
    world_normal:vec3<f32>,
    axis_x:vec3<f32>,
    axis_y:vec3<f32>,
    instance_tint:vec3<f32>,
    instance_scale:f32,
    instance_wet:f32
)->SourceMaterialSample {
    let material=source_materials[material_id];
    let object_n=normalize(object_normal);
    let raw_weights=pow(abs(object_n),vec3<f32>(6.0));
    let weights=raw_weights/max(raw_weights.x+raw_weights.y+raw_weights.z,1e-5);
    let tile=max(material.texture_params.xy,vec2<f32>(1e-5));
    let q=local_pos*instance_scale;
    let uv_x=q.zy/tile;
    let uv_y=q.xz/tile;
    let uv_z=q.xy/tile;
    let family=material.flags.x;
    let tint_mode=material.flags.y;
    let generator_parameter=material.pbr_params.w;
    let generator_seed=f32(material.flags.w>>16u);
    let sx=source_material_pattern(family,tint_mode,uv_x,generator_parameter,generator_seed);
    let sy=source_material_pattern(family,tint_mode,uv_y,generator_parameter,generator_seed);
    let sz=source_material_pattern(family,tint_mode,uv_z,generator_parameter,generator_seed);
    var albedo=sx.color*weights.x+sy.color*weights.y+sz.color*weights.z;
    var map_roughness=sx.roughness*weights.x+sy.roughness*weights.y+sz.roughness*weights.z;
    var map_metallic=sx.metallic*weights.x+sy.metallic*weights.y+sz.metallic*weights.z;
    var ao=sx.ao*weights.x+sy.ao*weights.y+sz.ao*weights.z;
    let alpha=sx.alpha*weights.x+sy.alpha*weights.y+sz.alpha*weights.z;

    // The browser bakes a height map and derives its normal map from
    // central differences. Screen-space derivatives recover the same
    // height gradient without a second texture or six extra PCG evaluations.
    var grad_x=source_material_uv_gradient(sx.height,uv_x);
    var grad_y=source_material_uv_gradient(sy.height,uv_y);
    var grad_z=source_material_uv_gradient(sz.height,uv_z);
    if family==9u {
        let resolved=dot(weights,vec3<f32>(corrugation_visibility(uv_x),corrugation_visibility(uv_y),corrugation_visibility(uv_z)));
        // Approximate the average mip for subpixel ridges and micro-fasteners.
        // Retain the large-scale material grime/wetness applied below.
        albedo=mix(vec3<f32>(0.43,0.47,0.52),albedo,resolved);
        ao=mix(0.86,ao,resolved);
        map_roughness=mix(0.58,map_roughness,resolved);
        map_metallic=mix(0.68,map_metallic,resolved);
        grad_x=corrugation_gradient(uv_x);
        grad_y=corrugation_gradient(uv_y);
        grad_z=corrugation_gradient(uv_z);
    }
    let basis_x=normalize(axis_x);
    let basis_y=normalize(axis_y);
    let basis_z=normalize(cross(basis_x,basis_y));
    let gradient=
        (basis_z*grad_x.x+basis_y*grad_x.y)*weights.x
        +(basis_x*grad_y.x+basis_z*grad_y.y)*weights.y
        +(basis_x*grad_z.x+basis_y*grad_z.y)*weights.z;
    // The source uses mipmapped normal textures. Suppress the subpixel
    // fabric height slope and average its tint/occlusion as the weave minifies.
    let weave_per_pixel=36.0*length(fwidth(q)/tile.x);
    let resolved=select(1.0,1.0-smoothstep(0.25,0.85,weave_per_pixel),family==12u);
    let normal_strength=material.texture_params.z*0.001
        /max(material.texture_params.x,1e-5)*material.texture_params.w*resolved;
    let mapped_normal=normalize(world_normal-gradient*normal_strength);

    let pattern=SourceMaterialPattern(
        albedo,0.0,map_roughness,map_metallic,mix(0.752,ao,resolved),mix(0.594,alpha,resolved)
    );
    return finish_source_material(material,pattern,local_pos,world_normal,mapped_normal,
        material.color.rgb*instance_tint,instance_wet,false);
}

fn finish_source_material(
    material:SourceMaterial,pattern:SourceMaterialPattern,local_pos:vec3<f32>,
    world_normal:vec3<f32>,mapped_normal:vec3<f32>,base:vec3<f32>,instance_wet:f32,splashed:bool
)->SourceMaterialSample {
    let tint_mode=material.flags.y;
    let ao=pattern.ao;
    let macro_pos=local_pos*material.macro_params.z;
    let macro_a=source_material_noise(macro_pos);
    let macro_b=source_material_noise(macro_pos*3.7+vec3<f32>(11.3));
    let macro_mix=macro_a*0.65+macro_b*0.35-0.5;
    let grime=smoothstep(0.5,0.85,
        macro_a*0.6+macro_b*0.4+(1.0-ao)*0.3)*material.macro_params.w;
    var sampled_albedo=pattern.color*(1.0+material.macro_params.x*macro_mix*2.0);
    sampled_albedo*=1.0-grime*0.35;
    var sampled_alpha=pattern.alpha*(1.0-grime*0.2);

    let up=smoothstep(0.15,0.85,world_normal.y);
    let exposure=smoothstep(-0.4,-0.05,world_normal.y);
    let wet_strength=clamp(instance_wet*exposure,0.0,1.0);
    var vertical_streak=0.0;
    var splash_wetness=0.0;
    if splashed {
        let across=local_pos.x+local_pos.z;
        let streak=source_material_noise(vec3<f32>(across*9.0,local_pos.y*0.55,across*0.7+3.0))
            *source_material_noise(vec3<f32>(across*29.0,local_pos.y*1.1,7.0));
        vertical_streak=smoothstep(0.12,0.42,streak)
            *smoothstep(0.3,0.7,source_material_noise(vec3<f32>(across*1.1,local_pos.y*0.25,1.7)));
        let low=(1.0-smoothstep(0.0,0.5,local_pos.y))*(1.0-up)*exposure;
        splash_wetness=low*0.6;
        let attenuation=1.0-low*min(material.macro_params.w,0.5)*0.45;
        sampled_albedo*=attenuation;
        sampled_alpha*=attenuation;
    }
    let wet_k=clamp(wet_strength*(mix(
        material.wet.z*(0.55+0.9*vertical_streak),0.75+0.5*macro_a,up
    )+splash_wetness),0.0,1.0);
    let footprint=clamp(1.0-length(fwidth(local_pos))*120.0,0.0,1.0);
    let bead_noise=source_material_noise(local_pos*170.0)*0.6
        +source_material_noise(local_pos*410.0+vec3<f32>(5.0))*0.4;
    let bead=smoothstep(0.6,0.68,bead_noise)*material.wet.w*wet_strength*footprint
        *(0.4+0.6*up+0.5*vertical_streak);

    var color=base*sampled_albedo;
    if tint_mode==1u {
        color=sampled_albedo+base*sampled_alpha;
    } else if tint_mode==2u {
        let luminance=clamp(dot(sampled_albedo,vec3<f32>(0.3333))/0.19,0.55,1.35);
        color=mix(sampled_albedo,base*luminance,sampled_alpha*0.96);
    } else if tint_mode==3u {
        color=base*sampled_albedo;
    }
    let luminance=dot(color,vec3<f32>(0.299,0.587,0.114));
    color=mix(vec3<f32>(luminance),color,1.0+0.5*wet_k*material.wet.x);
    color*=1.0-material.wet.x*wet_k;

    var roughness=material.pbr_params.x*pattern.roughness;
    roughness+=material.macro_params.y*((macro_b-0.5)*1.4+(macro_a-0.5)*0.8);
    roughness=mix(roughness,roughness*material.wet.y,wet_k);
    roughness=mix(roughness,0.05,bead);
    roughness=clamp(roughness,0.045,1.0);
    return SourceMaterialSample(
        color,
        mapped_normal,
        roughness,
        material.pbr_params.y*pattern.metallic,
        ao,
        wet_k,
        sampled_alpha
    );
}

fn sample_yard_decal(p:vec2<f32>,center:vec2<f32>,size:vec2<f32>,row:f32)->vec4<f32> {
    let uv=(p-center)/size*vec2<f32>(1.0,-1.0)+0.5;
    let sample_uv=vec2<f32>(uv.x,(uv.y+row)/32.0);
    let lo=vec2<f32>(0.0,row/32.0);
    let hi=vec2<f32>(1.0,(row+1.0)/32.0);
    let ink=textureSampleGrad(yard_decals,ground_repeat_sampler,
        clamp(sample_uv,lo,hi),dpdx(sample_uv),dpdy(sample_uv));
    return ink*select(0.0,1.0,all(uv>=vec2<f32>(0.0)) && all(uv<=vec2<f32>(1.0)));
}

fn freight_marking(v:VertexOut)->vec4<f32> {
    let length_m=v.surface.x;
    let height=v.surface.z;
    let side=sign(v.local_pos.z);
    let point=vec2<f32>(side*v.local_pos.x,v.weapon_object_pos.y+height*0.5);
    let long=length_m>7.0;
    let width=select(2.2,3.4,long);
    let logo=sample_yard_decal(point,vec2<f32>(select(-0.75,-length_m*0.21,long),height*0.52),
        vec2<f32>(width,width*0.3),v.surface.y%4.0);
    let edge=length_m*0.5-0.3;
    let serial=sample_yard_decal(point,vec2<f32>(edge-0.60,height-0.32),
        vec2<f32>(1.2,0.14),4.0+v.surface.y);
    let type_row=select(10.0,select(11.0,12.0,height>2.6),long);
    let kind=sample_yard_decal(point,vec2<f32>(edge-0.20,height-0.52),vec2<f32>(0.4,0.11),type_row);
    return logo+serial+kind;
}

// The source container material uses the unfolded mesh UVs, then applies
// its rain and macro variation in world coordinates.
fn container_paint(v:VertexOut,geometry_normal:vec3<f32>)->SourceMaterialSample {
    let material=source_materials[25u];
    var uv=v.uv;
    if v.surface.x<1.0 {
        // Ship deck boxes still use the shared native default mesh.
        let object_n=abs(v.source_object_normal);
        uv=select(v.weapon_object_pos.xy,v.weapon_object_pos.zy,object_n.x>object_n.z);
        if object_n.y>0.5 { uv=v.weapon_object_pos.xz; }
    }
    uv/=material.texture_params.x;
    let dx=dpdx(uv);
    let dy=dpdy(uv);
    let color=textureSampleGrad(authored_paint_color,ground_repeat_sampler,uv,dx,dy);
    let orm=textureSampleGrad(authored_paint_pbr,ground_repeat_sampler,uv,dx,dy);
    let pattern=SourceMaterialPattern(color.rgb,orm.a,orm.g,orm.b,orm.r,color.a);
    var painted=finish_source_material(
        material,pattern,v.world_pos,geometry_normal,geometry_normal,v.tint.rgb,1.0,true
    );
    let normal_dx=cross(dpdy(v.world_pos),geometry_normal);
    let normal_dy=cross(geometry_normal,dpdx(v.world_pos));
    let determinant=dot(dpdx(v.world_pos),normal_dx);
    if abs(determinant)>1e-8 {
        let up=smoothstep(0.15,0.85,geometry_normal.y);
        let bump=material.texture_params.z*0.001*(1.0-0.45*painted.wet*up);
        let gradient=(normal_dx*dpdx(orm.a)+normal_dy*dpdy(orm.a))*sign(determinant);
        painted.normal=normalize(abs(determinant)*geometry_normal-bump*gradient);
    }
    painted.albedo*=v.vertex_color;
    // Decals share the shell geometry and follow the corrugated steel.
    if v.surface.x>6.0 && abs(v.source_object_normal.z)>0.5 && abs(v.local_pos.z)>1.16 {
        let ink=freight_marking(v);
        let alpha=clamp(ink.a,0.0,1.0);
        painted.albedo=painted.albedo*(1.0-alpha)+ink.rgb;
        painted.roughness=mix(painted.roughness,0.7,alpha);
        painted.metallic*=1.0-alpha;
    }
    return painted;
}

fn value_noise(p:vec2<f32>)->f32 {
    let cell=floor(p);
    let f=fract(p);
    let w=f*f*(vec2<f32>(3.0)-2.0*f);
    let lo=mix(hash2(cell),hash2(cell+vec2<f32>(1.0,0.0)),w.x);
    let hi=mix(hash2(cell+vec2<f32>(0.0,1.0)),hash2(cell+vec2<f32>(1.0,1.0)),w.x);
    return mix(lo,hi,w.y);
}
// Source O1()/Rb()/Cb()/Pb()/TR/AR: a separate ground material system,
// distinct from the four-family prop/viewmodel material atlas.
@group(1) @binding(12) var ground_detail_map:texture_2d<f32>;
@group(1) @binding(13) var ground_normal_map:texture_2d<f32>;
@group(1) @binding(14) var ground_marks_map:texture_2d<f32>;
@group(1) @binding(15) var ground_repeat_sampler:sampler;

// Source gBicubic(): four bilinear taps implementing a smooth B-spline over
// data textures. This avoids discontinuities when close to a puddle edge.
fn ground_bicubic(t:texture_2d<f32>, uv:vec2<f32>)->vec4<f32> {
    let res=vec2<f32>(textureDimensions(t));
    let p=uv*res-vec2<f32>(0.5);
    let i=floor(p);
    let f=p-i;
    let f2=f*f;
    let f3=f2*f;
    let w0=(vec2<f32>(1.0)-3.0*f+3.0*f2-f3)/6.0;
    let w1=(vec2<f32>(4.0)-6.0*f2+3.0*f3)/6.0;
    let w2=(vec2<f32>(1.0)+3.0*f+3.0*f2-3.0*f3)/6.0;
    let w3=f3/6.0;
    let g0=w0+w1;
    let g1=w2+w3;
    let h0=(i+w1/g0-vec2<f32>(0.5))/res;
    let h1=(i+w3/g1+vec2<f32>(1.5))/res;
    return (textureSampleLevel(t,water_sampler,vec2<f32>(h0.x,h0.y),0.0)*g0.x
            +textureSampleLevel(t,water_sampler,vec2<f32>(h1.x,h0.y),0.0)*g1.x)*g0.y
         +(textureSampleLevel(t,water_sampler,vec2<f32>(h0.x,h1.y),0.0)*g0.x
            +textureSampleLevel(t,water_sampler,vec2<f32>(h1.x,h1.y),0.0)*g1.x)*g1.y;
}
fn ground_hash(p:vec2<f32>)->f32 {
    var q=fract(p.xyx*0.1031);
    q+=vec3<f32>(dot(q,q.yzx+vec3<f32>(33.33)));
    return fract((q.x+q.y)*q.z);
}
fn ground_noise(p:vec2<f32>)->f32 {
    let i=floor(p);
    let f=fract(p);
    let w=f*f*(vec2<f32>(3.0)-2.0*f);
    return mix(
        mix(ground_hash(i),ground_hash(i+vec2<f32>(1.0,0.0)),w.x),
        mix(ground_hash(i+vec2<f32>(0.0,1.0)),ground_hash(i+vec2<f32>(1.0,1.0)),w.x),
        w.y
    );
}
struct ApronDetail {
    mask:vec4<f32>,
    d1:vec4<f32>,
    d2:vec4<f32>,
    n1:vec4<f32>,
    n0:vec4<f32>,
    marks:vec3<f32>,
    mark_pixel_width:f32,
};
struct ApronWear {
    tar:f32,
    seal:f32,
    crack:f32,
    groove:f32,
    polish:f32,
    oil:f32,
    concrete:f32,
    slab_random:f32,
    paint_y:f32,
    paint_w:f32,
    paint:f32,
};
fn apron_detail(xz:vec2<f32>)->ApronDetail {
    // Source Li={x0:-44,z0:-40,size:80}, fa={x0:-40,z0:-30,w:70,h:60}.
    let mask_uv=(xz-vec2<f32>(-44.0,-40.0))/80.0;
    let border=min(min(mask_uv.x,1.0-mask_uv.x),
                   min(mask_uv.y,1.0-mask_uv.y));
    let in_mask=smoothstep(0.0,0.05,border);
    let mask=mix(
        vec4<f32>(0.66,0.5,0.0,0.5),
        ground_bicubic(water_mask,mask_uv),
        in_mask
    );
    let d1=textureSample(ground_detail_map,ground_repeat_sampler,xz*0.21);
    let d2=textureSample(ground_detail_map,ground_repeat_sampler,xz*1.37+vec2<f32>(0.37));
    let n1=textureSample(ground_normal_map,ground_repeat_sampler,xz*1.37+vec2<f32>(0.37));
    let n0=textureSample(ground_normal_map,ground_repeat_sampler,xz*0.21);
    let mark_uv=(xz-vec2<f32>(-40.0,-30.0))
        *vec2<f32>(1.0/70.0,1.0/60.0);
    let in_marks=select(0.0,1.0,
        all(mark_uv>=vec2<f32>(0.0))&&all(mark_uv<=vec2<f32>(1.0)));
    let mark_resolution=f32(textureDimensions(ground_marks_map).x);
    let pixel_width=max(fwidth(mark_uv.x),fwidth(mark_uv.y))*mark_resolution;
    var marks=textureSample(ground_marks_map,water_sampler,mark_uv).rgb;
    if pixel_width<1.0 {
        marks=mix(
            ground_bicubic(ground_marks_map,mark_uv).rgb,
            marks,smoothstep(0.5,1.0,pixel_width)
        );
    }
    marks*=in_marks;
    return ApronDetail(mask,d1,d2,n1,n0,marks,pixel_width);
}
fn apron_wear(xz:vec2<f32>, detail:ApronDetail, distance_to_eye:f32)->ApronWear {
    let sj=xz/6.0;
    let sf=(vec2<f32>(0.5)-abs(fract(sj)-vec2<f32>(0.5)))*6.0;
    let jd=min(sf.x,sf.y)+(detail.d1.a-0.5)*0.035;
    let aa=fwidth(jd)+1e-5;
    let tar_width=0.022+0.03*detail.d1.g;
    let tar=(1.0-smoothstep(tar_width-aa,tar_width+aa,jd))
        *clamp(tar_width/aa,0.0,1.0);
    let groove=(1.0-smoothstep(0.004,0.012+aa,jd))
        *clamp(0.02/aa,0.0,1.0);
    let slab_random=fract(sin(dot(floor(sj),vec2<f32>(127.1,311.7)))*43758.5453);
    let second_random=fract(slab_random*7.31+0.13);
    let crack_area=smoothstep(0.6,0.76,
        detail.mask.a*0.7+slab_random*0.45);
    let crack_width=fwidth(detail.d1.b)*1.5+0.004;
    let crack=smoothstep(0.955-crack_width,0.975,detail.d1.b)*crack_area;
    let seal=smoothstep(0.915-crack_width,0.94,detail.d1.b)
        *crack_area*step(0.72,second_random);
    let concrete=smoothstep(15.6,16.6,xz.x+(detail.d1.g-0.5)*0.6);
    // Source paint is masked by local sub-centimeter chips, wear and
    // tire-rubber deposits, not simply drawn as clean line geometry.
    let footprint=detail.mark_pixel_width;
    var chip_n=0.5;
    if max(detail.marks.r,detail.marks.g)>0.02 {
        let near=1.0-smoothstep(6.0,18.0,distance_to_eye);
        let very_near=1.0-smoothstep(2.5,7.0,distance_to_eye);
        chip_n=ground_noise(xz*17.0)*0.45
            +mix(0.5,ground_noise(xz*57.0+vec2<f32>(11.0)),near)*0.33
            +mix(0.5,ground_noise(xz*181.0+vec2<f32>(5.0)),very_near)*0.22;
    }
    let chip=chip_n*0.62+detail.d1.a*0.38;
    let wear=clamp(detail.mask.a*1.25-0.22+detail.marks.b*0.6,0.0,1.0);
    let wear_threshold=mix(0.24,0.55,wear);
    let keep=smoothstep(wear_threshold-0.045,wear_threshold+0.045,chip)
        *(1.0-max(tar,crack));
    let kw=clamp(footprint*0.5,0.16,0.5);
    let edge_noise=(chip_n-0.5)*0.55*(1.0-kw*2.0);
    let paint_y=smoothstep(0.5-kw,0.5+kw,detail.marks.r+edge_noise)*keep;
    let paint_w=smoothstep(0.5-kw,0.5+kw,detail.marks.g+edge_noise)*keep;
    return ApronWear(
        tar,seal,crack,groove,
        smoothstep(0.38,0.72,detail.mask.a),
        detail.mask.b,concrete,second_random,
        paint_y,paint_w,max(paint_y,paint_w)
    );
}
fn apron_albedo(detail:ApronDetail,wear:ApronWear)->vec3<f32> {
    let grain=detail.d2.r;
    var albedo=mix(
        vec3<f32>(0.125,0.125,0.13),
        vec3<f32>(0.22,0.215,0.20),
        wear.concrete
    );
    albedo*=(0.8+0.4*wear.slab_random)
        *(0.8+0.4*detail.d1.g)*(0.62+0.76*grain);
    albedo+=vec3<f32>(0.11,0.105,0.095)
        *smoothstep(0.58,0.78,detail.d2.a)*(1.0-wear.concrete*0.6);
    albedo*=mix(1.0,0.78,wear.polish);
    albedo=mix(albedo,vec3<f32>(0.018,0.018,0.02),
        max(max(wear.tar,wear.seal*0.4)*0.94,wear.crack*0.9));
    albedo*=1.0-0.62*wear.oil;
    albedo*=1.0-0.6*detail.marks.b*(1.0-0.5*wear.concrete);
    let fade=0.72+0.28*detail.d1.g;
    albedo=mix(albedo,vec3<f32>(0.52,0.34,0.035)*fade,wear.paint_y*0.94);
    albedo=mix(albedo,vec3<f32>(0.47,0.47,0.44)*fade,wear.paint_w*0.94);
    return albedo;
}
fn apron_water(
    xz:vec2<f32>,
    detail:ApronDetail,
    wear:ApronWear,
    distance_to_eye:f32
)->vec4<f32> {
    let fade2=1.0-smoothstep(25.0,60.0,distance_to_eye);
    let fade3=1.0-smoothstep(8.0,22.0,distance_to_eye);
    let shore=ground_noise(xz*2.5+vec2<f32>(3.0));
    let medium=mix(0.5,ground_noise(xz*6.7+vec2<f32>(17.0)),fade2);
    let high_detail=mix(0.5,ground_noise(xz*20.0+vec2<f32>(9.0)),fade3);
    let noise=shore*0.5+medium*0.3+high_detail*0.2;
    let grain=detail.d2.r;
    let depth=0.5-detail.mask.r+(noise-0.5)*0.11
        +(detail.d1.g-0.5)*0.03+(grain-0.5)*0.012
        +wear.groove*0.04+wear.crack*0.02-wear.paint*0.01;
    let standing=smoothstep(0.0,0.035,depth);
    let band=0.05+0.15*shore*shore+0.05*detail.d1.g;
    let soaked=smoothstep(-band,0.0,depth);
    let fringe=smoothstep(-0.65,-0.02,depth);
    let dry_patch=1.0-smoothstep(0.2,0.42,
        detail.mask.g+fringe*0.55+(detail.d1.g-0.5)*0.25
        +(noise-0.5)*0.12);
    let damp=1.0-dry_patch;
    return vec4<f32>(standing,soaked,damp,depth);
}
// Browser Tn.fabric() texture, sampled with the source's object-space
// triplanar scale (scale 3 / tile .05 = 60) and 36x36 woven grid.
fn fabric_fbm(uv:vec2<f32>,scale:vec2<f32>,octaves:u32,seed:f32)->f32 {
    var p=uv*scale;
    var amplitude=0.5;
    var total=0.0;
    var weight=0.0;
    for (var octave=0u;octave<4u;octave=octave+1u) {
        if octave>=octaves { break; }
        total+=value_noise(p+vec2<f32>(seed,seed*0.73))*amplitude;
        weight+=amplitude;
        p=p*2.0+vec2<f32>(17.17,9.31);
        amplitude*=0.5;
    }
    return total/max(weight,1e-5);
}
fn fabric_layer(uv:vec2<f32>)->vec2<f32> {
    let frequency=36.0;
    let p=uv*frequency;
    let cell=floor(p);
    let q=fract(p);
    let parity=cell.x+cell.y-2.0*floor((cell.x+cell.y)*0.5);
    let warp_top=parity>0.5;
    let top=select(0.0,1.0,warp_top);
    let warp=sin(q.x*3.14159265);
    let weft=sin(q.y*3.14159265);
    let height=select(
        weft*(0.6+0.4*warp)*0.85,
        warp*(0.6+0.4*weft),
        warp_top
    );
    // The browser texture is mipmapped. Analytically fade its 36x36 weave and
    // 150x150 fiber octave at the same pixel footprint to avoid shimmer.
    let weave_footprint=max(fwidth(p.x),fwidth(p.y));
    let weave_visibility=1.0-smoothstep(0.35,1.05,weave_footprint);
    let filtered_height=mix(0.5,height,weave_visibility);
    let fine_footprint=max(fwidth(uv.x*150.0),fwidth(uv.y*150.0));
    let fine_visibility=1.0-smoothstep(0.35,1.05,fine_footprint);
    let fine=mix(0.5,fabric_fbm(uv,vec2<f32>(150.0),3u,1.0),fine_visibility);
    let broad=fabric_fbm(uv,vec2<f32>(2.0),4u,2.0);
    let strand=select(cell.y,cell.x,warp_top);
    let threshold=mix(0.5,hash2(vec2<f32>(strand,top)*3.0),weave_visibility);
    let alpha=0.9*(0.55+0.45*filtered_height)
        *(0.85+0.2*(threshold-0.5)+0.2*(fine-0.5)+0.2*(broad-0.5));
    let relief=0.2+filtered_height*0.7+(fine-0.5)*0.15;
    return vec2<f32>(alpha,relief);
}
fn source_fabric(local:vec3<f32>,object_normal:vec3<f32>)->vec2<f32> {
    let absolute_normal=abs(normalize(object_normal));
    let raw_weights=pow(absolute_normal,vec3<f32>(6.0));
    let weights=raw_weights/max(raw_weights.x+raw_weights.y+raw_weights.z,1e-5);
    let x_projection=fabric_layer(local.zy*60.0);
    let y_projection=fabric_layer(local.xz*60.0);
    let z_projection=fabric_layer(local.xy*60.0);
    return x_projection*weights.x+y_projection*weights.y+z_projection*weights.z;
}

fn material_color(
    p:vec3<f32>,
    local:vec3<f32>,
    normal:vec3<f32>,
    tint:vec3<f32>,
    pattern:f32,
    ground:ApronDetail,
    ground_wear:ApronWear
)->vec3<f32> {
    // Continuous, low-frequency fields keep ground and container grime from
    // resolving to axis-aligned floor(hash) squares like voxel textures.
    let low=value_noise(p.xz*1.25+vec2<f32>(p.y*0.31));
    let fine=value_noise(p.xz*17.5+vec2<f32>(p.y*1.9));
    if pattern>19.5 {
        // Browser zA(): structural folds and source z() vertex colours are
        // already represented by the indexed container shell. Source Tn.paint
        // supplies the material field; do not add a second fake cosine rib.
        return tint*0.80;
    }
    if pattern>18.5 && pattern<19.5 {
        // Hot short-lived combustion: the jet has a white-hot throat and
        // cools to orange along the narrow pointed tongues.
        let cooling=smoothstep(0.0,0.28,-local.z);
        return mix(vec3<f32>(1.0,0.93,0.79),tint,cooling)
            *(0.84+0.20*fine);
    }
    if pattern>17.5 {
        // Tiny optical water beads on the viewmodel: clear cyan-gray
        // volumes rely mostly on specular reflection, not flat blue color.
        return tint*(0.80+0.19*fine);
    }
    if pattern>16.5 {
        // Corrugated galvanized shed cladding. World-space grooves keep
        // each wall panel's rib pitch continuous across prefab joins.
        let ribs=pow(0.5+0.5*cos((p.x*0.72+p.z*0.69)*34.0),5.0);
        let oxidation=hash2(floor(p.xz*0.28))*0.12;
        let drip=0.06*sin(p.y*7.0+hash2(floor(p.xz*2.0))*12.0);
        return tint*(0.74+0.19*ribs+oxidation+drip);
    }
    if pattern>15.5 {
        // Painted metal shed roof: rain-worn longitudinal seams, individual
        // low-frequency panels and warm early light on the galvanized ridges.
        let seam=pow(0.5+0.5*cos(p.x*35.0),10.0);
        let rust=0.11*hash2(floor(p.xz*0.72));
        return tint*(0.75+seam*0.22+rust);
    }
    if pattern>14.5 {
        // Port pallets and warehouse planks have longitudinal timber grain,
        // end-grain growth rings and faded raised fiber (not concrete noise).
        let grain=sin(p.x*31.0+sin(p.z*2.3)*5.0+hash2(floor(p.xz*0.7))*6.0);
        let streak=0.08*grain+0.10*hash3(floor(p*6.5));
        return tint*(0.82+streak);
    }
    if pattern>13.5 {
        // Corrugated fiberboard and paper cartons, distinct from glove fabric.
        let fiber=hash3(floor(p*98.0))*0.16;
        let crease=abs(sin(p.y*29.0+p.x*2.0))*0.035;
        return tint*(0.81+fiber+crease);
    }
    if pattern>12.5 {
        // 16-sided tactile glove-finger fabric: woven backs and worn pads.
        let fabric=0.81+0.12*fine+0.08*low;
        let pad=0.08*smoothstep(0.15,0.9,local.z);
        return tint*(fabric+pad);
    }
    if pattern>11.5 {
        // Browser AR() source albedo: the exact Cb() grain/aggregate channels,
        // six-metre tar-sealed slabs, polished traffic lanes and oil.
        return tint;
    }
    if pattern>10.5 {
        let mould=sin(local.y*88.0+local.z*15.0)*0.045;
        let grain=hash3(floor(local*185.0))*0.16;
        return tint*(0.86+grain+mould);
    }
    if pattern>9.5 {
        let grain=hash3(floor(local*240.0));
        let tool=sin(local.z*112.0+local.y*43.0)*0.026;
        return tint*(0.87+grain*0.16+tool);
    }
    if pattern>8.5 {
        let ribs=sin(local.x*145.0+local.y*15.0)*sin(local.z*168.0)*0.095;
        let speck=hash3(floor(local*154.0))*0.10;
        return tint*(0.86+speck+ribs);
    }
    if pattern>7.5 {
        let warp=abs(sin(local.x*185.0+local.z*19.0));
        let weft=abs(sin(local.y*177.0+local.z*9.0));
        let fleck=hash3(floor(local*74.0))*0.07;
        return tint*(0.80+0.15*warp+0.09*weft+fleck);
    }
    if pattern>6.5 {
        let brush=sin(local.z*165.0+local.y*11.0)*0.032;
        let oxid=hash3(floor(local*116.0))*0.10;
        return tint*(0.84+oxid+brush);
    }
    if pattern>5.5 {
        let grit=hash3(floor(local*220.0));
        let sheen=sin(local.z*350.0)*0.024;
        return tint*(0.86+grit*0.12+sheen);
    }
    if pattern>4.5 {
        let ripple=sin(p.x*1.4+p.z*1.7)*sin(p.z*2.5-p.x*0.9);
        return tint*mix(0.82,1.16,0.5+0.5*ripple);
    }
    if pattern>3.5 {
        // Painted steel and container corrugation: salt fade, vertical drip and rust.
        let drip=hash2(floor(p.xz*4.0));
        let streak=sin(p.y*13.0+drip*12.0)*0.045;
        let oxidation=smoothstep(0.78,0.99,low+0.12*(1.0-normal.y));
        let salt=smoothstep(0.68,0.94,fine)*0.10;
        let base=tint*(0.88+low*0.21+streak+salt);
        return mix(base,vec3<f32>(0.30,0.13,0.069),oxidation*0.32);
    }
    if pattern>2.5 {
        // Brushed structural steel and incidental corrosion, with anisotropic grain.
        let scratch=sin((p.y+p.z*0.24)*94.0)*0.028;
        let corrosion=smoothstep(0.85,0.99,low)*0.27;
        return mix(tint*(0.89+low*0.21+scratch),
                   vec3<f32>(0.20,0.105,0.058),corrosion);
    }
    if pattern>1.5 {
        // Continuous limescale, fine dust, and larger embedded concrete
        // aggregate. These blend across pixel and polygon boundaries.
        let coarse=value_noise(p.xz*0.41+vec2<f32>(3.8,9.2));
        let fine_stone=value_noise(p.xz*11.7+vec2<f32>(13.2,5.6));
        let grunge=0.57+0.24*coarse+0.10*fine_stone+0.09*low;
        return tint*grunge;
    }
    if pattern>0.5 {
        // Asymmetrically graded, wet salt-worn asphalt. No nearest-neighbor
        // hash cells, perpendicular colored squares or tiled cube blocks.
        let aggregate=value_noise(p.xz*12.3+vec2<f32>(7.1,13.7));
        let worn=value_noise(p.xz*0.42+vec2<f32>(26.3,5.4));
        let grains=0.68+0.18*worn+0.10*aggregate+0.04*fine;
        return tint*grains;
    }
    return tint*(0.93+0.10*fine);
}
// Reference gRipple(): sparse expanding splash crests, not scrolling sine waves.
fn drop_hash(p:vec2<f32>)->vec3<f32> {
    var q=fract(vec3<f32>(p.x,p.y,p.x)*vec3<f32>(0.1031,0.1030,0.0973));
    q+=vec3<f32>(dot(q,q.yzx+vec3<f32>(33.33)));
    return fract((q.xxy+q.yzz)*q.zyx);
}
fn rain_ring(p:vec2<f32>,seconds:f32,cell:f32,seed:f32)->vec2<f32> {
    let q=p/cell+vec2<f32>(seed*17.3);
    let id=floor(q);
    let f=fract(q);
    let h0=drop_hash(id+vec2<f32>(seed));
    let time=seconds*(0.5+0.55*h0.x)+h0.y*9.0;
    let cycle=floor(time);
    let life=fract(time);
    let h=drop_hash(id+vec2<f32>(seed+cycle*7.31));
    let hc=drop_hash(id.yx+vec2<f32>(cycle*3.71+seed*5.0));
    let on=step(h.z,0.46);
    let max_radius=mix(0.1,0.36,h.x*h.x);
    let center=mix(vec2<f32>(max_radius+0.05),vec2<f32>(0.95-max_radius),hc.xy);
    let delta=(f-center)*cell;
    let distance=length(delta);
    let radius=life*max_radius*cell;
    let width=0.005+0.02*life;
    let edge=(distance-radius)/width;
    let ring=edge*exp(-edge*edge)*2.3;
    var amplitude=1.0-life;
    amplitude=amplitude*amplitude*on*mix(0.3,1.0,h.y)
        *smoothstep(0.0,0.06,life);
    return (delta/max(distance,0.0001))*ring*amplitude;
}
struct MaterialOutput {
    @location(0) color:vec4<f32>,
    @location(1) depth:f32,
};
// A game-supplied four-family PBR relief atlas is independent of the
// 256x256 ground-water mask. World and viewmodel use different, stable local
// sampling frequencies; neither depends on GPU noise seed locations.
struct DetailSample {
    albedo:vec3<f32>,
    slope:vec2<f32>,
    axis_u:vec3<f32>,
    axis_v:vec3<f32>,
};
fn source_detail(p:vec3<f32>,face:vec3<f32>,pattern:f32,viewmodel:bool)->DetailSample {
    // Ground tiles span ~1.7m, with continuous domain warping. This
    // prevents synchronized 1m checker boundaries at source material scale.
    let warp=vec2<f32>(
        value_noise(p.xz*0.24+vec2<f32>(7.3,2.8)),
        value_noise(p.zx*0.21+vec2<f32>(4.7,13.5))
    )-vec2<f32>(0.5);
    let pos=select(p*0.62+vec3<f32>(warp.x,0.0,warp.y)*0.30,p*41.0,viewmodel);
    var mapped=pos.xz;
    var tangent=vec3<f32>(1.0,0.0,0.0);
    var bitangent=vec3<f32>(0.0,0.0,1.0);
    if abs(face.y) < abs(face.x) && abs(face.x)>abs(face.z) {
        mapped=pos.zy;
        tangent=vec3<f32>(0.0,0.0,1.0);
        bitangent=vec3<f32>(0.0,1.0,0.0);
    } else if abs(face.z)>abs(face.y) {
        mapped=pos.xy;
        tangent=vec3<f32>(1.0,0.0,0.0);
        bitangent=vec3<f32>(0.0,1.0,0.0);
    }
    var quadrant=vec2<f32>(0.0);
    if pattern>13.5 && pattern<15.5 {
        quadrant=vec2<f32>(0.5,0.5); // wood / cartons
    } else if viewmodel || (pattern>5.5 && pattern<11.5) {
        quadrant=vec2<f32>(0.0,0.5); // anodized gun and optical glass
    } else if pattern<3.0 || (pattern>11.5 && pattern<12.5) {
        quadrant=vec2<f32>(0.5,0.0); // asphalt/concrete
    }
    // Repeat *inside* each quadrant without atlas seam bleeding.
    let tiled=fract(mapped);
    let gx=dpdx(mapped)*0.5;let gy=dpdy(mapped)*0.5;
    let span=max(length(gx),length(gy));
    let cap=min(1.0,0.08/max(span,0.00001));
    let margin=clamp(span*2.0,0.009,0.16);
    let uv=quadrant+clamp(tiled,vec2<f32>(margin),vec2<f32>(1.0-margin))*0.5;
    let center=textureSampleGrad(detail_atlas,detail_sampler,uv,gx*cap,gy*cap);
    // The dedicated normal map records actual finite differences in the
    // source albedo/height atlas and avoids noisy same-channel height guesses.
    let encoded=textureSampleGrad(normal_atlas,detail_sampler,uv,gx*cap,gy*cap);
    return DetailSample(
        center.rgb,
        encoded.rg*2.0-vec2<f32>(1.0),
        tangent,bitangent
    );
}
// Direct WGSL translation of browser docs/saltline/index.html:
// Bf() -> AC (dh3/dn3/dh2/dDrops) + RC material roughness + CC dBump.
// The source uses *retained* object-space drops on upward-facing firearm
// surfaces, not separate wet geometry or time-animated particles.
fn weapon_dh3(p:vec3<f32>)->f32 {
    return fract(sin(dot(p,vec3<f32>(127.1,311.7,74.7)))*43758.5453);
}
fn weapon_dn3(p:vec3<f32>)->f32 {
    let i=floor(p);
    var f=fract(p);
    f=f*f*(3.0-2.0*f);
    let a=mix(weapon_dh3(i),weapon_dh3(i+vec3<f32>(1.0,0.0,0.0)),f.x);
    let b=mix(weapon_dh3(i+vec3<f32>(0.0,1.0,0.0)),
        weapon_dh3(i+vec3<f32>(1.0,1.0,0.0)),f.x);
    let c=mix(weapon_dh3(i+vec3<f32>(0.0,0.0,1.0)),
        weapon_dh3(i+vec3<f32>(1.0,0.0,1.0)),f.x);
    let d=mix(weapon_dh3(i+vec3<f32>(0.0,1.0,1.0)),
        weapon_dh3(i+vec3<f32>(1.0,1.0,1.0)),f.x);
    return mix(mix(a,b,f.y),mix(c,d,f.y),f.z);
}
fn weapon_dh2(p:vec2<f32>)->vec2<f32> {
    return fract(sin(vec2<f32>(
        dot(p,vec2<f32>(127.1,311.7)),
        dot(p,vec2<f32>(269.5,183.3))
    ))*43758.5453);
}
fn weapon_drops(uv:vec2<f32>,cell:f32,seed:f32)->vec2<f32> {
    let g=uv/cell;
    let i=floor(g);
    let f=fract(g);
    var best=0.0;
    for (var a:i32=-1;a<=1;a=a+1) {
        for (var b:i32=-1;b<=1;b=b+1) {
            let o=vec2<f32>(f32(a),f32(b));
            let r=weapon_dh2(i+o+vec2<f32>(seed));
            let keep=step(0.70,fract(r.x*7.31+r.y*3.17));
            let c=o+vec2<f32>(0.2)+0.6*r;
            let rad=(0.16+0.22*fract(r.x*13.7))*keep;
            let distance_to_center=length(f-c);
            best=max(best,sqrt(max(rad*rad-distance_to_center*distance_to_center,0.0)));
        }
    }
    return vec2<f32>(best*cell,step(1e-6,best));
}
struct WeaponRain {
    rough_delta:f32,
    wet:f32,
    drop:f32,
    height:f32,
};
// Browser RC: anodized = 0, gunmetal = 1, polymer/tan = 2.
// Exactly the source roughness and bump frequencies. uRain default is 1.
fn weapon_rain(dP:vec3<f32>,object_normal:vec3<f32>,world_up:f32,kind:f32)->WeaponRain {
    let dAn=abs(object_normal);
    var dUV=dP.xy;
    if dAn.y>dAn.x && dAn.y>dAn.z {
        dUV=dP.xz;
    } else if dAn.x>dAn.z {
        dUV=dP.zy;
    }
    let dSm=weapon_dn3(dP*36.0);
    let dSm2=weapon_dn3(dP*150.0+vec3<f32>(7.0));
    let dFine=weapon_dn3(dP*2400.0);
    var dHt=0.0;
    var dR=0.0;
    if kind<0.5 {
        let scuff=smoothstep(0.70,0.9,weapon_dn3(
            dP*vec3<f32>(420.0,420.0,26.0)+vec3<f32>(3.0)));
        let smudge=smoothstep(0.55,0.8,weapon_dn3(dP*55.0+vec3<f32>(11.0)));
        dR=(dSm-0.5)*0.20+(dSm2-0.5)*0.10
            +(dFine-0.5)*0.08+scuff*0.18-smudge*0.12;
        dHt=dFine*0.000010-scuff*0.000015;
    } else if kind<1.5 {
        let ring=sin(dP.z*5200.0)*0.5+0.5;
        let streak=weapon_dn3(vec3<f32>(dP.z*950.0,1.0,2.0));
        dR=(streak-0.5)*0.26+(dSm-0.5)*0.14+(dFine-0.5)*0.10;
        dHt=ring*0.000014+dFine*0.000010;
    } else {
        let st=weapon_dn3(dP*1500.0)*0.6+
            weapon_dn3(dP*3100.0+vec3<f32>(5.0))*0.4;
        dR=(dSm-0.5)*0.18+(st-0.5)*0.14
            -smoothstep(0.6,0.85,dSm2)*0.10;
        dHt=st*0.000075;
    }
    let dUp=smoothstep(0.30,0.75,world_up); // browser uRain = 1.0
    let dD1=weapon_drops(dUV,0.0046,3.0);
    let dD2=weapon_drops(dUV+vec2<f32>(0.31),0.0023,9.0);
    let dDrop=max(dD1.y,dD2.y)*dUp;
    let dDropH=max(dD1.x,dD2.x)*dUp;
    let dWet=dUp*(0.5+0.5*smoothstep(0.3,0.7,dSm));
    return WeaponRain(dR,dWet,dDrop,dHt+dDropH*0.32);
}
fn weapon_rain_bump(normal:vec3<f32>,world_pos:vec3<f32>,height:f32)->vec3<f32> {
    // Bf() CC dBump, using the same screen-space derivatives in world coords.
    let pos_dx=dpdx(-world_pos);
    let pos_dy=dpdy(-world_pos);
    let dhx=dpdx(height);
    let dhy=dpdy(height);
    let r1=cross(pos_dy,normal);
    let r2=cross(normal,pos_dx);
    let det=dot(pos_dx,r1);
    let gradient=sign(det)*(dhx*r1+dhy*r2);
    return normalize(abs(det)*normal-gradient);
}
fn material_height_bump(
    normal:vec3<f32>,
    world_pos:vec3<f32>,
    height:f32,
    strength:f32
)->vec3<f32> {
    let pos_dx=dpdx(world_pos);
    let pos_dy=dpdy(world_pos);
    let dhx=dpdx(height)*strength;
    let dhy=dpdy(height)*strength;
    let r1=cross(pos_dy,normal);
    let r2=cross(normal,pos_dx);
    let det=dot(pos_dx,r1);
    if abs(det)<1e-9 { return normal; }
    let gradient=sign(det)*(dhx*r1+dhy*r2);
    return normalize(abs(det)*normal-gradient);
}

@fragment fn fs_translucent(v:VertexOut)->@location(0) vec4<f32> {
    // Source U_(): collimated PAC-9 annulus, radial ticks and center pip.
    // All reticle dimensions are tangent-of-angle values, not screen pixels.
    let d=normalize(v.world_pos-camera.eye.xyz);
    let fw=normalize(v.lens_forward);
    let k=max(dot(d,fw),1e-3);
    let a=vec2<f32>(
        dot(d,normalize(v.lens_right)),
        dot(d,normalize(v.lens_up))
    )/k;
    let r=length(a);
    let px=max(fwidth(r),1e-5);
    let dot_r=max(0.0011,px*0.9);
    let ring_w=max(0.00045,px*0.6);
    let dot_i=1.0-smoothstep(dot_r-px,dot_r+px,r);
    let ring=1.0-smoothstep(
        ring_w-px*0.5,ring_w+px,abs(r-0.0128)
    );
    let tick=(1.0-smoothstep(
        0.0,px*1.2+0.0004,min(abs(a.x),abs(a.y))
    ))*step(0.0128,r)*(1.0-smoothstep(0.0165,0.0175,r));
    var ret=clamp(dot_i+ring*0.8+tick*0.8,0.0,1.0);
    ret+=0.05*exp(-r*r/0.00002);
    var ret_color=vec3<f32>(1.0,0.11,0.045)*ret*7.0;

    // U_() maps the six-sided pane's local bounds to [0,1] UV space.
    let uv=vec2<f32>(
        (v.local_pos.x+0.01616)/0.03232,
        (v.local_pos.y-0.05688)/0.02424
    );
    let wv=d;
    var n=normalize(v.lens_normal);
    if dot(n,wv)>0.0 { n=-n; }
    let reflected=reflect(wv,n);
    let fresnel=pow(1.0-abs(dot(wv,n)),3.0);
    let zenith=vec3<f32>(0.055,0.085,0.13);
    let horizon_away=vec3<f32>(0.16,0.22,0.30);
    let sun=normalize(vec3<f32>(0.916,0.225,0.331));
    let sun_color=vec3<f32>(1.0,0.72,0.42);
    var sky=mix(
        horizon_away,zenith,clamp(reflected.y*1.4+0.2,0.0,1.0)
    );
    let sun_dot=max(dot(reflected,sun),0.0);
    sky+=sun_color*(pow(sun_dot,6.0)*0.6+pow(sun_dot,90.0)*6.0);

    let band_coordinate=uv.x*0.6+uv.y;
    let band=smoothstep(0.25,0.5,band_coordinate)
        *(1.0-smoothstep(0.62,0.95,band_coordinate));
    let coat=mix(
        vec3<f32>(0.30,0.50,0.95),
        vec3<f32>(1.0,0.62,0.28),
        clamp(fresnel*2.2+uv.y*0.75-0.15,0.0,1.0)
    );
    let edge_uv=abs(uv-vec2<f32>(0.5))*2.0;
    let edge=smoothstep(0.90,1.0,max(edge_uv.x,edge_uv.y));
    let reflection=0.12+0.60*fresnel+0.07*band;

    // The emitter remains faintly visible off-axis, as in the source U_().
    let emitter=(uv-vec2<f32>(0.5,0.16))*vec2<f32>(1.0,1.6);
    ret_color+=vec3<f32>(1.0,0.10,0.04)*0.20
        *exp(-dot(emitter,emitter)*60.0)
        *(1.0-smoothstep(0.985,0.9995,k));
    let color=(sky*1.5+vec3<f32>(0.03,0.035,0.045))
        *coat*reflection*(1.0-edge)+ret_color;
    let alpha=clamp(
        0.20+0.32*fresnel+0.05*band+0.6*edge,0.0,0.94
    );
    let power=clamp(v.tint.a,0.0,1.0);
    // U_() emits premultiplied radiance. Convert it for the straight-alpha pass.
    return vec4<f32>(max(color,vec3<f32>(0.0))/alpha,alpha*power);
}

@fragment fn fs_main(v:VertexOut)->MaterialOutput {
    let tint=v.tint.rgb*v.vertex_color;
    if v.surface.w>18.5 && v.surface.w<19.5 {
        // Break up the plane silhouette into fine sparkling combustion,
        // not a persistent smooth orange cone or rubber-like sphere.
        let distance_downstream=clamp(-v.local_pos.z,0.0,1.0);
        let opacity=1.0-0.60*smoothstep(0.16,0.78,distance_downstream);
        let flicker=hash3(floor(v.local_pos*vec3<f32>(310.0,310.0,180.0)
            +vec3<f32>(camera.fog.w*210.0,0.0,0.0)));
        if flicker>opacity { discard; }
    }
    if camera.eye.w<0.0 && v.world_pos.y<mirror.params.y+0.025 { discard; }
    // PAC-9 anodized/gunmetal finishes are browser MeshStandardMaterials
    // patched by Bf(), not entries from the world material table.
    let source_anodized_finish=camera.sun.w>0.5 && abs(v.surface.w+2.0)<0.1;
    let source_gunmetal_finish=camera.sun.w>0.5 && abs(v.surface.w+20.0)<0.1;
    let source_plain_finish=camera.sun.w>0.5 && abs(v.surface.w+4.0)<0.1;
    let source_material_active=v.surface.w< -0.5
        && !source_anodized_finish && !source_gunmetal_finish
        && !source_plain_finish;
    var source_material=SourceMaterialSample(
        vec3<f32>(1.0),normalize(v.normal),1.0,0.0,1.0,0.0,1.0
    );
    if source_material_active {
        let material_id=u32(clamp(round(-v.surface.w-1.0),0.0,47.0));
        source_material=source_material_sample(
            material_id,select(v.local_pos,v.weapon_object_pos,material_id==13u),v.source_object_normal,v.normal,
            v.object_axis_x,v.object_axis_y,select(tint,vec3<f32>(1.0),material_id==13u),
            max(v.surface.x,0.001),clamp(v.surface.z,0.0,1.0)
        );
        if source_materials[material_id].flags.z>0u && source_material.alpha<0.5 {
            discard;
        }
    }
    var n=normalize(v.normal);
    let container_surface=v.surface.w>19.5 && v.surface.w<20.5;
    if container_surface {
        source_material=container_paint(v,n);
        n=source_material.normal;
    } else if source_material_active {
        n=source_material.normal;
    } else {
    // Micro-normal response from actual material scales: flat world normals
    // previously made painted containers and corrugated roofs look like
    // entirely smooth cardboard even with their albedo noise.
    if v.surface.w>16.5 && v.surface.w<17.5 {
        let phase=34.0*v.world_pos.x;
        if abs(n.z)>abs(n.x) {
            n=normalize(n+vec3<f32>(sin(phase)*0.26,0.0,0.0));
        } else {
            n=normalize(n+vec3<f32>(0.0,0.0,sin(v.world_pos.z*34.0)*0.26));
        }
    } else if v.surface.w>15.5 && v.surface.w<16.5 {
        n=normalize(n+vec3<f32>(sin(v.world_pos.x*35.0)*0.14,0.0,0.0));
    } else if v.surface.w>3.5 && v.surface.w<4.5 && camera.sun.w<0.5 {
        let rib=sin((v.world_pos.x+v.world_pos.z)*29.0)*0.12;
        if abs(n.z)>abs(n.x) {
            n=normalize(n+vec3<f32>(rib,0.0,0.0));
        } else {
            n=normalize(n+vec3<f32>(0.0,0.0,rib));
        }
    }
    }
    let apron=v.surface.w>11.5 && v.surface.w<12.5 && n.y>0.85;
    var ground=ApronDetail(
        vec4<f32>(0.0),vec4<f32>(0.0),vec4<f32>(0.0),
        vec4<f32>(0.5),vec4<f32>(0.5),
        vec3<f32>(0.0),1.0
    );
    var ground_wear=ApronWear(0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0);
    var water=vec4<f32>(0.0);
    var film=0.0;
    var ground_slope=vec2<f32>(0.0);
    if apron {
        let xz=v.world_pos.xz;
        ground=apron_detail(xz);
        let distance_to_eye=distance(v.world_pos,camera.eye.xyz);
        ground_wear=apron_wear(xz,ground,distance_to_eye);
        water=apron_water(xz,ground,ground_wear,distance_to_eye);
        let grain=ground.d2.r;
        film=clamp(
            water.y*(1.0-smoothstep(0.35,0.95,
                grain+(1.0-water.y)*0.6))
                +ground_wear.groove*0.5,
            0.0,1.0
        )*(1.0-ground_wear.paint*0.4);
        ground_slope=(ground.n1.rg-vec2<f32>(0.5))
            *mix(2.1,0.7,max(film,water.y*0.6))
            +(ground.n0.ba-vec2<f32>(0.5))*0.3;
        ground_slope*=1.0-water.x;
        let water_weight=water.x+film*0.2;
        let drift_uv=xz*0.13+camera.fog.w*vec2<f32>(0.031,0.017);
        let cross_uv=xz.yx*0.31-camera.fog.w*vec2<f32>(0.043,0.027);
        let drift=textureSample(ground_normal_map,ground_repeat_sampler,drift_uv).ba-0.5;
        let cross_drift=textureSample(ground_normal_map,ground_repeat_sampler,cross_uv).ba-0.5;
        let deep=smoothstep(0.0,0.22,water.w);
        let fade=1.0-smoothstep(10.0,34.0,distance(v.world_pos,camera.eye.xyz));
        if water_weight>0.004 {
            ground_slope+=(drift*0.03+cross_drift*0.018)*(0.4+0.6*deep)*water_weight;
            if fade>0.0 {
                let first=rain_ring(xz,camera.fog.w,0.83,1.0);
                let rotated=vec2<f32>(0.8*xz.x-0.6*xz.y,0.6*xz.x+0.8*xz.y);
                let second=rain_ring(rotated,camera.fog.w*0.87,1.31,2.0);
                let merged=first+vec2<f32>(
                    0.8*second.x+0.6*second.y,
                    -0.6*second.x+0.8*second.y
                )*0.9;
                let detail=rain_ring(xz.yx,camera.fog.w*1.13,0.57,3.0).yx;
                ground_slope+=(merged+detail*0.6)*fade*0.216
                    *smoothstep(0.0,0.08,water.w)*water_weight;
            }
        }
        n=normalize(vec3<f32>(-ground_slope.x,1.0,-ground_slope.y));
    }
    let cloth=!source_material_active && ((v.surface.w>7.5 && v.surface.w<9.5)
        || (v.surface.w>12.5 && v.surface.w<13.5));
    var fabric=vec2<f32>(1.0,0.5);
    if cloth && camera.sun.w>0.5 {
        fabric=source_fabric(v.local_pos,v.weapon_object_normal);
        // Derivative bump mapping follows the triplanar Tn.fabric() height
        // map through the actual world-space surface tangent frame.
        let dp1=dpdx(v.world_pos);
        let dp2=dpdy(v.world_pos);
        let r1=cross(dp2,n);
        let r2=cross(n,dp1);
        let determinant=dot(dp1,r1);
        if abs(determinant)>1e-8 {
            let gradient=sign(determinant)
                *(r1*dpdx(fabric.y)+r2*dpdy(fabric.y));
            n=normalize(abs(determinant)*n-0.4*gradient);
        }
    }
    // Browser PAC-9 MeshStandardMaterial Bf() has no terrain/albedo atlas.
    // Its finish comes from exact base color and the RC/CC shader patch.
    let source_pac9_finish=camera.sun.w>0.5 &&
        (source_anodized_finish || source_gunmetal_finish || source_plain_finish
         || abs(v.surface.w-6.0)<0.1 || abs(v.surface.w-7.0)<0.1
         || abs(v.surface.w-10.0)<0.1 || abs(v.surface.w-11.0)<0.1);
    let use_detail=!source_material_active && !source_plain_finish
        && !container_surface && v.surface.w<17.5
        && v.surface.w!=5.0 && !cloth && !source_pac9_finish && !apron
        && (v.surface.w<12.5 || v.surface.w>13.5);
    var detail_color=vec3<f32>(1.0);
    if use_detail {
        let mapped_pos=select(v.world_pos,v.local_pos,camera.sun.w>0.5);
        let detail=source_detail(mapped_pos,n,v.surface.w,camera.sun.w>0.5);
        // The source apron normal maps have an actual bump scale around
        // 1.6. The earlier 0.40 slope looked almost flat at 720p.
        let strength=select(select(0.40,1.15,apron),0.28,camera.sun.w>0.5);
        n=normalize(n
            +detail.axis_u*detail.slope.x*strength
            +detail.axis_v*detail.slope.y*strength);
        detail_color=mix(vec3<f32>(1.0),detail.albedo*1.15,vec3<f32>(0.46));
    }
    // Source Bf() is applied only to the PAC-9's anodized, phosphate and
    // polymer material families (the rest of the viewmodel is dry cloth).
    let firearm_surface=source_pac9_finish && !source_plain_finish;
    var rain=WeaponRain(0.0,0.0,0.0,0.0);
    if firearm_surface {
        var kind=select(select(2.0,1.0,
            abs(v.surface.w-7.0)<0.1 || source_gunmetal_finish),
            0.0,abs(v.surface.w-6.0)<0.1 || source_anodized_finish);
        rain=weapon_rain(v.weapon_object_pos,
            v.weapon_object_normal,n.y,kind);
        n=weapon_rain_bump(n,v.world_pos,rain.height);
    }
    let light=normalize(camera.sun.xyz);
    let toward=normalize(camera.eye.xyz-v.world_pos);
    // The viewmodel uses its own camera and the same source environment, but
    // receives no yard directional-shadow or port-lamp contribution.
    let visibility=select(
        directional_shadow(v.world_pos,normalize(v.normal),v.position.xy),
        1.0,
        camera.sun.w>0.5
    );
    var wear=tint*fabric.x;
    if source_material_active {
        wear=source_material.albedo;
    } else if !cloth {
        wear=material_color(
            v.world_pos,v.local_pos,n,tint,v.surface.w,ground,ground_wear
        );
    }
    if source_pac9_finish && !source_material_active {
        // Three.js reference adds its material vertexColor without the
        // extra invented Rust hash/grunge color modulation.
        wear=tint;
    }
    if apron {
        wear=apron_albedo(ground,ground_wear);
    }
    wear*=detail_color;
    if container_surface { wear=source_material.albedo; }
    if v.surface.w>20.95 && v.surface.w<29.5 && v.source_object_normal.z>0.9 {
        let road=v.surface.w>21.5;
        let row=select(13.0+round((v.surface.w-21.0)*10.0),round(v.surface.w)-6.0,road);
        let face_size=vec2<f32>(0.5,select(0.5,0.175,abs(v.surface.w-24.0)<0.25));
        let road_size=select(face_size,vec2<f32>(0.52,0.16),v.surface.w>25.5);
        let size=select(vec2<f32>(1.02,0.55),road_size,road);
        let ink=sample_yard_decal(v.weapon_object_pos.xy,vec2<f32>(0.0),size,row);
        wear=wear*(1.0-ink.a)+ink.rgb;
    }
    var metal=select(
        select(clamp(v.surface.y,0.0,1.0),source_material.metallic,source_material_active),
        0.0,
        apron
    );
    let wet=select(clamp(v.surface.z,0.0,1.0),source_material.wet,source_material_active);
    var rough=select(
        clamp(v.surface.x*(1.0-0.70*wet),0.055,1.0),
        source_material.roughness,
        source_material_active
    );
    if container_surface {
        metal=source_material.metallic;
        rough=source_material.roughness;
        // Geometric specular AA: unresolved folded steel should broaden its
        // reflection lobe, not turn into alternating razor-thin highlights.
        let world_footprint=max(length(dpdx(v.world_pos)),length(dpdy(v.world_pos)));
        let unresolved=smoothstep(0.025,0.14,world_footprint);
        let alpha2=rough*rough*rough*rough+unresolved*0.0064;
        rough=clamp(pow(alpha2,0.25),0.055,1.0);
    }
    if cloth {
        let up=smoothstep(0.15,0.85,n.y);
        let fabric_wet=wet*mix(0.33,0.95,up);
        rough=0.92*(1.0-0.5*fabric_wet);
        wear*=1.0-0.3*fabric_wet;
    }
    if apron {
        let deep=smoothstep(0.0,0.22,water.w);
        let grain=ground.d2.r;
        wear*=mix(0.95,mix(0.54,0.7,ground_wear.paint),water.z);
        wear*=mix(1.0,0.5,water.y);
        wear=mix(
            wear,
            wear*mix(0.85,0.4,deep)+vec3<f32>(0.004,0.006,0.0065)*deep,
            water.x
        );
        rough=mix(0.74,0.42,water.z)
            +(grain-0.5)*0.24+(ground.d1.g-0.5)*0.16
            +ground_wear.concrete*0.03-ground_wear.paint*0.05;
        rough-=ground_wear.polish*0.07+ground_wear.oil*0.16
            +max(ground_wear.tar,ground_wear.seal)*0.1;
        rough=mix(rough,0.2+(grain-0.5)*0.14,water.y*0.9);
        rough=mix(rough,0.13,film*0.8);
        rough+=smoothstep(10.0,80.0,distance(v.world_pos,camera.eye.xyz))*0.04;
        rough=mix(clamp(rough,0.1,1.0),0.055,water.x);
        if water.x+film*0.2>0.004 {
            rough+=smoothstep(10.0,34.0,distance(v.world_pos,camera.eye.xyz))*0.018*water.x;
        }
    }
    if firearm_surface {
        // Direct browser RC roughness map blend and wet albedo response.
        rough=clamp(rough+rain.rough_delta,0.10,1.0);
        rough=mix(rough,rough*0.5,rain.wet);
        rough=mix(rough,0.10,rain.drop);
        wear*=1.0-0.18*rain.wet;
    }
    rough=clamp(rough,0.0525,1.0);
    let n_dot_v=clamp(dot(n,toward),0.0,1.0);
    let n_dot_l=clamp(dot(n,light),0.0,1.0);
    let dielectric_f0=mix(vec3<f32>(0.04),vec3<f32>(0.075),max(water.x,water.y*0.5));
    let f0=mix(dielectric_f0,wear,metal);
    let diffuse_color=(1.0-metal)*wear;
    let lambert=diffuse_color/3.141592653589793;
    let direct_enabled=select(1.0,0.0,camera.sun.w>0.5);
    let direct_irradiance=vec3<f32>(1.0,0.72,0.42)*9.0*n_dot_l*visibility*direct_enabled;
    var direct_specular=direct_ggx(n,toward,light,f0,rough)*direct_irradiance;
    if apron { direct_specular=min(direct_specular,vec3<f32>(40.0)); }
    let direct=lambert*direct_irradiance+direct_specular;
    let ambient_occlusion=select(
        select(1.0,source_material.ao,source_material_active || container_surface),
        1.0,
        apron
    );

    // The broadest Gaussian tier provides the diffuse irradiance.
    let environment_intensity=select(2.0,2.7,camera.sun.w>0.5);
    let reflected_direction=reflect(-toward,n);
    let prefiltered=textureSampleLevel(
        prefiltered_environment,environment_sampler,
        environment_uv(reflected_direction),rough*9.0
    ).rgb;
    let irradiance=textureSampleLevel(
        diffuse_environment,environment_sampler,environment_uv(n),0.0
    ).rgb;
    let brdf=environment_brdf_approx(n_dot_v,rough);
    let single_scatter=f0*brdf.x+vec3<f32>(brdf.y);
    let energy_loss=1.0-brdf.x-brdf.y;
    let average_fresnel=f0+(vec3<f32>(1.0)-f0)*0.047619;
    let multi_scatter=single_scatter*average_fresnel*energy_loss
        /max(vec3<f32>(1.0)-average_fresnel*energy_loss,vec3<f32>(1e-6));
    let total_scatter=single_scatter+multi_scatter;
    let diffuse_energy=1.0-max(max(total_scatter.r,total_scatter.g),total_scatter.b);
    let specular_occlusion=clamp(pow(n_dot_v+ambient_occlusion,exp2(-16.0*rough-1.0))
        -1.0+ambient_occlusion,0.0,1.0);
    let specular_ibl=(prefiltered*single_scatter+irradiance*multi_scatter)
        *environment_intensity*specular_occlusion;
    let diffuse_ibl=irradiance*diffuse_color*diffuse_energy
        *environment_intensity*ambient_occlusion;
    let emission=wear*max(v.tint.a,0.0)*1.3;
    var result=direct+diffuse_ibl+specular_ibl+emission;
    if camera.sun.w>0.5 && v.surface.w>17.5 && v.surface.w<18.5 {
        // Water beads on the viewmodel reflect the same captured source sky.
        let sky=textureSampleLevel(
            prefiltered_environment,environment_sampler,
            environment_uv(reflect(-toward,n)),0.15
        ).rgb*environment_intensity;
        let glint=pow(max(dot(n,normalize(reflect(-toward,n)+toward)),0.0),34.0);
        result=vec3<f32>(0.013,0.022,0.029)+sky*0.18
            +vec3<f32>(0.45,0.51,0.55)*glint;
    }
    // World fixture and transient point lights use Three's distance attenuation.
    if camera.sun.w<0.5 {
        for (var light_id:u32=0u;light_id<port_lights.count.x;light_id=light_id+1u) {
            let lamp=port_lights.lights[light_id];
            let ray=lamp.position_radius.xyz-v.world_pos;
            let d=length(ray);
            let radius=lamp.position_radius.w;
            if d<radius && d>0.001 {
                let dir=ray/d;
                let distance_fraction=d/radius;
                let fade=1.0-distance_fraction*distance_fraction*distance_fraction*distance_fraction;
                let attenuation=fade*fade/max(d*d,0.01);
                let illuminance=clamp(dot(n,dir),0.0,1.0)*attenuation*lamp.color_intensity.a;
                result+=(lambert+direct_ggx(n,toward,dir,f0,rough))
                    *lamp.color_intensity.rgb*illuminance;
            }
        }
    }
    // Browser RR(): the planar mirror replaces environment radiance for
    // wet surfaces, then the regular microfacet BRDF handles Fresnel.
    if apron && mirror.params.x>0.5 && camera.eye.w>0.0 {
        let view_dir=normalize(camera.eye.xyz-v.world_pos);
        let mirror_vp=mirror.reflected_view_proj;
        let on_plane=vec4<f32>(v.world_pos.x,mirror.params.y,v.world_pos.z,1.0);
        let projected=mirror_vp*on_plane;
        if projected.w>0.0001 {
            var reflection_uv=vec2<f32>(
                0.5+0.5*projected.x/projected.w,
                0.5-0.5*projected.y/projected.w
            );
            let g_forward=normalize(-view_dir.xz+vec2<f32>(0.00001));
            let g_side=vec2<f32>(-g_forward.y,g_forward.x);
            let sin_e=clamp(view_dir.y,0.03,1.0);
            let distance_to_eye=distance(v.world_pos,camera.eye.xyz);
            let distortion=(water.x+film*0.15+0.03)
                /(1.0+distance_to_eye*0.07);
            let tilt=clamp(vec2<f32>(
                dot(ground_slope,g_side)*sin_e,dot(ground_slope,g_forward)
            )*distortion,vec2<f32>(-0.12),vec2<f32>(0.12));
            let lens_scale=0.5*vec2<f32>(
                length(vec3<f32>(mirror_vp[0].x,mirror_vp[1].x,mirror_vp[2].x)),
                length(vec3<f32>(mirror_vp[0].y,mirror_vp[1].y,mirror_vp[2].y))
            );
            // The native reflected view reverses the reference U axis,
            // and WGPU texture coordinates reverse the V axis.
            reflection_uv-=tilt*lens_scale;
            // Browser mip sampling: standing water ~lod .9, damp asphalt
            // lod 2..7.5, heavily stretched along the vertical screen axis.
            let grazing=pow(1.0-clamp(view_dir.y,0.0,1.0),5.0);
            let lod_p=clamp(rough*9.5-0.45,0.0,6.5)+0.9;
            let lod_d=clamp(3.0+rough*6.5-3.4*grazing,2.0,7.5);
            let lod0=mix(
                mix(lod_d,min(lod_d,2.6+rough*5.0),water.y),
                lod_p,water.x
            );
            let reflection_size=vec2<f32>(textureDimensions(reflected_world,0));
            let extra_lod=log2(max(reflection_size.y,1.0)/270.0);
            let lod=clamp(lod0+extra_lod,0.0,8.0);
            let stretch=vec2<f32>(0.0,-(rough*0.11+(1.0-water.x)*0.05));
            let lo=vec2<f32>(0.002);
            let hi=vec2<f32>(0.998);
            let planar=clamp(
                textureSampleLevel(
                    reflected_world,reflected_sampler,
                    clamp(reflection_uv,lo,hi),lod
                ).rgb*0.5
                +textureSampleLevel(
                    reflected_world,reflected_sampler,
                    clamp(reflection_uv+stretch,lo,hi),lod+0.6
                ).rgb*0.25
                +textureSampleLevel(
                    reflected_world,reflected_sampler,
                    clamp(reflection_uv-stretch*0.6,lo,hi),lod+0.6
                ).rgb*0.25,
                vec3<f32>(0.0),vec3<f32>(48.0)
            );
            let planar_weight=mix(
                1.0-smoothstep(0.55,0.9,rough),
                1.0,max(water.x,water.y)
            );
            let original_radiance=prefiltered*environment_intensity;
            result+=(planar-original_radiance)*single_scatter*specular_occlusion*planar_weight;
        }
    }
    return MaterialOutput(
        vec4<f32>(max(result,vec3<f32>(0.0)),1.0),
        select(select(min(distance(camera.eye.xyz,v.world_pos),60.0),60.0,camera.sun.w>0.5),select((camera.view_proj*vec4<f32>(v.world_pos,1.0)).w,0.0,camera.sun.w>0.5),camera.eye.w>1.5)
    );
}
