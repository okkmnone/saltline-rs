//! Unity-style, single-threaded GameObject composition, not an ECS.
mod collision;
mod combat;
mod component;
mod events;
mod hierarchy;
mod interaction;
mod rendering;
mod transform;
mod trigger;

pub use collision::{Collider, ColliderCoverage, CollisionGeometry};
pub use combat::{DamageResult, Health, HitRegion, Hurtbox, Recovery};
pub use component::{BehaviourContext, Component, NativeBehaviour, ObjectCommand, Resources};
pub use events::EventQueue;
pub use hierarchy::{GameObject, GameObjectId, HierarchyError, ObjectWorld};
pub use interaction::{
    HoldInteraction, HoldInteractionBehaviour, InteractionCompleted, InteractionFrame,
    InteractionSettings,
};
pub use rendering::SceneGeometry;
pub use transform::Transform;
pub use trigger::{ProximityFrame, ProximityReached, ProximityTrigger, ProximityTriggerBehaviour};

#[cfg(test)]
mod tests;
