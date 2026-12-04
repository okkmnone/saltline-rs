//! Reference PAC-9 finish families, without imported textures or extra GPU binds.
use engine::world::scene::{Color, Surface};

pub(super) const ANODIZED_TINT: Color = Color::rgb(0.0085, 0.009, 0.0105);
pub(super) const PHOSPHATE: Color = Color::rgb(0.016, 0.016, 0.0165);
// Source receiver side-rail Rt() calls multiply phosphate by [.4,.4,.42].
pub(super) const POLYMER: Color = Color::rgb(0.0125, 0.0128, 0.0135);
pub(super) const RECESS: Color = Color::rgb(0.011, 0.013, 0.017);
pub(super) const PLAIN: Color = Color::rgb(0.022, 0.022, 0.023);
pub(super) const PLAIN_DARK: Color = Color::rgb(0.012, 0.012, 0.013);
pub(super) const TAN: Color = Color::rgb(0.105, 0.08, 0.05);
// The browser PAC-9 uses MeshStandardMaterial base colors plus Bf(); only
// glove_fabric uses the separate source material table.
pub(super) const SLEEVE: Color = Color::rgb(1.0, 1.0, 1.0);
pub(super) const CUFF: Color = Color::rgb(1.0, 1.0, 1.0);
pub(super) const GLOVE: Color = Color::rgb(1.0, 1.0, 1.0);

pub(super) const METAL_FINISH: Surface = Surface::new(0.40, 0.45, 0.0, -2.0);
pub(super) const PHOSPHATE_FINISH: Surface = Surface::new(0.50, 0.70, 0.0, 7.0);
pub(super) const POLYMER_FINISH: Surface = Surface::new(0.62, 0.0, 0.0, 10.0);
pub(super) const TAN_FINISH: Surface = Surface::new(0.62, 0.0, 0.0, 11.0);
pub(super) const PLAIN_FINISH: Surface = Surface::new(0.92, 0.0, 0.0, -4.0);
// The source uses one triplanar glove_fabric material for sleeve, cuff, palm,
// guard, tabs and all fingers. Geometry carries the authored color variation.
pub(super) const SLEEVE_FINISH: Surface =
    Surface::source_material(crate::world::source_materials::GLOVE_FABRIC_ID, 3.0);
