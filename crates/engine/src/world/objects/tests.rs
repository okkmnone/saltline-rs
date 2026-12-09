//! Object-model contract tests: identity, hierarchy, lifecycle and render composition.
use std::{cell::RefCell, rc::Rc};

use glam::{Mat4, Vec3};

use super::{
    BehaviourContext, HierarchyError, NativeBehaviour, ObjectWorld, SceneGeometry, Transform,
};
use crate::world::scene::{Color, Scene};

#[derive(Default)]
struct Counter(u32);

struct Probe {
    events: Rc<RefCell<Vec<&'static str>>>,
}
impl NativeBehaviour for Probe {
    fn start(&mut self, ctx: &mut BehaviourContext<'_>) {
        self.events.borrow_mut().push("start");
        ctx.get_component_mut::<Counter>()
            .expect("counter component")
            .0 += 1;
    }

    fn on_enable(&mut self, _ctx: &mut BehaviourContext<'_>) {
        self.events.borrow_mut().push("enable");
    }

    fn update(&mut self, ctx: &mut BehaviourContext<'_>) {
        self.events.borrow_mut().push("update");
        ctx.get_component_mut::<Counter>()
            .expect("counter component")
            .0 += 1;
        ctx.translate(Vec3::X * ctx.delta_time());
    }

    fn fixed_update(&mut self, ctx: &mut BehaviourContext<'_>) {
        self.events.borrow_mut().push("fixed_update");
        ctx.translate(Vec3::Y * ctx.delta_time());
    }

    fn on_disable(&mut self, _ctx: &mut BehaviourContext<'_>) {
        self.events.borrow_mut().push("disable");
    }

    fn on_destroy(&mut self, _ctx: &mut BehaviourContext<'_>) {
        self.events.borrow_mut().push("destroy");
    }
}
#[test]
fn native_behaviours_start_once_and_follow_parent_activation() {
    let events = Rc::new(RefCell::new(Vec::new()));
    let mut world = ObjectWorld::new();
    let parent = world.spawn("parent");
    let id = world.spawn_child(parent, "child").expect("valid parent");
    {
        let object = world.get_mut(id).expect("child object");
        object.add_component(Counter::default());
        object.add_behaviour(Probe {
            events: Rc::clone(&events),
        });
    }
    world.tick(0.5);
    world.tick_fixed(0.25);
    world.tick(0.5);
    assert_eq!(
        world
            .get_component::<Counter>(id)
            .expect("data component")
            .0,
        3
    );
    assert_eq!(
        world.get(id).expect("child").transform.position,
        Vec3::new(1.0, 0.25, 0.0)
    );
    world.set_active(parent, false).expect("valid parent");
    world.tick_fixed(0.25);
    assert_eq!(world.get_component::<Counter>(id).expect("counter").0, 3);
    world.set_active(parent, true).expect("valid parent");
    world.tick(0.5);
    assert!(world.destroy(parent));
    assert_eq!(
        &*events.borrow(),
        &[
            "start",
            "enable",
            "update",
            "fixed_update",
            "update",
            "disable",
            "enable",
            "update",
            "disable",
            "destroy"
        ]
    );
    assert!(!world.contains(id));
    assert!(!world.destroy(id));
}
#[test]
fn generational_ids_do_not_alias_and_hierarchy_prevents_cycles() {
    let mut world = ObjectWorld::new();
    let parent = world.spawn("parent");
    let child = world.spawn_child(parent, "child").expect("parent exists");
    assert_eq!(
        world.set_parent(parent, Some(child)),
        Err(HierarchyError::Cycle)
    );
    assert_eq!(
        world.set_parent(parent, Some(parent)),
        Err(HierarchyError::Cycle)
    );
    assert_eq!(world.get(child).expect("child").parent(), Some(parent));
    assert_eq!(world.get(parent).expect("parent").children(), &[child]);
    assert!(world.destroy(child));
    let replacement = world.spawn("replacement");
    assert_ne!(child, replacement);
    assert!(!world.contains(child));
    assert_eq!(
        world.set_parent(parent, Some(child)),
        Err(HierarchyError::MissingObject)
    );
    assert!(world.get(parent).expect("parent").children().is_empty());
}
#[test]
fn transform_chain_and_geometry_instances_are_composed() {
    let mut world = ObjectWorld::new();
    let p = world.spawn("example root");
    let c = world.spawn_child(p, "warehouse").expect("parent exists");
    world.get_mut(p).expect("parent").transform = Transform::at(Vec3::new(4.0, 0.0, 0.0));
    world.get_mut(c).expect("child").transform = Transform::at(Vec3::new(2.0, 0.0, 0.0));
    let mut geo = Scene::default();
    geo.cuboid(Vec3::ZERO, Vec3::ONE, Color::hex(0xffffff));
    world
        .get_mut(c)
        .expect("child")
        .add_component(SceneGeometry::new(geo));
    let world_matrix = world.world_matrix(c).expect("world transform");
    assert_eq!(
        world_matrix,
        Mat4::from_translation(Vec3::new(6.0, 0.0, 0.0))
    );
    let mut scene = Scene::default();
    world.render_into(&mut scene);
    assert_eq!(scene.count(), 1);
    let model = Mat4::from_cols_array_2d(&scene.instances[0][0].model);
    assert_eq!(model.w_axis.truncate(), Vec3::new(6.0, 0.0, 0.0));
    world.set_active(p, false).expect("parent exists");
    scene.clear();
    world.render_into(&mut scene);
    assert_eq!(scene.count(), 0);
}
struct KillOnUpdate;
impl NativeBehaviour for KillOnUpdate {
    fn update(&mut self, ctx: &mut BehaviourContext<'_>) {
        ctx.destroy_self();
    }
}
#[test]
fn deferred_destruction_does_not_invalidate_world_tick() {
    let mut world = ObjectWorld::new();
    for i in 0..5 {
        let id = world.spawn(format!("object_{i}"));
        world
            .get_mut(id)
            .expect("new object")
            .add_behaviour(KillOnUpdate);
    }
    world.tick(1.0 / 60.0);
    assert_eq!(world.count(), 0);
    world.tick(1.0 / 60.0);
}

