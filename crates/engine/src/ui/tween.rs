//! Engine-owned Roblox-style TweenService for retained UI properties.
//! Timeline creation is explicit; only gameplay calls `advance(dt)`. Tweens
//! are deterministic, independent of FPS and never use wall-clock timers.
use super::{
    layout::{UDim, UDim2},
    tree::{Control, GuiTree, NodeId},
};

/// Source-aligned eased transitions, with no authored game timings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EasingStyle {
    Linear,
    Sine,
    Quad,
    Cubic,
    Back,
}
/// Tween easing direction, following TweenService-style semantics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EasingDirection {
    In,
    Out,
    InOut,
}

/// Transfer time and repetition policy. Repeat count is additional cycles.
#[derive(Clone, Copy, Debug)]
pub struct TweenInfo {
    pub duration: f32,
    pub delay: f32,
    pub repeat_count: u32,
    pub reverses: bool,
    pub style: EasingStyle,
    pub direction: EasingDirection,
}
impl TweenInfo {
    pub const fn new(duration: f32, style: EasingStyle, direction: EasingDirection) -> Self {
        Self {
            duration,
            delay: 0.0,
            repeat_count: 0,
            reverses: false,
            style,
            direction,
        }
    }

    pub const fn with_delay(mut self, delay: f32) -> Self {
        self.delay = delay;
        self
    }

