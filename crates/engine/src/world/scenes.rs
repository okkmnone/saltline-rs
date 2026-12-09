//! Named, replaceable and additive GameObject scene roots.
//!
//! A scene owns an ordinary GameObject subtree. The manager changes root
//! activation; components, native behaviours, prefabs, transforms and the
//! renderer continue to use ObjectWorld without an ECS or a second object table.

use slotmap::{SlotMap, new_key_type};
use thiserror::Error;

use super::objects::{GameObjectId, ObjectWorld};

new_key_type! {
    /// Generational handle to a registered scene root.
    pub struct SceneId;
}

/// Persistent roots stay loaded across screen changes; swappable roots are
/// mutually exclusive, matching a single active Unity-style gameplay scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SceneRole {
    Persistent,
    Swappable,
    /// An exclusive laboratory or independent level; persistent roots are
    /// suspended until a normal swappable scene is selected again.
    Isolated,
}

/// An invalid scene request never partially changes the active scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SceneError {
    #[error("scene root is missing or already destroyed")]
    MissingRoot,
    #[error("a scene root must not be parented under another object")]
    ParentedRoot,
    #[error("the object is already registered as a scene root")]
    AlreadyRegistered,
    #[error("the scene handle is unknown or unloaded")]
    UnknownScene,
    #[error("persistent scene roots cannot be swapped out")]
    NotSwappable,
}

struct SceneEntry {
    name: String,
    root: GameObjectId,
    role: SceneRole,
}

/// Loads named GameObject hierarchies, switches between scenes and destroys
/// their entire subtrees on unload. Prefab instances simply spawn as children
/// of a registered root; their ordinary Component lifecycle remains intact.
#[derive(Default)]
pub struct SceneManager {
    scenes: SlotMap<SceneId, SceneEntry>,
    current: Option<SceneId>,
}