pub(super) const GLOVE_FINISH: Surface = SLEEVE_FINISH;
pub(super) const SKINNED_GLOVE_FINISH: Surface = SLEEVE_FINISH;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_referenced_rain_is_retained_material_not_sphere_particles() {
        let source_path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/saltline/index.html");
        let source = std::fs::read_to_string(source_path)
            .expect("browser reference must be part of the faithful port");
        // The browser explicitly patches PAC-9 MeshStandardMaterial shaders
        // in AC/RC/CC. These precise source frequencies are regression anchors.
        for source_phrase in [
            "function Bf(i,e)",
            "vec2 dDrops(vec2 uv, float cell, float seed)",
            "dDrops(dUV, 0.0046, 3.0)",
            "dDrops(dUV + 0.31, 0.0023, 9.0)",
            "smoothstep(0.30, 0.75, vWNrm.y) * uRain",
            "normal = dBump(normal, dHt + dDropH * 0.32)",
        ] {
            assert!(
                source.contains(source_phrase),
                "missing source droplet shader anchor: {source_phrase}"
            );
        }
        let shader = include_str!("../shaders/saltline_world.wgsl");
        for translated in [
            "fn weapon_drops(",
            "weapon_drops(dUV,0.0046,3.0)",
            "weapon_drops(dUV+vec2<f32>(0.31),0.0023,9.0)",
            "smoothstep(0.30,0.75,world_up)",
            "dHt+dDropH*0.32",
            "fn weapon_rain_bump(",
            "rough=mix(rough,0.10,rain.drop)",
        ] {
            assert!(
                shader.contains(translated),
                "the native port omitted source wet-surface calculation: {translated}"
            );
        }
        // The old static 3D bead models and falling splashes must not
        // reappear, even if they look cosmetically convincing.
        let generated = engine::assets::pcg::generate(
            &crate::weapon::generator::WeaponGenerator {
                kind: crate::weapon::spec::WeaponKind::Smg,
            },
            1000,
            engine::assets::pcg::Quality::High,
        );
        assert!(
            generated
                .parts
                .iter()
                .all(|part| part.surface.pattern != 18.0),
            "source material wetness must not spawn standalone droplet meshes"
        );
    }

    #[test]
    fn pac9_base_materials_match_browser_mesh_standard_constants() {
        let source = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/saltline/index.html"),
        )
        .expect("source must be readable");
        for snippet in [
            "color:new Ve(.0085,.009,.0105),roughness:.4,metalness:.45",
            "color:new Ve(.016,.016,.0165),roughness:.5,metalness:.7",
            "color:new Ve(.0125,.0128,.0135),roughness:.62,metalness:0",
            "color:new Ve(.105,.08,.05),roughness:.62,metalness:0",
            "color:16777215,roughness:.92,metalness:0,vertexColors:!0",
            "glove_fabric:Nt(\"fabric\",{tint:1,color:2303530,wet:[.3,.7,.6,0],macro:[.08,.04,8,0]})",
            "glove_fabric:3",
            "vertexColors:!0,scale:n[Me]||1",
        ] {
            assert!(
                source.contains(snippet),
                "missing reference material: {snippet}"
            );
        }
        assert_eq!(ANODIZED_TINT.0[0..3], [0.0085, 0.009, 0.0105]);
        assert_eq!(PHOSPHATE.0[0..3], [0.016, 0.016, 0.0165]);
        assert_eq!(POLYMER.0[0..3], [0.0125, 0.0128, 0.0135]);
        assert_eq!(TAN.0[0..3], [0.105, 0.08, 0.05]);
        assert_eq!(PLAIN.0[0..3], [0.022, 0.022, 0.023]);
        assert_eq!(PLAIN_DARK.0[0..3], [0.012, 0.012, 0.013]);
        assert_eq!(PLAIN_FINISH.roughness, 0.92);
        assert_eq!(PLAIN_FINISH.metallic, 0.0);
        assert_eq!(METAL_FINISH.pattern, -2.0, "source Bf() anodized family");
        assert_eq!(METAL_FINISH.roughness, 0.4);
        assert_eq!(METAL_FINISH.metallic, 0.45);
        assert_eq!(METAL_FINISH.wetness, 0.0);
        for (surface, rough, metal) in [
            (PHOSPHATE_FINISH, 0.5, 0.7),
            (POLYMER_FINISH, 0.62, 0.0),
            (TAN_FINISH, 0.62, 0.0),
        ] {
            assert_eq!(surface.roughness, rough);
            assert_eq!(surface.metallic, metal);
            assert_eq!(
                surface.wetness, 0.0,
                "reference Bf() shader already applies rain-driven wetness"
            );
        }
    }
    #[test]
    fn pac9_anodized_uses_browser_mesh_standard_pbr_and_bf_not_the_world_material_pack() {
        let source = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/saltline/index.html"),
        )
        .expect("browser source must be readable");
        assert!(source.contains("color:new Ve(.0085,.009,.0105),roughness:.4,metalness:.45"));
        let shader = include_str!("../shaders/saltline_world.wgsl");
        assert!(
            shader.contains("source_anodized_finish=camera.sun.w>0.5 && abs(v.surface.w+2.0)<0.1")
        );
        assert!(shader.contains("source_material_active=v.surface.w< -0.5"));
        assert!(shader.contains("&& !source_anodized_finish && !source_gunmetal_finish"));
        assert!(
            shader.contains("source_plain_finish=camera.sun.w>0.5 && abs(v.surface.w+4.0)<0.1")
        );
        assert!(shader.contains("&& !source_plain_finish"));
        assert!(shader.contains("let use_detail=!source_material_active && !source_plain_finish"));
        assert!(shader.contains("if source_pac9_finish && !source_material_active"));
        assert_eq!(ANODIZED_TINT.0, [0.0085, 0.009, 0.0105]);
        assert_eq!(METAL_FINISH.params(), [0.4, 0.45, 0.0, -2.0]);
    }

    #[test]
    fn source_gunmetal_definition_matches_the_reference_material_pack() {
        let pack = crate::world::source_materials::load();
        let material = pack.definitions[crate::world::source_materials::GUNMETAL_ID as usize];
        assert_eq!(material.flags[0], 16, "gunmetal uses source family sixteen");
        assert_eq!(
            material.flags[1], 1,
            "gunmetal overlays wear on its base tint"
        );
        assert_eq!(material.flags[3] >> 16, 0, "source gunmetal seed");
        assert_eq!(material.pbr_params[3], 0.6, "source gunmetal wear amount");
        assert_eq!(material.pbr_params[1], 1.0, "source gunmetal metalness");
        assert_eq!(
            &material.color[..3],
            &[0.023153367, 0.026241222, 0.030713445],
            "source gunmetal base color"
        );
        let source = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/saltline/index.html"),
        )
        .expect("browser source must be readable");
        assert!(source.contains("gunmetal:{fn:\"gunmetal\",size:.5,tile:.25,bump:.3,p:[.6]}"));
        assert!(source.contains(
            "gunmetal:Nt(\"gunmetal\",{tint:1,color:2764081,wet:[0,.75,.6,.5],macro:[.08,.06,6,0]})"
        ));

        let shader = include_str!("../shaders/saltline_world.wgsl");
        for translated in [
            "if family==0u || family==16u",
            "source_material_fbm(uv,vec2<f32>(160.0),3u,1.0+seed)",
            "source_material_voronoi(uv*200.0,vec2<f32>(200.0),4.0+seed)",
            "uv,24.0,7.0+seed,0.011,1.2,6.3,0.32",
            "source_gunmetal_finish=camera.sun.w>0.5 && abs(v.surface.w+20.0)<0.1",
            "abs(v.surface.w-7.0)<0.1 || source_gunmetal_finish",
        ] {
            assert!(
                shader.contains(translated),
                "the bounded shared gunmetal family omitted {translated}"
            );
        }
    }

    #[test]
    fn source_glove_fabric_shader_is_procedural_triplanar() {
        let shader = include_str!("../shaders/saltline_world.wgsl");
        for translated in [
            "fn source_material_pattern(",
            "fn source_material_pcg3(",
            "v=v*vec3<u32>(1664525u)+vec3<u32>(1013904223u);",
            "fn source_material_gradient_noise(",
            "fn source_material_fbm(",
            "value+=amplitude*source_material_gradient_noise(p*f,f,seed+f32(octave)*7.0);",
            "family==12u",
            "let frequency=36.0;",
            "let warp=sin(q.x*3.14159);",
            "let weft=sin(q.y*3.14159);",
            "height=0.2+weave_height*0.7+(fibre-0.5)*0.15;",
            "ao=0.5+0.5*weave_height;",
            "source_material_pattern(family,tint_mode,uv_x,generator_parameter,generator_seed)",
            "source_material_pattern(family,tint_mode,uv_y,generator_parameter,generator_seed)",
            "source_material_pattern(family,tint_mode,uv_z,generator_parameter,generator_seed)",
            "fn source_material_uv_gradient(",
            "let normal_strength=material.texture_params.z*0.001",
        ] {
            assert!(
                shader.contains(translated),
                "the shared glove_fabric shader omitted {translated}"
            );
        }
    }

    #[test]
    fn viewmodel_lighting_bypasses_world_shadows_and_uses_source_environment_fill() {
        let source = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/saltline/index.html"),
        )
        .expect("browser renderer source must be present");
        assert!(source.contains("N.viewFill||1.35"));
        assert!(source.contains("Jy=2"));
        assert!(source.contains("r.environmentIntensity=F*(re?Ky/Jy:1)*(N.viewFill||1.35)"));
        let shader = include_str!("../shaders/saltline_world.wgsl");
        assert!(shader.contains("let visibility=select("));
        assert!(
            shader.contains("directional_shadow(v.world_pos,normalize(v.normal),v.position.xy)")
        );
        assert!(shader.contains("let direct_enabled=select(1.0,0.0,camera.sun.w>0.5)"));
        assert!(shader.contains("let environment_intensity=select(2.0,2.7,camera.sun.w>0.5)"));
        assert!(shader.contains("prefiltered_environment,environment_sampler"));
        assert!(shader.contains("diffuse_environment,environment_sampler"));
        assert!(
            shader
                .contains("let specular_ibl=(prefiltered*single_scatter+irradiance*multi_scatter)")
        );
        assert!(shader.contains("let diffuse_ibl=irradiance*diffuse_color*diffuse_energy"));
    }

    #[test]
    fn source_material_families_share_one_authored_glove_fabric() {
        let finishes = [
            METAL_FINISH,
            PHOSPHATE_FINISH,
            POLYMER_FINISH,
            TAN_FINISH,
            SLEEVE_FINISH,
            GLOVE_FINISH,
            SKINNED_GLOVE_FINISH,
        ];
        assert_eq!(finishes[0].pattern, -2.0, "anodized Bf() family");
        assert_eq!(finishes[0].roughness, 0.4);
        assert_eq!(finishes[0].metallic, 0.45);
        assert_eq!(finishes[0].wetness, 0.0);
        for (index, finish) in finishes[1..4].iter().enumerate() {
            assert_eq!(finish.pattern, [7.0, 10.0, 11.0][index]);
            assert!((0.0..=1.0).contains(&finish.roughness));
            assert!((0.0..=1.0).contains(&finish.metallic));
            assert_eq!(finish.wetness, 0.0);
        }
        for finish in &finishes[4..] {
            assert_eq!(
                finish.pattern,
                -((crate::world::source_materials::GLOVE_FABRIC_ID as f32) + 1.0)
            );
            assert_eq!(finish.roughness, 3.0, "source q.scale is three");
            assert_eq!(
                finish.wetness, 1.0,
                "source material wetness is weather-driven"
            );
        }
        assert!(
            finishes
                .iter()
                .all(|finish| finish.params().iter().all(|value| value.is_finite()))
        );
        let gunmetal = crate::world::source_materials::load().definitions
            [crate::world::source_materials::GUNMETAL_ID as usize];
        assert_eq!(gunmetal.pbr_params[1], 1.0, "source gunmetal metalness");
        assert_eq!(SLEEVE_FINISH.roughness, 3.0);
        assert_eq!(SLEEVE_FINISH.metallic, 0.0);
        assert_eq!(SLEEVE_FINISH.wetness, 1.0);
        assert_eq!(SLEEVE_FINISH.params(), GLOVE_FINISH.params());
        assert_eq!(SLEEVE_FINISH.params(), SKINNED_GLOVE_FINISH.params());
        assert_eq!(SLEEVE.0, [1.0, 1.0, 1.0]);
        assert_eq!(SLEEVE.0, CUFF.0);
        assert_eq!(SLEEVE.0, GLOVE.0);
        let fabric = crate::world::source_materials::load().definitions
            [crate::world::source_materials::GLOVE_FABRIC_ID as usize];
        assert_eq!(&fabric.color[..3], &[0.016807376, 0.019382361, 0.023153367]);
        let pigments = [TAN, POLYMER];
        assert!(pigments[0].0[0] > pigments[1].0[0]);
    }
}
