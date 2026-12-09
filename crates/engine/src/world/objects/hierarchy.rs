//! Generational game-object ownership, hierarchy and single-threaded lifecycle.
use std::any::Any;

use glam::Mat4;
use slotmap::{SlotMap, new_key_type};
use thiserror::Error;

use super::{
    component::{
        BehaviourContext, BehaviourSlot, Component, NativeBehaviour, ObjectCommand, Resources,
    },
    transform::Transform,
};

new_key_type! {pub struct GameObjectId;}

/// Errors for invalid hierarchy edits; stale object IDs never alias newer objects.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum HierarchyError {
    #[error("object ID is absent or has been destroyed")]
    MissingObject,
    #[error("an object cannot become its own parent or its descendant's parent")]
    Cycle,
}

/// One named object, one transform, directly owned components and native behaviours.
///
/// This is classic object composition, NOT an ECS archetype/table arrangement.
pub struct GameObject {
    pub name: String,
    pub transform: Transform,
    pub active: bool,
    parent: Option<GameObjectId>,
    children: Vec<GameObjectId>,
    components: Vec<Box<dyn Component>>,
    behaviours: Vec<BehaviourSlot>,
}
impl GameObject {
    fn named(name: String) -> Self {
        Self {
            name,
            transform: Transform::default(),
            active: true,
            parent: None,
            children: Vec::new(),
            components: Vec::new(),
            behaviours: Vec::new(),
        }
    }

    pub const fn parent(&self) -> Option<GameObjectId> {
        self.parent
    }

    pub fn children(&self) -> &[GameObjectId] {
        &self.children
    }

    pub fn get_component<T: Component>(&self) -> Option<&T> {
        self.components
            .iter()
            .find_map(|item| item.as_ref().as_any().downcast_ref())
    }

    pub fn get_component_mut<T: Component>(&mut self) -> Option<&mut T> {
        self.components
            .iter_mut()
            .find_map(|item| item.as_mut().as_any_mut().downcast_mut())
    }

    /// Add or replace a component type and return the component now stored on this object.
    ///
    /// A SceneGeometry component also creates or removes its derived collider.
    ///
    /// # Panics
    /// Panics if the just-inserted component cannot be retrieved by its concrete type.
    pub fn add_component<T: Component>(&mut self, component: T) -> &mut T {
        let collider = component
            .as_any()
            .downcast_ref::<super::rendering::SceneGeometry>()
            .map(|visual| {
                visual
                    .collision_enabled
                    .then(|| super::collision::Collider::from_scene(&visual.geometry))
            });
        if let Some(collider) = collider {
            if let Some(collider) = collider {
                self.add_component(collider);
            } else {
                let _ = self.remove_component::<super::collision::Collider>();
            }
        }
        if let Some(existing) = self
            .components
            .iter_mut()
            .find(|item| item.as_ref().as_any().is::<T>())
        {
            *existing = Box::new(component);
        } else {
            self.components.push(Box::new(component));
        }
        self.get_component_mut::<T>()
            .expect("component was inserted or replaced")
    }

    /// Remove a native data component without affecting behaviour lifecycle.
    pub fn remove_component<T: Component>(&mut self) -> Option<T> {
        let position = self
            .components
            .iter()
            .position(|entry| entry.as_ref().as_any().is::<T>())?;
        let boxed = self.components.remove(position);
        boxed.into_any().downcast::<T>().ok().map(|value| *value)
    }

    /// Toggle a specific behaviour type; lifecycle transitions run on the next tick.
    pub fn set_behaviour_enabled<T: NativeBehaviour>(&mut self, enabled: bool) -> bool {
        if let Some(slot) = self
            .behaviours
            .iter_mut()
            .find(|slot| slot.behaviour.as_ref().as_any().is::<T>())
        {
            slot.enabled_self = enabled;
            true
        } else {
            false
        }
    }

    pub fn add_behaviour<T: NativeBehaviour>(&mut self, behaviour: T) {
        self.behaviours.push(BehaviourSlot::new(behaviour));
    }

    pub fn get_behaviour<T: NativeBehaviour>(&self) -> Option<&T> {
        self.behaviours
            .iter()
            .find_map(|slot| slot.behaviour.as_ref().as_any().downcast_ref())
    }

    pub fn get_behaviour_mut<T: NativeBehaviour>(&mut self) -> Option<&mut T> {
        self.behaviours
            .iter_mut()
            .find_map(|slot| slot.behaviour.as_mut().as_any_mut().downcast_mut())
    }
}

/// Hierarchical object scene. All ownership and callbacks run on the main thread.
#[derive(Default)]
pub struct ObjectWorld {
    pub(super) objects: SlotMap<GameObjectId, GameObject>,
    resources: Resources,
}
impl ObjectWorld {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn spawn(&mut self, name: impl Into<String>) -> GameObjectId {
        self.objects.insert(GameObject::named(name.into()))
    }

