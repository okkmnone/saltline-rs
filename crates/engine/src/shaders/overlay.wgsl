struct UiIn {
    @location(0) pos: vec2<f32>,
    @location(1) color: vec4<f32>,
};
struct UiOut {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
};
@vertex fn vs_main(v: UiIn) -> UiOut {
    var o: UiOut;
    o.position = vec4<f32>(v.pos, 0.0, 1.0);
    o.color = v.color;
    return o;
}
@fragment fn fs_main(v: UiOut) -> @location(0) vec4<f32> {
    return v.color;
}
