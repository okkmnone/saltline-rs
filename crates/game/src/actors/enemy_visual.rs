//! Source-proportioned enemy silhouettes built from fast native procedural geometry.
pub(crate) mod gull;
pub(crate) mod hound;
use engine::assets::pcg::{GenerateAsset, GeneratedAsset, GenerationContext};

use crate::actors::enemies::EnemyKind;

pub struct EnemyVisual {
    pub kind: EnemyKind,
}
impl GenerateAsset for EnemyVisual {
    fn generate(&self, ctx: &mut GenerationContext) -> GeneratedAsset {
        let mut asset = GeneratedAsset::default();
        match self.kind {
            EnemyKind::Gull => gull::build(&mut asset, ctx),
            EnemyKind::Hound => hound::build(&mut asset, ctx),
        }
        asset
    }
}

#[cfg(test)]
mod tests {
    use engine::assets::pcg::{Quality, generate};

    use super::*;
    #[test]
    fn enemy_prefabs_have_mechanical_detail_without_external_assets() {
        for kind in [EnemyKind::Gull, EnemyKind::Hound] {
            let model = generate(&EnemyVisual { kind }, 17, Quality::Medium);
            assert!(model.len() > 30);
            assert!(model.parts.iter().any(|part| part.emissive > 0.0));
            assert!(model.parts.iter().any(|part| part.surface.metallic > 0.3));
            let low = crate::actors::enemies::EnemyModels::new(Quality::Low).prefab(kind);
            let high = crate::actors::enemies::EnemyModels::new(Quality::High).prefab(kind);
            assert!(high.model.len() > low.model.len());
        }
    }
}