    pub const fn repeat(mut self, repeat_count: u32, reverses: bool) -> Self {
        self.repeat_count = repeat_count;
        self.reverses = reverses;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TweenValue {
    Position(UDim2),
    Size(UDim2),
    Opacity(f32),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Property {
    Position,
    Size,
    Opacity,
}
impl TweenValue {
    const fn property(self) -> Property {
        match self {
            Self::Position(_) => Property::Position,
            Self::Size(_) => Property::Size,
            Self::Opacity(_) => Property::Opacity,
        }
    }

    fn from_node(tree: &GuiTree, id: NodeId, property: Property) -> Option<Self> {
        let node = tree.get_node(id);
        match property {
            Property::Position => Some(Self::Position(node.style.position)),
            Property::Size => Some(Self::Size(node.style.size)),
            Property::Opacity => match &node.control {
                Control::Frame(f) => Some(Self::Opacity(f.opacity)),
                Control::TextButton(b) => Some(Self::Opacity(b.frame.opacity)),
                Control::ImageLabel(i) => Some(Self::Opacity(i.opacity)),
                Control::Crosshair(crosshair) => Some(Self::Opacity(crosshair.opacity)),
                _ => None,
            },
        }
    }

    fn apply(self, tree: &mut GuiTree, id: NodeId) {
        match self {
            Self::Position(value) => tree.set_position(id, value),
            Self::Size(value) => tree.set_size(id, value),
            Self::Opacity(value) => {
                let node = tree.get_node_mut(id);
                match &mut node.control {
                    Control::Frame(frame) => frame.opacity = value.clamp(0.0, 1.0),
                    Control::TextButton(button) => {
                        button.frame.opacity = value.clamp(0.0, 1.0);
                    }
                    Control::ImageLabel(image) => image.opacity = value.clamp(0.0, 1.0),
                    Control::Crosshair(crosshair) => {
                        crosshair.opacity = value.clamp(0.0, 1.0);
                    }
                    _ => {}
                }
            }
        }
    }

    fn lerp(self, goal: Self, t: f32) -> Self {
        match (self, goal) {
            (Self::Position(a), Self::Position(b)) => Self::Position(lerp_udim2(a, b, t)),
            (Self::Size(a), Self::Size(b)) => Self::Size(lerp_udim2(a, b, t)),
            (Self::Opacity(a), Self::Opacity(b)) => Self::Opacity(a + (b - a) * t),
            _ => goal,
        }
    }
}
fn lerp_udim2(a: UDim2, b: UDim2, t: f32) -> UDim2 {
    fn dim(a: UDim, b: UDim, t: f32) -> UDim {
        UDim::new(
            a.scale + (b.scale - a.scale) * t,
            a.offset + (b.offset - a.offset) * t,
        )
    }
    UDim2 {
        x: dim(a.x, b.x, t),
        y: dim(a.y, b.y, t),
    }
}

/// Math is separate from the UI tree so another subsystem may reuse it.
pub fn easing(style: EasingStyle, direction: EasingDirection, time: f32) -> f32 {
    let t = time.clamp(0.0, 1.0);
    let curve = |x: f32| match style {
        EasingStyle::Linear => x,
        EasingStyle::Sine => 1.0 - (x * std::f32::consts::FRAC_PI_2).cos(),
        EasingStyle::Quad => x * x,
        EasingStyle::Cubic => x * x * x,
        EasingStyle::Back => x * x * (2.701_58 * x - 1.701_58),
    };
    match direction {
        EasingDirection::In => curve(t),
        EasingDirection::Out => 1.0 - curve(1.0 - t),
        EasingDirection::InOut => {
            if t < 0.5 {
                0.5 * curve(2.0 * t)
            } else {
                1.0 - 0.5 * curve(2.0 - 2.0 * t)
            }
        }
    }
}

struct Playing {
    node: NodeId,
    initial: TweenValue,
    target: TweenValue,
    info: TweenInfo,
    elapsed: f32,
}

/// A single manager replaces only tweens targeting the same node/property.
#[derive(Default)]
pub struct TweenService {
    active: Vec<Playing>,
}
impl TweenService {
    pub fn new() -> Self {
        Self::default()
    }

    /// Start a new deterministic tween. Returns false for invalid goals.
    pub fn play(
        &mut self,
        tree: &GuiTree,
        node: NodeId,
        target: TweenValue,
        info: TweenInfo,
    ) -> bool {
        if !(info.duration.is_finite()
            && info.duration > 0.0
            && info.delay.is_finite()
            && info.delay >= 0.0)
        {
            return false;
        }
        let Some(initial) = TweenValue::from_node(tree, node, target.property()) else {
            return false;
        };
        if let TweenValue::Opacity(value) = target
            && !value.is_finite()
        {
            return false;
        }
        self.active
            .retain(|item| item.node != node || item.target.property() != target.property());
        self.active.push(Playing {
            node,
            initial,
            target,
            info,
            elapsed: 0.0,
        });
        true
    }

    /// Cancel animation of one property without modifying its current value.
    pub fn cancel(&mut self, node: NodeId, property: TweenValue) {
        self.active
            .retain(|item| item.node != node || item.target.property() != property.property());
    }

    pub fn is_playing(&self) -> bool {
        !self.active.is_empty()
    }

    pub fn advance(&mut self, tree: &mut GuiTree, dt: f32) {
        if !dt.is_finite() || dt < 0.0 {
            return;
        }
        self.active.retain_mut(|entry| {
            entry.elapsed += dt;
            let time = (entry.elapsed - entry.info.delay).max(0.0);
            if entry.elapsed < entry.info.delay {
                return true;
            }
            let cycle_len = entry.info.duration * if entry.info.reverses { 2.0 } else { 1.0 };
            let total_len = cycle_len * (entry.info.repeat_count as f32 + 1.0);
            let completed = time >= total_len - (entry.info.duration * 1.0e-5);
            let position = if completed {
                cycle_len
            } else {
                time.rem_euclid(cycle_len)
            };
            let backwards = entry.info.reverses && position > entry.info.duration;
            let fraction = if backwards {
                (cycle_len - position) / entry.info.duration
            } else {
                (position / entry.info.duration).min(1.0)
            };
            let eased = easing(entry.info.style, entry.info.direction, fraction);
            entry
                .initial
                .lerp(entry.target, eased)
                .apply(tree, entry.node);
            !completed
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ui::{
            layout::Style,
            tree::{Frame, GuiNode},
        },
        world::scene::Color,
    };

    #[test]
    fn tween_service_matches_eased_time_and_is_frame_rate_independent() {
        let build = || {
            let mut tree = GuiTree::new();
            let root = tree.add_root(GuiNode::new("gui", Control::ScreenGui, Style::default()));
            let id = tree.add_child(
                root,
                GuiNode::new(
                    "button",
                    Control::Frame(Frame::new(Color::rgb(1.0, 0.0, 0.0), 0.0)),
                    Style::default(),
                ),
            );
            (tree, id)
        };
        let info = TweenInfo::new(1.0, EasingStyle::Sine, EasingDirection::InOut);
        let (mut a, id) = build();
        let (mut b, id_b) = build();
        let mut ta = TweenService::new();
        let mut tb = TweenService::new();
        assert!(ta.play(&a, id, TweenValue::Opacity(1.0), info));
        assert!(tb.play(&b, id_b, TweenValue::Opacity(1.0), info));
        for _ in 0..60 {
            ta.advance(&mut a, 1.0 / 60.0);
        }
        tb.advance(&mut b, 1.0);
        assert_eq!(
            a.get_node(id).style.position,
            b.get_node(id_b).style.position
        );
        let alpha = |tree: &GuiTree, id| match &tree.get_node(id).control {
            Control::Frame(f) => f.opacity,
            _ => 0.0,
        };
        assert!((alpha(&a, id) - alpha(&b, id_b)).abs() < 0.0001);
        assert!(!ta.is_playing());
    }

    #[test]
    fn reversing_and_conflicting_properties_use_current_values() {
        let mut tree = GuiTree::new();
        let root = tree.add_root(GuiNode::new("gui", Control::ScreenGui, Style::default()));
        let id = tree.add_child(
            root,
            GuiNode::new(
                "panel",
                Control::Frame(Frame::new(Color::rgb(0.0, 0.0, 0.0), 0.0)),
                Style::default(),
            ),
        );
        let mut svc = TweenService::new();
        let info = TweenInfo::new(0.5, EasingStyle::Quad, EasingDirection::Out).repeat(1, true);
        assert!(svc.play(&tree, id, TweenValue::Opacity(1.0), info));
        svc.advance(&mut tree, 0.5);
        svc.advance(&mut tree, 0.5);
        if let Control::Frame(frame) = &tree.get_node(id).control {
            assert!(frame.opacity < 0.01);
        }
        svc.advance(&mut tree, 1.0);
        assert!(!svc.is_playing());
        assert!(!svc.play(&tree, id, TweenValue::Opacity(f32::NAN), info));
    }
}
