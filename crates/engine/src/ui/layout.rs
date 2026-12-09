//! Retained UI geometry, anchors and Roblox-style UDim2 layout.
use glam::Vec2;

/// Scale (fraction of parent) plus a logical-pixel offset.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UDim {
    pub scale: f32,
    pub offset: f32,
}
impl UDim {
    pub const fn new(scale: f32, offset: f32) -> Self {
        Self { scale, offset }
    }

    pub const fn pixels(value: f32) -> Self {
        Self::new(0.0, value)
    }

    pub const fn percent(value: f32) -> Self {
        Self::new(value, 0.0)
    }

    pub fn resolve(self, parent: f32) -> f32 {
        self.scale * parent + self.offset
    }
}

/// Position or dimensions specified as paired fractions and offsets.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UDim2 {
    pub x: UDim,
    pub y: UDim,
}
impl UDim2 {
    pub const fn new(xs: f32, xo: f32, ys: f32, yo: f32) -> Self {
        Self {
            x: UDim::new(xs, xo),
            y: UDim::new(ys, yo),
        }
    }

    pub const fn pixels(x: f32, y: f32) -> Self {
        Self::new(0.0, x, 0.0, y)
    }

    pub const fn scale(x: f32, y: f32) -> Self {
        Self::new(x, 0.0, y, 0.0)
    }

    pub fn resolve(self, parent: Vec2) -> Vec2 {
        Vec2::new(self.x.resolve(parent.x), self.y.resolve(parent.y))
    }
}

/// Layout bounds in the engine's logical canvas coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub pos: Vec2,
    pub size: Vec2,
}
impl Rect {
    pub fn contains(self, point: Vec2) -> bool {
        point.x >= self.pos.x
            && point.y >= self.pos.y
            && point.x <= self.pos.x + self.size.x
            && point.y <= self.pos.y + self.size.y
    }
}

/// Placement within an element's parent's content rectangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub position: UDim2,
    pub size: UDim2,
    pub anchor: Vec2,
    pub visible: bool,
    pub z_index: i32,
}
impl Default for Style {
    fn default() -> Self {
        Self {
            position: UDim2::default(),
            size: UDim2::scale(1.0, 1.0),
            anchor: Vec2::ZERO,
            visible: true,
            z_index: 0,
        }
    }
}
impl Style {
    pub fn at(position: UDim2, size: UDim2) -> Self {
        Self {
            position,
            size,
            ..Self::default()
        }
    }

    pub fn anchor(mut self, x: f32, y: f32) -> Self {
        self.anchor = Vec2::new(x, y);
        self
    }

    pub fn layer(mut self, z_index: i32) -> Self {
        self.z_index = z_index;
        self
    }
}

/// Ordered child layout, or absolute Roblox-style positioning.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Layout {
    #[default]
    Absolute,
    List {
        axis: Axis,
        gap: f32,
        padding: f32,
    },
    Grid {
        columns: usize,
        cell_size: UDim2,
        gap: f32,
        padding: f32,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
}
impl Style {
    pub fn resolve(self, parent: Rect) -> Rect {
        let size = self.size.resolve(parent.size).max(Vec2::ZERO);
        let position = parent.pos + self.position.resolve(parent.size) - size * self.anchor;
        Rect {
            pos: position,
            size,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn udim2_fraction_offset_and_anchor_resolve_with_parent() {
        let style = Style::at(UDim2::new(1.0, -20.0, 0.5, 5.0), UDim2::pixels(200.0, 60.0))
            .anchor(1.0, 0.5);
        let r = style.resolve(Rect {
            pos: Vec2::new(40.0, 30.0),
            size: Vec2::new(900.0, 600.0),
        });
        assert_eq!(r.pos, Vec2::new(720.0, 305.0));
        assert_eq!(r.size, Vec2::new(200.0, 60.0));
    }
}
