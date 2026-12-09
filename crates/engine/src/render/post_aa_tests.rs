use super::*;
use crate::{
    render::atmosphere::tests::{clear, pixel, test_device},
    world::scene::ColorGrade,
};

#[test]
#[ignore = "bounded 8x8 GPU final display encoding validation"]
fn finishing_encodes_srgb_once() {
    let (device, queue) = test_device();
    let settings = PostAaSettings::new(&device);
    settings.update(
        &queue,
        0.0,
        ColorGrade {
            film_grain: 0.0,
            sharpen: 0.0,
            ..Default::default()
        },
        8,
    );
    let mut values = Vec::new();
    for format in [
        wgpu::TextureFormat::Rgba8Unorm,
        wgpu::TextureFormat::Rgba8UnormSrgb,
    ] {
        let pass = PostAa::new(&device, (8, 8), format, &settings.uniform);
        let output = target(&device, (8, 8), format, "finish regression");
        let mut encoder = device.create_command_encoder(&Default::default());
        clear(&mut encoder, &pass.graded, 0.5);
        pass.draw(&mut encoder, &output);
        values.push(pixel(&device, &queue, encoder, &output, 4, 4)[0]);
    }
    println!(
        "Final encoded midpoint: UNORM={}, sRGB={}",
        values[0], values[1]
    );
    assert!(values[0].abs_diff(128) <= 2);
    assert!(values[0].abs_diff(values[1]) <= 1);
}

#[test]
#[ignore = "bounded GPU camera motion foreground isolation validation"]
fn camera_motion_preserves_weapon_and_blurs_world() {
    let (device, queue) = test_device();
    let size = (128, 64);
    let source = target(
        &device,
        size,
        wgpu::TextureFormat::Rgba16Float,
        "motion color",
    );
    let depth = target(&device, size, wgpu::TextureFormat::R16Float, "motion depth");
    let settings = MotionSettings::new(&device);
    let pass = MotionPass::new(&device, size, &source, &depth, &settings.uniform);
    // A hard vertical edge on one surface, plus a dark near edge backed by
    // a bright far surface. The weapon row exercises the foreground sentinel.
    let mut colors = Vec::new();
    let mut depths = Vec::new();
    for y in 0..size.1 {
        for x in 0..size.0 {
            let distant = y >= 40 && x >= 64;
            let v = if distant {
                0x4800
            } else if x >= 64 {
                0x3c00
            } else {
                0_u16
            };
            colors.extend([v, v, v, 0x3c00]);
            depths.push(if y == 2 {
                0_u16
            } else if distant {
                0x5900
            } else {
                0x4000
            });
        }
    }
    for (view, bytes, bpp) in [
        (&source, bytemuck::cast_slice(&colors), 8),
        (&depth, bytemuck::cast_slice(&depths), 2),
    ] {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: view.texture(),
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size.0 * bpp),
                rows_per_image: Some(size.1),
            },
            wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
        );
    }
    // Use the actual perspective camera and enough displacement to pass
    // the source velocity threshold.
    let camera = Camera {
        eye: glam::Vec3::ZERO,
        yaw: 0.0,
        pitch: 0.0,
        roll: 0.0,
        fov: 74.0,
    };
    let prev = Camera {
        eye: glam::Vec3::new(6.0, 0.0, 0.0),
        ..camera
    };
    let mut settings = settings;
    settings.update(&queue, prev, 2.0, 0.0);
    settings.update(&queue, camera, 2.0, 0.01);
    let mut results = Vec::new();
    for (x, y) in [(64, 2), (64, 32), (63, 48)] {
        let mut encoder = device.create_command_encoder(&Default::default());
        pass.draw(&mut encoder);
        let p = pixel(&device, &queue, encoder, &pass.output, x, y);
        results.push(u16::from_le_bytes([p[0], p[1]]));
    }
    println!(
        "Motion f16: foreground={:04x}, world={:04x}, silhouette={:04x}",
        results[0], results[1], results[2]
    );
    assert_eq!(results[0], 0x3c00);
    assert!(results[1] > 0 && results[1] < 0x3c00);
    assert_eq!(
        results[2], 0,
        "far light spilled across the near silhouette"
    );
}
