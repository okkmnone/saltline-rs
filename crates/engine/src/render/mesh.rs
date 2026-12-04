use std::mem::size_of;
use wgpu::util::DeviceExt;

pub use crate::world::scene::MeshVertex as Vertex;
use crate::world::scene::Primitive;

pub struct GpuMesh {
    pub vertex: wgpu::Buffer,
    pub index: wgpu::Buffer,
    pub indices: u32,
    pub instance: wgpu::Buffer,
    pub capacity: usize,
    previous_instances: Vec<u8>,
}

impl GpuMesh {
    pub fn new(
        device: &wgpu::Device,
        primitive: usize,
        source: Option<&crate::world::scene::MeshSource>,
    ) -> Self {
        const LAST_SLOT: usize = Primitive::COUNT - 1;
        let (vertices, indices) = match (primitive, source) {
            (3..=LAST_SLOT, Some(source)) => (source.vertices.clone(), source.indices.clone()),
            (0, _) | (3..=LAST_SLOT, None) => cube(), // neutral fallback for empty custom slots
            (1, _) => cylinder(),
            (2, _) => sphere(),
            _ => unreachable!("invalid generic mesh slot"),
        };
        let vertex = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("primitive vertices"),
            contents: bytemuck::cast_slice(&vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let index = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("primitive indices"),
            contents: bytemuck::cast_slice(&indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let capacity = 64;
        let instance = create_instances(device, capacity);
        Self {
            vertex,
            index,
            indices: indices.len() as u32,
            instance,
            capacity,
            previous_instances: Vec::new(),
        }
    }
    pub fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        instances: &[crate::world::scene::Instance],
    ) {
        if instances.is_empty() {
            return;
        }
        if instances.len() > self.capacity {
            self.capacity = instances.len().next_power_of_two();
            self.instance = create_instances(device, self.capacity);
            self.previous_instances.clear();
        }
        let raw = bytemuck::cast_slice(instances);
        let changed = first_changed_instance(&self.previous_instances, raw);
        let offset = changed * size_of::<crate::world::scene::Instance>();
        if offset < raw.len() {
            queue.write_buffer(&self.instance, offset as u64, &raw[offset..]);
        }
        self.previous_instances.truncate(offset);
        self.previous_instances.extend_from_slice(&raw[offset..]);
    }
}

/// Find the first changed aligned instance; prefixes are reused across frames.
fn first_changed_instance(previous: &[u8], current: &[u8]) -> usize {
    let size = size_of::<crate::world::scene::Instance>();
    previous
        .chunks_exact(size)
        .zip(current.chunks_exact(size))
        .take_while(|(a, b)| a == b)
        .count()
}

fn create_instances(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("instance batch"),
        size: (capacity * size_of::<crate::world::scene::Instance>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn cube() -> (Vec<Vertex>, Vec<u16>) {
    let faces = [
        (
            [1.0, 0.0, 0.0],
            [
                [0.5, -0.5, 0.5],
                [0.5, -0.5, -0.5],
                [0.5, 0.5, -0.5],
                [0.5, 0.5, 0.5],
            ],
        ),
        (
            [-1.0, 0.0, 0.0],
            [
                [-0.5, -0.5, -0.5],
                [-0.5, -0.5, 0.5],
                [-0.5, 0.5, 0.5],
                [-0.5, 0.5, -0.5],
            ],
        ),
        (
            [0.0, 1.0, 0.0],
            [
                [-0.5, 0.5, 0.5],
                [0.5, 0.5, 0.5],
                [0.5, 0.5, -0.5],
                [-0.5, 0.5, -0.5],
            ],
        ),
        (
            [0.0, -1.0, 0.0],
            [
                [-0.5, -0.5, -0.5],
                [0.5, -0.5, -0.5],
                [0.5, -0.5, 0.5],
                [-0.5, -0.5, 0.5],
            ],
        ),
        (
            [0.0, 0.0, 1.0],
            [
                [-0.5, -0.5, 0.5],
                [0.5, -0.5, 0.5],
                [0.5, 0.5, 0.5],
                [-0.5, 0.5, 0.5],
            ],
        ),
        (
            [0.0, 0.0, -1.0],
            [
                [0.5, -0.5, -0.5],
                [-0.5, -0.5, -0.5],
                [-0.5, 0.5, -0.5],
                [0.5, 0.5, -0.5],
            ],
        ),
    ];
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for (normal, corners) in faces {
        let offset = vertices.len() as u16;
        for position in corners {
            vertices.push(Vertex::new(position, normal));
        }
        indices.extend_from_slice(&[
            offset,
            offset + 1,
            offset + 2,
            offset,
            offset + 2,
            offset + 3,
        ]);
    }
    (vertices, indices)
}

fn cylinder() -> (Vec<Vertex>, Vec<u16>) {
    let mut v = Vec::new();
    let mut idx = Vec::new();
    let n = 12;
    for k in 0..n {
        let a = k as f32 * std::f32::consts::TAU / n as f32;
        let b = (k + 1) as f32 * std::f32::consts::TAU / n as f32;
        let base = v.len() as u16;
        for (angle, y) in [(a, -0.5), (b, -0.5), (b, 0.5), (a, 0.5)] {
            v.push(Vertex::new(
                [0.5 * angle.cos(), y, 0.5 * angle.sin()],
                [angle.cos(), 0.0, angle.sin()],
            ));
        }
        idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        for (y, normal, reverse) in [(0.5, 1.0, false), (-0.5, -1.0, true)] {
            let base = v.len() as u16;
            for position in [
                [0.0, y, 0.0],
                [0.5 * a.cos(), y, 0.5 * a.sin()],
                [0.5 * b.cos(), y, 0.5 * b.sin()],
            ] {
                v.push(Vertex::new(position, [0.0, normal, 0.0]));
            }
            if reverse {
                idx.extend_from_slice(&[base, base + 2, base + 1]);
            } else {
                idx.extend_from_slice(&[base, base + 1, base + 2]);
            }
        }
    }
    (v, idx)
}

fn sphere() -> (Vec<Vertex>, Vec<u16>) {
    let mut v = Vec::new();
    let mut idx = Vec::new();
    let (rings, slices) = (8, 12);
    for ring in 0..=rings {
        let theta = ring as f32 * std::f32::consts::PI / rings as f32;
        for slice in 0..=slices {
            let phi = slice as f32 * std::f32::consts::TAU / slices as f32;
            let normal = [
                theta.sin() * phi.cos(),
                theta.cos(),
                theta.sin() * phi.sin(),
            ];
            v.push(Vertex::new(normal.map(|x| x * 0.5), normal));
        }
    }
    for r in 0..rings {
        for s in 0..slices {
            let a = (r * (slices + 1) + s) as u16;
            let b = a + (slices + 1) as u16;
            idx.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    (v, idx)
}

#[cfg(test)]
mod upload_tests {
    use super::*;
    use crate::{
        math::{Matrix4x4, Vector3},
        world::scene::{Color, Instance},
    };
    fn item(id: f32) -> Instance {
        Instance::new(
            Matrix4x4::from_translation(Vector3::X * id),
            Color::rgb(0.4, 0.5, 0.6),
            0.0,
        )
    }
    #[test]
    fn unchanged_static_prefix_requires_no_gpu_transfer() {
        let old = [item(0.0), item(1.0), item(2.0)];
        let same = [item(0.0), item(1.0), item(2.0)];
        let dynamic = [item(0.0), item(1.0), item(3.0)];
        let old_bytes = bytemuck::cast_slice(&old);
        assert_eq!(
            first_changed_instance(old_bytes, bytemuck::cast_slice(&same)),
            3
        );
        assert_eq!(
            first_changed_instance(old_bytes, bytemuck::cast_slice(&dynamic)),
            2
        );
        assert_eq!(first_changed_instance(&[], old_bytes), 0);
        assert_eq!(
            first_changed_instance(old_bytes, &old_bytes[..2 * size_of::<Instance>()]),
            2
        );
    }
}
