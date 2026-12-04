@group(0) @binding(0) var glyph_atlas: texture_2d<f32>;
@group(0) @binding(1) var glyph_sampler: sampler;
struct TextIn {
    @location(0) position: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
};
struct TextOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
};
@vertex fn vs_main(v: TextIn) -> TextOut {
    var out: TextOut;
    out.position=vec4<f32>(v.position,0.0,1.0);
    out.uv=v.uv;
    out.color=v.color;
    return out;
}
@fragment fn fs_main(v: TextOut) -> @location(0) vec4<f32> {
    let alpha=textureSample(glyph_atlas,glyph_sampler,v.uv).r;
    return vec4<f32>(v.color.rgb,v.color.a*alpha);
}