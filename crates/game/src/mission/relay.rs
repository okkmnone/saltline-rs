//! Game-specific read-only relay state, backed by reusable native interactions.
use engine::world::objects::HoldInteraction;

/// HUD/mission view of a GameObject-owned hold interaction.
/// No duplicate authoritative progress or completion state is stored here.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Relay {
    pub cut: bool,
    pub progress: f32,
}
impl From<&HoldInteraction> for Relay {
    fn from(interaction: &HoldInteraction) -> Self {
        Self {
            cut: interaction.complete(),
            progress: interaction.progress(),
        }
    }
}
#[cfg(test)]
mod tests {
    use engine::{math::Vector3, world::objects::InteractionSettings};

    use super::*;

    #[test]
    fn relay_state_is_only_a_view_of_generic_interaction() {
        let state = HoldInteraction::new(InteractionSettings::new(
            2.4,
            0.8,
            2.2,
            0.45,
            Vector3::Y * 1.15,
        ));
        assert_eq!(Relay::from(&state), Relay::default());
    }
}