    pub fn spawn_child(
        &mut self,
        parent: GameObjectId,
        name: impl Into<String>,
    ) -> Result<GameObjectId, HierarchyError> {
        if !self.objects.contains_key(parent) {
            return Err(HierarchyError::MissingObject);
        }
        let child = self.spawn(name);
        self.set_parent(child, Some(parent))?;
        Ok(child)
    }

    /// Iterate typed components on effectively active objects.
    pub fn active_components<T: Component>(&self) -> impl Iterator<Item = (GameObjectId, &T)> {
        self.objects.iter().filter_map(|(id, object)| {
            let component = object.get_component::<T>()?;
            (self.active_in_hierarchy(id) == Some(true)).then_some((id, component))
        })
    }

    pub fn contains(&self, id: GameObjectId) -> bool {
        self.objects.contains_key(id)
    }

    pub fn find_by_name(&self, name: &str) -> Option<GameObjectId> {
        self.objects
            .iter()
            .find_map(|(id, object)| (object.name == name).then_some(id))
    }

    pub fn count(&self) -> usize {
        self.objects.len()
    }

    pub fn get(&self, id: GameObjectId) -> Option<&GameObject> {
        self.objects.get(id)
    }

    pub fn get_mut(&mut self, id: GameObjectId) -> Option<&mut GameObject> {
        self.objects.get_mut(id)
    }

    pub fn get_component<T: Component>(&self, id: GameObjectId) -> Option<&T> {
        self.get(id)?.get_component::<T>()
    }

    pub fn get_component_mut<T: Component>(&mut self, id: GameObjectId) -> Option<&mut T> {
        self.get_mut(id)?.get_component_mut::<T>()
    }

    pub fn insert_resource<T: Any>(&mut self, value: T) -> Option<T> {
        self.resources.insert(value)
    }

    pub fn get_resource<T: Any>(&self) -> Option<&T> {
        self.resources.get_resource::<T>()
    }

    pub fn get_resource_mut<T: Any>(&mut self) -> Option<&mut T> {
        self.resources.get_resource_mut::<T>()
    }

    pub fn set_active(&mut self, id: GameObjectId, active: bool) -> Result<(), HierarchyError> {
        self.get_mut(id)
            .ok_or(HierarchyError::MissingObject)?
            .active = active;
        Ok(())
    }

    pub fn active_in_hierarchy(&self, id: GameObjectId) -> Option<bool> {
        let mut cursor = Some(id);
        while let Some(at) = cursor {
            let object = self.get(at)?;
            if !object.active {
                return Some(false);
            }
            cursor = object.parent;
        }
        Some(true)
    }

    pub fn set_parent(
        &mut self,
        id: GameObjectId,
        new_parent: Option<GameObjectId>,
    ) -> Result<(), HierarchyError> {
        let old_parent = self.get(id).ok_or(HierarchyError::MissingObject)?.parent;
        if let Some(parent) = new_parent {
            if !self.contains(parent) {
                return Err(HierarchyError::MissingObject);
            }
            let mut cursor = Some(parent);
            while let Some(at) = cursor {
                if at == id {
                    return Err(HierarchyError::Cycle);
                }
                cursor = self.get(at).ok_or(HierarchyError::MissingObject)?.parent;
            }
        }
        if old_parent == new_parent {
            return Ok(());
        }
        if let Some(parent) = old_parent
            && let Some(obj) = self.get_mut(parent)
        {
            obj.children.retain(|child| *child != id);
        }
        self.get_mut(id)
            .ok_or(HierarchyError::MissingObject)?
            .parent = new_parent;
        if let Some(parent) = new_parent {
            self.get_mut(parent)
                .ok_or(HierarchyError::MissingObject)?
                .children
                .push(id);
        }
        Ok(())
    }

    /// Bake current GameObject collider components, including transforms and
    /// active hierarchy. Rebuild when a static prop moves or changes shape.
    /// The caller can pass authored terrain/cover AABBs to preserve hand-made
    /// collision where source geometry cannot be reduced to boxes.
    /// Count coverage of procedural models by automatically attached colliders.
    /// Intended as an audit and regression tool: visual-only instances are
    /// distinguishable from accidental missing collider components.
    pub fn collider_coverage(&self) -> super::collision::ColliderCoverage {
        use super::collision::ColliderCoverage;
        let mut report = ColliderCoverage::default();
        for (id, obj) in &self.objects {
            if self.active_in_hierarchy(id) != Some(true) {
                continue;
            }
            let Some(geom) = obj.get_component::<super::rendering::SceneGeometry>() else {
                continue;
            };
            report.visual_objects += 1;
            if !geom.collision_enabled {
                report.excluded_visual_only += 1;
            } else if let Some(collider) = obj.get_component::<super::collision::Collider>() {
                report.generated_colliders += 1;
                report.shapes += collider.shapes.len();
                if collider.shapes.is_empty() && geom.geometry.count() > 0 {
                    report.missing += 1;
                }
            } else {
                report.missing += 1;
            }
        }
        report
    }

