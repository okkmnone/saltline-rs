//! Source N_() eight additive, shader-masked muzzle planes.
use super::spec::WeaponKind;
use engine::{
    math::{Matrix4x4, Quaternion, Vector3},
    world::scene::{Color, Instance, MeshSource, MeshVertex, Scene, Surface},
};

pub(crate) fn muzzle_mesh() -> MeshSource {
    let mut mesh = MeshSource {
        vertices: vec![],
        indices: vec![],
    };
    let mut quad = |points: [[f32; 3]; 4], kind: f32| {
        let base = mesh.vertices.len() as u16;
        for (p, uv) in points
            .into_iter()
            .zip([[0., 0.], [1., 0.], [1., 1.], [0., 1.]])
        {
            mesh.vertices
                .push(MeshVertex::with_color(p, [0., 0., 1.], [kind, 1., 1.]).with_uv(uv));
        }
        mesh.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    };
    let front = |r: f32, z: f32| [[-r, -r, z], [r, -r, z], [r, r, z], [-r, r, z]];
    quad(front(0.13, -0.03), 0.);
    quad(front(0.091, -0.09), 0.);
    quad(
        [
            [-0.065, 0., 0.01],
            [0.065, 0., 0.01],
            [0.065, 0., -0.34],
            [-0.065, 0., -0.34],
        ],
        1.,
    );
    quad(
        [
            [0., -0.065, 0.01],
            [0., 0.065, 0.01],
            [0., 0.065, -0.34],
            [0., -0.065, -0.34],
        ],
        1.,
    );
    quad(
        [
            [-0.17, -0.05, 0.035],
            [0.17, -0.05, 0.035],
            [0.17, 0.05, 0.035],
            [-0.17, 0.05, 0.035],
        ],
        2.,
    );
    quad(
        [
            [-0.17, 0., 0.085],
            [0.17, 0., 0.085],
            [0.17, 0., -0.015],
            [-0.17, 0., -0.015],
        ],
        2.,
    );
    quad(front(0.05, -0.01), 3.);
    quad(front(0.03, 0.02), 4.);
    mesh
}

#[derive(Clone, Copy)]
pub(super) struct FlashState {
    pub kind: WeaponKind,
    pub muzzle_z: f32,
    pub remaining: f32,
    pub duration: f32,
    pub ads: f32,
    pub shot_id: u32,
    pub heat: f32,
    pub sample_dt: f32,
}

fn random(shot: u32, salt: u32) -> f32 {
    let mut v = shot
        .wrapping_mul(747_796_405)
        .wrapping_add(salt.wrapping_mul(2_891_336_453));
    v = (v ^ (v >> 16)).wrapping_mul(0x7feb_352d);
    (v ^ (v >> 15)) as f32 / u32::MAX as f32
}

pub(super) fn draw(scene: &mut Scene, world: Matrix4x4, state: FlashState) {
    let energy = 9.5
        * ((state.remaining - state.sample_dt).max(0.0) / state.duration.max(0.001))
            .clamp(0., 1.)
            .sqrt();
    let heat = ((state.heat - 0.45) / 0.8).clamp(0., 1.) * 2.2;
    if energy <= 0.0 && heat <= 0.02 {
        return;
    }
    let factor = match state.kind {
        WeaponKind::Smg => 1.0,
        WeaponKind::Rifle => 1.15,
        WeaponKind::Shotgun => 1.32,
        WeaponKind::Dmr => 1.06,
        WeaponKind::Sniper => 1.42,
    };
    let s =
        (0.8 + random(state.shot_id, 2) * 0.5) * (1.0 - state.ads.clamp(0., 1.) * 0.38) * factor;
    let roll = (random(state.shot_id, 3) - 0.5) * 0.4;
    let model = world
        * Matrix4x4::from_scale_rotation_translation(
            Vector3::new(s, s, s * (0.8 + random(state.shot_id, 4) * 0.5)),
            Quaternion::from_rotation_z(roll),
            Vector3::new(0., 0., state.muzzle_z),
        );
    scene.viewmodel_effects.push(Instance::with_surface(
        model,
        Color::rgb(
            random(state.shot_id, 1) * 100.,
            heat,
            0.6 + random(state.shot_id, 5) * 0.6,
        ),
        energy,
        Surface::DEFAULT,
    ));
    if energy > 0. {
        scene.add_point_light(
            world.transform_point3(Vector3::new(0., 0., state.muzzle_z)),
            9.,
            Color::srgb_hex(0xffb060),
            45. * (state.remaining / 0.05).clamp(0., 1.),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_eight_quads_and_exact_muzzle_extents() {
        let mesh = muzzle_mesh();
        assert_eq!((mesh.vertices.len(), mesh.indices.len()), (32, 48));
        assert!(mesh.vertices.iter().any(|v| v.position[2] == -0.34));
        for (group, kind) in [0., 0., 1., 1., 2., 2., 3., 4.].into_iter().enumerate() {
            assert!(
                mesh.vertices[group * 4..group * 4 + 4]
                    .iter()
                    .all(|v| v.color[0] == kind)
            );
        }
    }
    #[test]
    fn source_envelope_heat_and_ads() {
        let state = FlashState {
            kind: WeaponKind::Smg,
            muzzle_z: -0.531,
            remaining: 0.05,
            duration: 0.05,
            ads: 0.,
            shot_id: 7,
            sample_dt: 0.,
            heat: 0.,
        };
        let mut hip = Scene::default();
        draw(&mut hip, Matrix4x4::IDENTITY, state);
        let mut aimed = Scene::default();
        draw(
            &mut aimed,
            Matrix4x4::IDENTITY,
            FlashState { ads: 1., ..state },
        );
        assert_eq!(hip.viewmodel_effects.len(), 1);
        assert_eq!(hip.viewmodel_effects[0].tint[3], 9.5);
        assert!(
            aimed.viewmodel_effects[0].model[0][0].abs()
                < hip.viewmodel_effects[0].model[0][0].abs()
        );
        assert!(hip.instances.iter().all(Vec::is_empty));
        let mut quiet = Scene::default();
        draw(
            &mut quiet,
            Matrix4x4::IDENTITY,
            FlashState {
                remaining: 0.,
                ..state
            },
        );
        assert!(quiet.viewmodel_effects.is_empty());
        draw(
            &mut quiet,
            Matrix4x4::IDENTITY,
            FlashState {
                remaining: 0.,
                heat: 1.3,
                ..state
            },
        );
        assert_eq!(quiet.viewmodel_effects[0].tint[3], 0.);
        assert!(quiet.viewmodel_effects[0].tint[1] > 2.);
    }
}
