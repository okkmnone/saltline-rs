// Source Saltline $6, $y, Z6: linear-depth half-resolution scattering.
struct Params {
    inv_view_proj:mat4x4<f32>,
    eye:vec4<f32>,
    forward:vec4<f32>,
    sun:vec4<f32>,
    radiance:vec4<f32>,
    ambient:vec4<f32>,
    box_min:vec4<f32>,
    box_max:vec4<f32>,
    ao:vec4<f32>,
    ao_grade:vec4<f32>,
    ao_limits:vec4<f32>,
};
struct Shadow { view_proj:mat4x4<f32>, params:vec4<f32> };
@group(0) @binding(0) var src:texture_2d<f32>;
@group(0) @binding(1) var depth:texture_2d<f32>;
@group(0) @binding(2) var<uniform> p:Params;
@group(0) @binding(3) var<uniform> blur_dir:vec4<f32>;
@group(0) @binding(4) var raw_color:texture_2d<f32>;
@group(0) @binding(5) var half_depth:texture_2d<f32>;
@group(0) @binding(6) var ao_texture:texture_2d<f32>;
@group(0) @binding(7) var previous_exposure:texture_2d<f32>;
// Full-resolution depth only supplies the exact sample grid for half-depth reconstruction.
@group(0) @binding(8) var full_depth:texture_2d<f32>;
@group(1) @binding(2) var<uniform> shadow:Shadow;
@group(1) @binding(3) var shadow_depth:texture_2d<f32>;
struct Out { @builtin(position) pos:vec4<f32>, @location(0) uv:vec2<f32> };
@vertex fn vs_main(@builtin(vertex_index) id:u32)->Out {
    let xy=array<vec2<f32>,3>(vec2<f32>(-1.0,-1.0),vec2<f32>(3.0,-1.0),vec2<f32>(-1.0,3.0))[id];
    return Out(vec4<f32>(xy,0.0,1.0),xy*vec2<f32>(0.5,-0.5)+0.5);
}
fn coord(t:texture_2d<f32>, xy:vec2<i32>)->vec2<i32> {
    return clamp(xy,vec2<i32>(0),vec2<i32>(textureDimensions(t))-1);
}
@fragment fn fs_depth(v:Out)->@location(0) f32 {
    return textureLoad(depth,coord(depth,vec2<i32>(v.pos.xy)*2),0).r;
}
// fs_depth stores the even-numbered full-resolution texel. Its depth
// must be reconstructed at that texel's center, never an arbitrary ray.
fn half_sample_uv(uv:vec2<f32>)->vec2<f32> {
    let dims=vec2<f32>(textureDimensions(depth));
    let full_dims=vec2<f32>(textureDimensions(full_depth));
    let pixel=vec2<f32>(coord(depth,vec2<i32>(floor(uv*dims))))*2.0;
    return (min(pixel,full_dims-1.0)+0.5)/full_dims;
}
fn shape(h:f32)->f32 {return 0.30+0.70*exp(-max(h,0.0)/5.5);}
fn hg(mu:f32,g:f32)->f32 {
    return (1.0-g*g)/(12.566371*pow(max(1.0+g*g-2.0*g*mu,0.0001),1.5));
}
fn sun_vis(pos:vec3<f32>)->f32 {
    if shadow.params.z<0.5 {return 1.0;}
    let sc=shadow.view_proj*vec4<f32>(pos,1.0);
    let ndc=sc.xyz/sc.w;
    let uv=ndc.xy*vec2<f32>(0.5,-0.5)+0.5;
    if any(uv<vec2<f32>(0.0)) || any(uv>vec2<f32>(1.0)) || ndc.z<0.0 || ndc.z>1.0 {return 1.0;}
    let xy=vec2<i32>(uv*vec2<f32>(textureDimensions(shadow_depth)));
    let blocker=textureLoad(shadow_depth,coord(shadow_depth,xy),0).r;
    return step(ndc.z-0.0006,blocker);
}
fn horizon_color(rd:vec3<f32>)->vec3<f32>{
    let ts=clamp(dot(normalize(rd.xz+vec2<f32>(0.00001)),normalize(p.sun.xz+vec2<f32>(0.00001)))*0.5+0.5,0.0,1.0);
    let away=vec3<f32>(0.16,0.22,0.3);
    var c=mix(away,away*1.25+vec3<f32>(0.05,0.03,0.02),smoothstep(0.2,0.75,ts));
    c=mix(c,vec3<f32>(0.95,0.55,0.28)*vec3<f32>(1.9,1.55,1.2),pow(ts,6.0));
    return mix(c,vec3<f32>(1.0,0.60,0.24)*3.4,pow(ts,34.0));
}
@fragment fn fs_volume(v:Out)->@location(0) vec4<f32>{
    let z=textureLoad(depth,coord(depth,vec2<i32>(v.pos.xy)),0).r;
    if z<0.05 || p.eye.w<=0.0 {return vec4<f32>(0.0,0.0,0.0,1.0);}
    let ndc=half_sample_uv(v.uv)*vec2<f32>(2.0,-2.0)+vec2<f32>(-1.0,1.0);
    let far=p.inv_view_proj*vec4<f32>(ndc,1.0,1.0);
    let rd=normalize(far.xyz/far.w-p.eye.xyz);
    let dist=z/max(dot(rd,p.forward.xyz),0.001);
    let sky=z>900.0*0.97;
    let maxd=min(dist,select(170.0,170.0*0.55,sky));
    let mu=dot(rd,p.sun.xyz);
    let phase=min(hg(mu,0.78)*0.55+hg(mu,0.25)*0.45,1.15);
    let source_pixel=vec2<f32>(v.pos.x,f32(textureDimensions(depth).y)-v.pos.y);
    let j=fract(52.9829189*fract(dot(source_pixel,vec2<f32>(0.06711056,0.00583715))));
    var acc=vec3<f32>(0.0); var trans=1.0; var prev=0.0;
    let steps=u32(p.eye.w);
    for(var i=0u;i<steps;i++){
        let f=f32(i+1u)/f32(steps);
        let t=maxd*f*(0.35+0.65*f);
        let ds=t-prev;
        let sample_t=prev+ds*j;
        let pt=p.eye.xyz+rd*sample_t;
        let sh=sun_vis(pt);
        let inb=select(0.0,1.0,all(pt>=p.box_min.xyz)&&all(pt<=p.box_max.xyz));
        let ext=p.sun.w*shape(pt.y)*(1.0+p.box_min.w*inb);
        let ti=exp(-ext*ds);
        let near_w=mix(2.3,0.55,smoothstep(4.0,85.0,sample_t));
        let light=p.radiance.rgb*(phase*sh*mix(near_w,1.6,inb))+p.ambient.rgb*(0.40+0.60*sh)*mix(1.0,0.22,inb);
        acc+=trans*light*(1.0-ti); trans*=ti; prev=t;
    }
    if !sky && dist>170.0 {
        let tau=p.sun.w*0.42*(dist-170.0)*0.5*(shape(p.eye.y+rd.y*170.0)+shape(p.eye.y+rd.y*dist));
        let tf=exp(-tau);
        acc+=trans*(horizon_color(rd)*0.5+p.ambient.rgb*0.6)*(1.0-tf);trans*=tf;
    }
    return vec4<f32>(acc,trans);
}
// Y6: view-space spiral AO, normals from the closest depth differences.
fn ao_z(uv:vec2<f32>)->f32 {
    return textureLoad(depth,coord(depth,vec2<i32>(floor(uv*vec2<f32>(textureDimensions(depth))))),0).r;
}
fn ao_pos(uv:vec2<f32>,z:f32)->vec3<f32>{
    return vec3<f32>((half_sample_uv(uv)*vec2<f32>(2.0,-2.0)+vec2<f32>(-1.0,1.0))*p.ao.xy*z,-z);
}
@fragment fn fs_ao(v:Out)->@location(0) vec4<f32>{
    let z=ao_z(v.uv);
    if z<0.05 || z>140.0 || p.ao_grade.x<=0.0 {return vec4<f32>(1.0);}
    let texel=1.0/vec2<f32>(textureDimensions(depth));
    let ox=vec2<f32>(texel.x,0.0);let oy=vec2<f32>(0.0,-texel.y);
    let center=ao_pos(v.uv,z);
    let zl=ao_z(v.uv-ox);let zr=ao_z(v.uv+ox);
    let zd=ao_z(v.uv-oy);let zu=ao_z(v.uv+oy);
    // Weapon-depth sentinel and sky are not neighboring world surfaces.
    let dl=select(abs(zl-z),1e9,zl<0.05||zl>899.0);
    let dr=select(abs(zr-z),1e9,zr<0.05||zr>899.0);
    let dd=select(abs(zd-z),1e9,zd<0.05||zd>899.0);
    let du=select(abs(zu-z),1e9,zu<0.05||zu>899.0);
    if min(dl,dr)>1e8 || min(dd,du)>1e8 {return vec4<f32>(1.0);}
    let dx=select(ao_pos(v.uv+ox,zr)-center,center-ao_pos(v.uv-ox,zl),dl<dr);
    let dy=select(ao_pos(v.uv+oy,zu)-center,center-ao_pos(v.uv-oy,zd),dd<du);
    let normal=cross(dx,dy);
    if dot(normal,normal)<1e-12 {return vec4<f32>(1.0);}
    let n=normalize(normal);
    let radius=p.ao.z*(0.6+0.4*clamp(z/12.0,0.0,1.0));
    let ruv=clamp(radius/(2.0*z*p.ao.y),min(3.0*texel.y,0.14),0.14);
    let r2=radius*radius;
    let rotation=fract(52.9829189*fract(dot(vec2<f32>(v.pos.x,f32(textureDimensions(depth).y)-v.pos.y),vec2<f32>(0.06711056,0.00583715))))*6.2831853;
    var sum=0.0;
    let taps=u32(clamp(p.ao_limits.z,8.0,16.0));
    for(var i=0u;i<taps;i++){
        let a=(f32(i)+0.5)/f32(taps);
        let th=a*6.2831853*3.0+rotation;
        let uv=v.uv+vec2<f32>(cos(th)*p.ao.y/p.ao.x,-sin(th))*a*ruv;
        let zs=ao_z(uv);
        // Native foreground sentinel is not part of world geometry.
        if zs<0.05 || zs>899.0 {continue;}
        let delta=ao_pos(uv,zs)-center;
        let vv=dot(delta,delta);let vn=dot(delta,n);
        let f=max(r2-vv,0.0);
        sum+=f*f*f*max((vn-(0.015+0.004*z))/(vv+0.004),0.0);
    }
    let ao=max(0.0,1.0-p.ao.w*sum*5.0/(r2*r2*r2*f32(taps)));
    return vec4<f32>(mix(ao,1.0,smoothstep(70.0,140.0,z)));
}
@fragment fn fs_blur(v:Out)->@location(0) vec4<f32>{
    let xy=vec2<i32>(v.pos.xy);let z0=textureLoad(depth,coord(depth,xy),0).r;
    let zc=min(z0,300.0);
    var acc=vec4<f32>(0.0);var ws=0.0;
    for(var i=-3;i<=3;i++){
        let q=xy+vec2<i32>(blur_dir.xy)*i;
        let zs=textureLoad(depth,coord(depth,q),0).r;
        if (zs<0.05)!=(z0<0.05) || (zs>899.0)!=(z0>899.0) {continue;}
        let z=min(zs,300.0);
        let w=(1.0-abs(f32(i))*0.22)*max(0.0,1.0-abs(z-zc)/(blur_dir.z*zc+0.02));
        acc+=textureLoad(src,coord(src,q),0)*w;ws+=w;
    }
    return acc/max(ws,0.0001);
}
@fragment fn fs_composite(v:Out)->@location(0) vec4<f32>{
    let xy=vec2<i32>(v.pos.xy);
    let c=textureLoad(raw_color,coord(raw_color,xy),0);
    let z=textureLoad(depth,coord(depth,xy),0).r;
    if z<0.05 {return c;}
    let dims=vec2<f32>(textureDimensions(src));
    let hp=v.uv*dims-0.5;let f=fract(hp);let base=vec2<i32>(floor(hp));
    let zc=min(z,300.0);
    var vol=vec4<f32>(0.0);var ao=0.0;var ws=0.0;var ao_ws=0.0;
    for(var k=0u;k<4u;k++){
        let o=vec2<i32>(i32(k&1u),i32(k>>1u));let q=base+o;
        let sample_z=textureLoad(half_depth,coord(half_depth,q),0).r;
        if sample_z<0.05 || (sample_z>899.0)!=(z>899.0) {continue;}
        let zh=min(sample_z,300.0);
        let dz=abs(zh-zc);
        let w=select(1.0-f.x,f.x,o.x==1)*select(1.0-f.y,f.y,o.y==1);
        let vw=w/(0.015+dz/zc);
        // AO has a much tighter rejection radius than fog. Never let dark
        // occlusion on an unrelated background create a translucent halo.
        let aw=vw*max(0.0,1.0-dz/(0.04*zc+0.02));
        vol+=textureLoad(src,coord(src,q),0)*vw;ws+=vw;
        ao+=textureLoad(ao_texture,coord(ao_texture,q),0).r*aw;ao_ws+=aw;
    }
    vol=select(vec4<f32>(0.0,0.0,0.0,1.0),vol/max(ws,0.00001),ws>0.00001);
    let resolved_ao=select(1.0,ao/max(ao_ws,0.00001),ao_ws>0.00001);
    var col=max(c.rgb,vec3<f32>(0.0));
    if p.ao_grade.x>0.0 && z<899.0 {
        let history=textureLoad(previous_exposure,vec2<i32>(0),0).r;
        let lum=select(max(history,0.0001),p.ao_grade.z,history<=0.0);
        let adapted=clamp(pow(p.ao_grade.z/lum,0.85),p.ao_limits.x,p.ao_limits.y);
        let exposure=p.ao_grade.y*mix(1.0,adapted,p.ao_grade.w);
        let lit=smoothstep(0.16,0.85,dot(col,vec3<f32>(0.2126,0.7152,0.0722))*exposure);
        let a=mix(1.0,resolved_ao,p.ao_grade.x*(1.0-0.8*lit));
        col*=mix(vec3<f32>(a),vec3<f32>(1.0),vec3<f32>(0.0,0.03,0.07));
    }
    return vec4<f32>(col*vol.a+vol.rgb,c.a);
}