#[test]
fn components_are_individually_replaceable_and_detachable() {
    let mut world = ObjectWorld::new();
    let id = world.spawn("Mutable Prop");
    let object = world.get_mut(id).expect("created object");
    assert_eq!(object.add_component(Counter(4)).0, 4);
    assert_eq!(object.add_component(Counter(9)).0, 9);
    assert_eq!(object.get_component::<Counter>().expect("counter").0, 9);
    assert_eq!(object.remove_component::<Counter>().expect("removed").0, 9);
    assert!(object.get_component::<Counter>().is_none());
    assert!(world.find_by_name("Mutable Prop") == Some(id));
    assert!(world.find_by_name("not found").is_none());
}

#[derive(Default)]
struct SharedCounter {
    seen: u32,
}
struct ResourceProbe;
impl NativeBehaviour for ResourceProbe {
    fn update(&mut self, ctx: &mut BehaviourContext<'_>) {
        let shared = ctx
            .get_resource_mut::<SharedCounter>()
            .expect("shared resource");
        shared.seen += 1;
        if shared.seen == 2 {
            ctx.set_active(ctx.owner(), false);
        }
    }
}
#[test]
fn behaviour_can_access_typed_scene_resources_and_disable_itself() {
    let mut world = ObjectWorld::new();
    world.insert_resource(SharedCounter::default());
    let id = world.spawn("Director");
    world
        .get_mut(id)
        .expect("created object")
        .add_behaviour(ResourceProbe);
    world.tick(1.0 / 60.0);
    world.tick(1.0 / 60.0);
    assert_eq!(
        world.get_resource::<SharedCounter>().expect("shared").seen,
        2
    );
    assert_eq!(world.active_in_hierarchy(id), Some(false));
    world.tick(1.0 / 60.0);
    assert_eq!(
        world.get_resource::<SharedCounter>().expect("shared").seen,
        2
    );
    world.set_active(id, true).expect("valid id");
    world
        .get_mut(id)
        .expect("director")
        .set_behaviour_enabled::<ResourceProbe>(false);
    world.tick(1.0 / 60.0);
    assert_eq!(
        world.get_resource::<SharedCounter>().expect("shared").seen,
        2
    );
    world
        .get_mut(id)
        .expect("director")
        .set_behaviour_enabled::<ResourceProbe>(true);
    world.tick(1.0 / 60.0);
    assert_eq!(
        world.get_resource::<SharedCounter>().expect("shared").seen,
        3
    );
}

struct DestroySibling {
    other: super::GameObjectId,
}
impl NativeBehaviour for DestroySibling {
    fn on_destroy(&mut self, ctx: &mut BehaviourContext<'_>) {
        ctx.destroy(self.other);
    }
}
#[test]
fn destruction_commands_from_callbacks_are_not_lost() {
    let mut world = ObjectWorld::new();
    let a = world.spawn("A");
    let b = world.spawn("B");
    world
        .get_mut(a)
        .expect("A")
        .add_behaviour(DestroySibling { other: b });
    assert!(world.destroy(a));
    assert_eq!(world.count(), 0);
}