impl SceneManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Create and register a scene root, activating persistent scenes immediately.
    ///
    /// # Panics
    /// Panics only if a freshly spawned scene root cannot be registered.
    pub fn create(
        &mut self,
        world: &mut ObjectWorld,
        name: impl Into<String>,
        role: SceneRole,
    ) -> SceneId {
        let name = name.into();
        let root = world.spawn(name.clone());
        self.register(world, root, name, role)
            .expect("new scene root must be valid")
    }

    /// Adopt an existing top-level GameObject tree without copying components.
    pub fn register(
        &mut self,
        world: &mut ObjectWorld,
        root: GameObjectId,
        name: impl Into<String>,
        role: SceneRole,
    ) -> Result<SceneId, SceneError> {
        let object = world.get(root).ok_or(SceneError::MissingRoot)?;
        if object.parent().is_some() {
            return Err(SceneError::ParentedRoot);
        }
        if self.scenes.values().any(|entry| entry.root == root) {
            return Err(SceneError::AlreadyRegistered);
        }
        let isolated = self
            .current
            .and_then(|id| self.scenes.get(id))
            .is_some_and(|entry| entry.role == SceneRole::Isolated);
        world
            .set_active(root, role == SceneRole::Persistent && !isolated)
            .map_err(|_| SceneError::MissingRoot)?;
        Ok(self.scenes.insert(SceneEntry {
            name: name.into(),
            root,
            role,
        }))
    }

    /// Activate exactly one swappable scene while retaining persistent roots.
    pub fn switch_to(&mut self, world: &mut ObjectWorld, scene: SceneId) -> Result<(), SceneError> {
        let entry = self.scenes.get(scene).ok_or(SceneError::UnknownScene)?;
        if entry.role == SceneRole::Persistent {
            return Err(SceneError::NotSwappable);
        }
        if self
            .scenes
            .values()
            .any(|entry| !world.contains(entry.root))
        {
            return Err(SceneError::MissingRoot);
        }
        let include_persistent = entry.role != SceneRole::Isolated;
        for (id, entry) in &self.scenes {
            world
                .set_active(
                    entry.root,
                    (include_persistent && entry.role == SceneRole::Persistent) || id == scene,
                )
                .map_err(|_| SceneError::MissingRoot)?;
        }
        self.current = Some(scene);
        Ok(())
    }

    pub fn active(&self) -> Option<SceneId> {
        self.current
    }

    pub fn root(&self, id: SceneId) -> Option<GameObjectId> {
        Some(self.scenes.get(id)?.root)
    }

    pub fn name(&self, id: SceneId) -> Option<&str> {
        Some(&self.scenes.get(id)?.name)
    }

    /// Unloading removes components and descendants using native destroy hooks.
    pub fn unload(&mut self, world: &mut ObjectWorld, id: SceneId) -> Result<(), SceneError> {
        let entry = self.scenes.remove(id).ok_or(SceneError::UnknownScene)?;
        world.destroy(entry.root);
        if self.current == Some(id) {
            self.current = None;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{
        objects::SceneGeometry,
        scene::{Color, Scene},
    };

    #[test]
    fn isolated_scene_suspends_persistent_roots_and_restores_them() {
        let mut world = ObjectWorld::new();
        let mut manager = SceneManager::new();
        let persistent = manager.create(&mut world, "environment", SceneRole::Persistent);
        let title = manager.create(&mut world, "title", SceneRole::Swappable);
        let isolated = manager.create(&mut world, "lab", SceneRole::Isolated);
        let root = manager.root(isolated).expect("isolated root");
        manager
            .switch_to(&mut world, isolated)
            .expect("switch to isolated");
        assert_eq!(world.active_in_hierarchy(root), Some(true));
        assert_eq!(
            world.active_in_hierarchy(manager.root(persistent).expect("persistent root")),
            Some(false)
        );
        manager.switch_to(&mut world, title).expect("restore title");
        assert_eq!(world.active_in_hierarchy(root), Some(false));
        assert_eq!(
            world.active_in_hierarchy(manager.root(persistent).expect("persistent root")),
            Some(true)
        );
        manager
            .unload(&mut world, isolated)
            .expect("unload isolated");
        assert!(!world.contains(root));
    }
    #[test]
    fn exclusive_switch_keeps_port_backdrop_but_hides_title_and_mission() {
        let mut world = ObjectWorld::new();
        let mut scenes = SceneManager::new();
        let port = scenes.create(&mut world, "Port Environment", SceneRole::Persistent);
        let title = scenes.create(&mut world, "Title Scene", SceneRole::Swappable);
        let gameplay = scenes.create(&mut world, "Game Scene", SceneRole::Swappable);
        let title_root = scenes.root(title).expect("scene fixture must be valid");
        let game_root = scenes.root(gameplay).expect("scene fixture must be valid");
        let player = world
            .spawn_child(game_root, "Player")
            .expect("scene fixture must be valid");
        let mut mesh = Scene::default();
        mesh.cuboid(glam::Vec3::ZERO, glam::Vec3::ONE, Color::rgb(1.0, 0.0, 0.0));
        world
            .get_mut(player)
            .expect("scene fixture must be valid")
            .add_component(SceneGeometry::new(mesh));

        assert!(
            world
                .active_in_hierarchy(scenes.root(port).expect("scene fixture must be valid"))
                .expect("scene fixture must be valid")
        );
        assert!(
            !world
                .active_in_hierarchy(player)
                .expect("scene fixture must be valid")
        );
        scenes
            .switch_to(&mut world, title)
            .expect("scene fixture must be valid");
        let mut drawn = Scene::default();
        world.render_into(&mut drawn);
        assert_eq!(drawn.instances.iter().map(Vec::len).sum::<usize>(), 0);
        scenes
            .switch_to(&mut world, gameplay)
            .expect("scene fixture must be valid");
        assert_eq!(scenes.active(), Some(gameplay));
        assert!(
            !world
                .active_in_hierarchy(title_root)
                .expect("scene fixture must be valid")
        );
        assert!(
            world
                .active_in_hierarchy(player)
                .expect("scene fixture must be valid")
        );
        world.render_into(&mut drawn);
        assert_eq!(drawn.instances.iter().map(Vec::len).sum::<usize>(), 1);
        scenes
            .switch_to(&mut world, title)
            .expect("scene fixture must be valid");
        assert!(
            !world
                .active_in_hierarchy(player)
                .expect("scene fixture must be valid")
        );
    }

    #[test]
    fn unloading_invalidates_ids_and_rejects_invalid_transitions() {
        let mut world = ObjectWorld::new();
        let mut scenes = SceneManager::new();
        let persistent = scenes.create(&mut world, "Lighting", SceneRole::Persistent);
        let game = scenes.create(&mut world, "Gameplay", SceneRole::Swappable);
        assert_eq!(
            scenes.switch_to(&mut world, persistent),
            Err(SceneError::NotSwappable)
        );
        let game_root = scenes.root(game).expect("scene fixture must be valid");
        let child = world
            .spawn_child(game_root, "Enemy")
            .expect("scene fixture must be valid");
        assert_eq!(
            scenes.register(&mut world, child, "Invalid", SceneRole::Swappable),
            Err(SceneError::ParentedRoot)
        );
        assert_eq!(
            scenes.register(&mut world, game_root, "Duplicate", SceneRole::Swappable),
            Err(SceneError::AlreadyRegistered)
        );
        scenes
            .switch_to(&mut world, game)
            .expect("scene fixture must be valid");
        scenes
            .unload(&mut world, game)
            .expect("scene fixture must be valid");
        assert!(!world.contains(child));
        assert_eq!(scenes.active(), None);
        assert_eq!(
            scenes.switch_to(&mut world, game),
            Err(SceneError::UnknownScene)
        );
        assert_eq!(
            scenes.unload(&mut world, game),
            Err(SceneError::UnknownScene)
        );
        assert!(
            world.contains(
                scenes
                    .root(persistent)
                    .expect("scene fixture must be valid")
            )
        );
    }
}