    pub fn bake_colliders(
        &self,
        baseline: &super::super::physics::CollisionWorld,
    ) -> super::super::physics::CollisionWorld {
        let mut result = baseline.clone();
        for (id, object) in &self.objects {
            if self.active_in_hierarchy(id) != Some(true) {
                continue;
            }
            if let (Some(collider), Some(matrix)) = (
                object.get_component::<super::collision::Collider>(),
                self.world_matrix(id),
            ) {
                collider.append_to_world(matrix, &mut result);
            }
        }
        result
    }

    pub fn world_matrix(&self, id: GameObjectId) -> Option<Mat4> {
        let mut cursor = Some(id);
        let mut matrix = Mat4::IDENTITY;
        while let Some(at) = cursor {
            let object = self.get(at)?;
            matrix = object.transform.local_matrix() * matrix;
            cursor = object.parent;
        }
        Some(matrix)
    }

    /// Dispatch frame updates and lifecycle hooks according to effective activity.
    ///
    /// Native behaviour commands are applied after all objects have finished
    /// their callbacks, so callback iteration is not invalidated by deletion.
    pub fn tick(&mut self, delta_time: f32) {
        self.dispatch(delta_time, |behaviour, ctx| behaviour.update(ctx));
    }

    /// Dispatch one host-scheduled simulation step with the same lifecycle as `tick`.
    pub fn tick_fixed(&mut self, delta_time: f32) {
        self.dispatch(delta_time, |behaviour, ctx| behaviour.fixed_update(ctx));
    }

    fn dispatch(
        &mut self,
        delta_time: f32,
        callback: impl Fn(&mut dyn NativeBehaviour, &mut BehaviourContext<'_>),
    ) {
        let ids: Vec<_> = self.objects.keys().collect();
        let mut commands = Vec::new();
        for id in ids {
            let active = self.active_in_hierarchy(id).unwrap_or(false);
            let Some(object) = self.objects.get_mut(id) else {
                continue;
            };
            let (components, transform, behaviours) = (
                &mut object.components,
                &mut object.transform,
                &mut object.behaviours,
            );
            for slot in behaviours {
                let mut ctx = BehaviourContext::new(
                    id,
                    delta_time,
                    transform,
                    components,
                    &mut self.resources,
                    &mut commands,
                );
                if active && slot.enabled_self {
                    if !slot.started {
                        slot.started = true;
                        slot.behaviour.start(&mut ctx);
                    }
                    if !slot.enabled {
                        slot.enabled = true;
                        slot.behaviour.on_enable(&mut ctx);
                    }
                    callback(slot.behaviour.as_mut(), &mut ctx);
                } else if slot.enabled {
                    slot.enabled = false;
                    slot.behaviour.on_disable(&mut ctx);
                }
            }
        }
        self.apply_commands(commands);
    }

    fn apply_commands(&mut self, mut commands: Vec<ObjectCommand>) {
        let mut index = 0;
        while index < commands.len() {
            let command = commands[index];
            index += 1;
            match command {
                ObjectCommand::Destroy(id) => {
                    self.destroy_inner(id, &mut commands);
                }
                ObjectCommand::SetActive(id, active) => {
                    let _ = self.set_active(id, active);
                }
            }
        }
    }

    /// Recursively destroy one object and its children, invoking destruction hooks.
    /// Returns false if the generational key is already stale.
    pub fn destroy(&mut self, id: GameObjectId) -> bool {
        let mut commands = Vec::new();
        let removed = self.destroy_inner(id, &mut commands);
        self.apply_commands(commands);
        removed
    }

    fn destroy_inner(&mut self, id: GameObjectId, commands: &mut Vec<ObjectCommand>) -> bool {
        let Some(object) = self.get(id) else {
            return false;
        };
        let children = object.children.clone();
        for child in children {
            self.destroy_inner(child, commands);
        }
        let Some(mut object) = self.objects.remove(id) else {
            return false;
        };
        if let Some(parent) = object.parent
            && let Some(parent_object) = self.get_mut(parent)
        {
            parent_object.children.retain(|child| *child != id);
        }
        for slot in &mut object.behaviours {
            let mut ctx = BehaviourContext::new(
                id,
                0.0,
                &mut object.transform,
                &mut object.components,
                &mut self.resources,
                commands,
            );
            if slot.enabled {
                slot.behaviour.on_disable(&mut ctx);
            }
            slot.behaviour.on_destroy(&mut ctx);
        }
        true
    }

    pub fn clear(&mut self) {
        let ids: Vec<_> = self.objects.keys().collect();
        for id in ids {
            self.destroy(id);
        }
    }
}
