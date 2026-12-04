//! Heterogeneous typed components and native, lifecycle-driven Rust behaviours.
//! Objects own their components; this is intentionally not an ECS.
use glam::Vec3;
use std::{
    any::{Any, TypeId},
    collections::HashMap,
};

use super::{events::EventQueue, hierarchy::GameObjectId, transform::Transform};

/// Marker for native data components attached directly to one game object.
///
/// A blanket implementation keeps plain Rust structs useful without macros,
/// reflection registration, archetype storage, or external scripts.
pub trait Component: Any {
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
    fn into_any(self: Box<Self>) -> Box<dyn Any>;
}
impl<T: Any> Component for T {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
    fn into_any(self: Box<Self>) -> Box<dyn Any> {
        self
    }
}

/// Scene-level typed context shared among native behaviours.
#[derive(Default)]
pub struct Resources {
    values: HashMap<TypeId, Box<dyn Any>>,
}
impl Resources {
    pub fn insert<T: Any>(&mut self, value: T) -> Option<T> {
        self.values
            .insert(TypeId::of::<T>(), Box::new(value))
            .and_then(|old| old.downcast::<T>().ok())
            .map(|boxed| *boxed)
    }
    pub fn get_resource<T: Any>(&self) -> Option<&T> {
        self.values.get(&TypeId::of::<T>())?.downcast_ref()
    }
    pub fn get_resource_mut<T: Any>(&mut self) -> Option<&mut T> {
        self.values.get_mut(&TypeId::of::<T>())?.downcast_mut()
    }
}

/// Structural mutations are deferred until the end of a world tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectCommand {
    Destroy(GameObjectId),
    SetActive(GameObjectId, bool),
}

/// Context of a native behaviour bound to a single owning game object.
pub struct BehaviourContext<'a> {
    owner: GameObjectId,
    delta_time: f32,
    transform: &'a mut Transform,
    components: &'a mut Vec<Box<dyn Component>>,
    resources: &'a mut Resources,
    commands: &'a mut Vec<ObjectCommand>,
}
impl<'a> BehaviourContext<'a> {
    pub(super) fn new(
        owner: GameObjectId,
        delta_time: f32,
        transform: &'a mut Transform,
        components: &'a mut Vec<Box<dyn Component>>,
        resources: &'a mut Resources,
        commands: &'a mut Vec<ObjectCommand>,
    ) -> Self {
        Self {
            owner,
            delta_time,
            transform,
            components,
            resources,
            commands,
        }
    }
    pub const fn owner(&self) -> GameObjectId {
        self.owner
    }
    pub const fn delta_time(&self) -> f32 {
        self.delta_time
    }
    pub const fn transform(&self) -> &Transform {
        self.transform
    }
    pub fn transform_mut(&mut self) -> &mut Transform {
        self.transform
    }
    pub fn get_component<T: Component>(&self) -> Option<&T> {
        self.components
            .iter()
            .find_map(|value| value.as_ref().as_any().downcast_ref())
    }
    pub fn get_component_mut<T: Component>(&mut self) -> Option<&mut T> {
        self.components
            .iter_mut()
            .find_map(|value| value.as_mut().as_any_mut().downcast_mut())
    }
    pub fn get_resource<T: Any>(&self) -> Option<&T> {
        self.resources.get_resource::<T>()
    }
    pub fn get_resource_mut<T: Any>(&mut self) -> Option<&mut T> {
        self.resources.get_resource_mut::<T>()
    }
    pub fn destroy_self(&mut self) {
        self.commands.push(ObjectCommand::Destroy(self.owner));
    }
    pub fn destroy(&mut self, id: GameObjectId) {
        self.commands.push(ObjectCommand::Destroy(id));
    }
    pub fn set_active(&mut self, id: GameObjectId, active: bool) {
        self.commands.push(ObjectCommand::SetActive(id, active));
    }
    /// Emit a typed native event into the registered world queue.
    ///
    /// # Panics
    /// Panics if the event type has not been registered in ObjectWorld.
    pub fn emit<E: Any>(&mut self, event: E) {
        self.get_resource_mut::<EventQueue<E>>()
            .expect("register native event type before emitting")
            .push(event);
    }
    pub fn translate(&mut self, offset: Vec3) {
        self.transform.position += offset;
    }
}

/// A native Rust component with Unity-like lifecycle callbacks.
///
/// `start` runs only once on first activation; `on_enable` and
/// `on_disable` follow the effective hierarchy active state. `update`
/// receives a frame delta from `ObjectWorld::tick`. `fixed_update` receives
/// a simulation delta from `ObjectWorld::tick_fixed`.
/// `on_destroy` runs on removal.
pub trait NativeBehaviour: Component {
    fn start(&mut self, _ctx: &mut BehaviourContext<'_>) {}
    fn on_enable(&mut self, _ctx: &mut BehaviourContext<'_>) {}
    fn update(&mut self, _ctx: &mut BehaviourContext<'_>) {}
    /// Advance simulation using a host-scheduled fixed step.
    fn fixed_update(&mut self, _ctx: &mut BehaviourContext<'_>) {}
    fn on_disable(&mut self, _ctx: &mut BehaviourContext<'_>) {}
    fn on_destroy(&mut self, _ctx: &mut BehaviourContext<'_>) {}
}

pub(super) struct BehaviourSlot {
    pub behaviour: Box<dyn NativeBehaviour>,
    pub started: bool,
    pub enabled: bool,
    pub enabled_self: bool,
}
impl BehaviourSlot {
    pub fn new<T: NativeBehaviour>(value: T) -> Self {
        Self {
            behaviour: Box::new(value),
            started: false,
            enabled: false,
            enabled_self: true,
        }
    }
}
