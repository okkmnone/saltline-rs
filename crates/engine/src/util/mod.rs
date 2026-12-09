pub fn is_srgb(x: &wgpu::TextureFormat) -> bool {
    x.remove_srgb_suffix() != *x
}
