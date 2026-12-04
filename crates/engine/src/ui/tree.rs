//! Retained, layered GUI tree with screen, world-surface and billboard roots.
use super::layout::{Axis, Layout, Rect, Style, UDim2};
use crate::{
    assets::localization::Localization,
    presentation::ui::{TextAlign, Ui},
    world::scene::{Camera, Color},
};
use glam::{Vec2, Vec3};

/// Stable identifier into the retained tree.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct NodeId(pub usize);

/// Text may be a literal value, or resolved from the active localization.
#[derive(Clone, Debug)]
pub enum Content {
    Literal(String),
    Key(&'static str),
}
impl Content {
    fn resolve<'a>(&'a self, localization: &'a Localization) -> &'a str {
        match self {
            Self::Literal(value) => value,
            Self::Key(key) => localization.text(key),
        }
    }
}

/// A reusable localized text element with explicit alignment and color.
#[derive(Clone, Debug)]
pub struct TextLabel {
    pub text: Content,
    pub color: Color,
    pub font_size: f32,
    pub align: TextAlign,
}
impl TextLabel {
    pub fn literal(text: impl Into<String>, color: Color, size: f32) -> Self {
        Self {
            text: Content::Literal(text.into()),
            color,
            font_size: size,
            align: TextAlign::Left,
        }
    }
    pub fn localized(key: &'static str, color: Color, size: f32) -> Self {
        Self {
            text: Content::Key(key),
            color,
            font_size: size,
            align: TextAlign::Left,
        }
    }
    pub fn aligned(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }
}

/// Color panel with an optional border, useful as a Roblox Frame.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub color: Color,
    pub opacity: f32,
    pub border: Option<(Color, f32)>,
}
impl Frame {
    pub const fn new(color: Color, opacity: f32) -> Self {
        Self {
            color,
            opacity,
            border: None,
        }
    }
}
/// An interactive label with a panel background.
#[derive(Clone, Debug)]
pub struct TextButton {
    pub label: TextLabel,
    pub frame: Frame,
}
/// Solid-color image placeholder/control; a texture may be added in a future atlas.
#[derive(Clone, Copy, Debug)]
pub struct ImageLabel {
    pub tint: Color,
    pub opacity: f32,
}
/// Engine-rendered progress bar for objectives and health.
#[derive(Clone, Copy, Debug)]
pub struct ProgressBar {
    pub value: f32,
    pub fill: Color,
    pub track: Color,
}
/// Engine-rendered segmented ammunition/count bar.
#[derive(Clone, Copy, Debug)]
pub struct Segments {
    pub total: u32,
    pub filled: u32,
    pub fill: Color,
    pub empty: Color,
}
/// Engine-rendered view center targeting reticle.
#[derive(Clone, Copy, Debug)]
pub struct Crosshair {
    pub gap: f32,
    pub color: Color,
    pub opacity: f32,
}
/// Engine-rendered scrolling heading ruler.
#[derive(Clone, Copy, Debug)]
pub struct Compass {
    pub heading: i32,
    pub color: Color,
    pub accent: Color,
}

/// Supported retained-mode controls and placement roots.
#[derive(Clone, Debug)]
pub enum Control {
    ScreenGui,
    SurfaceGui {
        origin: Vec3,
        normal: Vec3,
        world_size: Vec2,
    },
    BillboardGui {
        world_position: Vec3,
        max_distance: f32,
    },
    Frame(Frame),
    TextLabel(TextLabel),
    TextButton(TextButton),
    ImageLabel(ImageLabel),
    ProgressBar(ProgressBar),
    Segments(Segments),
    Crosshair(Crosshair),
    Compass(Compass),
}
impl Control {
    fn is_root(&self) -> bool {
        matches!(
            self,
            Self::ScreenGui | Self::BillboardGui { .. } | Self::SurfaceGui { .. }
        )
    }
}

/// A persistent UI element; children keep their identity across game frames.
pub struct GuiNode {
    pub name: String,
    pub control: Control,
    pub style: Style,
    pub layout: Layout,
    pub children: Vec<NodeId>,
}
impl GuiNode {
    pub fn new(name: impl Into<String>, control: Control, style: Style) -> Self {
        Self {
            name: name.into(),
            control,
            style,
            layout: Layout::Absolute,
            children: Vec::new(),
        }
    }
    pub fn layout(mut self, layout: Layout) -> Self {
        self.layout = layout;
        self
    }
}

/// Retained widget tree that submits low-level rectangles and text to the GPU UI.
#[derive(Default)]
pub struct GuiTree {
    nodes: Vec<GuiNode>,
    roots: Vec<NodeId>,
    click_regions: Vec<(NodeId, Rect, i32)>,
    last_scale: f32,
}
impl GuiTree {
    pub fn new() -> Self {
        Self::default()
    }
    /// # Panics
    /// Panics if the supplied node is not a GUI placement root.
    pub fn add_root(&mut self, node: GuiNode) -> NodeId {
        assert!(
            node.control.is_root(),
            "GUI root must be ScreenGui/SurfaceGui/BillboardGui"
        );
        let id = NodeId(self.nodes.len());
        self.nodes.push(node);
        self.roots.push(id);
        id
    }
    /// # Panics
    /// Panics for an invalid parent or a nested placement root.
    pub fn add_child(&mut self, parent: NodeId, node: GuiNode) -> NodeId {
        assert!(parent.0 < self.nodes.len(), "GUI parent must exist");
        assert!(
            !node.control.is_root(),
            "GUI placement roots cannot be nested"
        );
        let id = NodeId(self.nodes.len());
        self.nodes.push(node);
        self.nodes[parent.0].children.push(id);
        id
    }
    /// Retrieve a retained GUI node by its stable identifier.
    pub fn get_node(&self, id: NodeId) -> &GuiNode {
        &self.nodes[id.0]
    }
    /// Retrieve a mutable retained GUI node by its stable identifier.
    pub fn get_node_mut(&mut self, id: NodeId) -> &mut GuiNode {
        &mut self.nodes[id.0]
    }
    pub fn set_visible(&mut self, id: NodeId, visible: bool) {
        self.get_node_mut(id).style.visible = visible;
    }
    /// # Panics
    /// Panics if this ID does not refer to a text control.
    pub fn set_text(&mut self, id: NodeId, value: impl Into<String>) {
        match &mut self.get_node_mut(id).control {
            Control::TextLabel(label) => label.text = Content::Literal(value.into()),
            Control::TextButton(button) => button.label.text = Content::Literal(value.into()),
            _ => panic!("set_text requires a TextLabel or TextButton"),
        }
    }
    /// # Panics
    /// Panics if this ID does not refer to a text control.
    pub fn set_text_color(&mut self, id: NodeId, color: Color) {
        match &mut self.get_node_mut(id).control {
            Control::TextLabel(label) => label.color = color,
            Control::TextButton(button) => button.label.color = color,
            _ => panic!("set_text_color requires a text control"),
        }
    }
    pub fn set_progress(&mut self, id: NodeId, value: f32) {
        if let Control::ProgressBar(bar) = &mut self.get_node_mut(id).control {
            bar.value = if value.is_finite() {
                value.clamp(0.0, 1.0)
            } else {
                0.0
            };
        }
    }
    pub fn set_frame(&mut self, id: NodeId, color: Color, opacity: f32) {
        if let Control::Frame(frame) = &mut self.get_node_mut(id).control {
            frame.color = color;
            frame.opacity = opacity.clamp(0.0, 1.0);
        }
    }
    pub fn set_segments(&mut self, id: NodeId, filled: u32) {
        if let Control::Segments(segments) = &mut self.get_node_mut(id).control {
            segments.filled = filled.min(segments.total);
        }
    }
    pub fn set_compass(&mut self, id: NodeId, heading: i32) {
        if let Control::Compass(compass) = &mut self.get_node_mut(id).control {
            compass.heading = heading.rem_euclid(360);
        }
    }
    pub fn set_crosshair_gap(&mut self, id: NodeId, gap: f32) {
        if let Control::Crosshair(crosshair) = &mut self.get_node_mut(id).control {
            crosshair.gap = gap.clamp(1.0, 80.0);
        }
    }
    pub fn set_world_position(&mut self, id: NodeId, position: Vec3) {
        if let Control::BillboardGui { world_position, .. } = &mut self.get_node_mut(id).control {
            *world_position = position;
        }
    }
    pub fn set_position(&mut self, id: NodeId, position: UDim2) {
        self.get_node_mut(id).style.position = position;
    }
    pub fn set_size(&mut self, id: NodeId, size: UDim2) {
        self.get_node_mut(id).style.size = size;
    }

    /// Physical pixels per retained logical pixel. Honors Windows per-monitor
    /// DPI and grows at resolutions above the reference 1280x720 target.
    pub fn scale_for(width: f32, height: f32, dpi: f32) -> f32 {
        let dpi = if dpi.is_finite() {
            dpi.clamp(0.5, 4.0)
        } else {
            1.0
        };
        let resolution = (width / (1280.0 * dpi))
            .min(height / (720.0 * dpi))
            .clamp(0.0, 3.0);
        dpi * resolution.max(1.0)
    }

    pub fn render(&mut self, ui: &mut Ui, localization: &Localization, camera: Camera) {
        self.click_regions.clear();
        let scale = Self::scale_for(ui.width, ui.height, ui.dpi_scale());
        self.last_scale = scale;
        let canvas = Rect {
            pos: Vec2::ZERO,
            size: Vec2::new(ui.width / scale, ui.height / scale),
        };
        let roots = self.roots.clone();
        for id in roots {
            if !self.nodes[id.0].style.visible {
                continue;
            }
            let rect = match &self.nodes[id.0].control {
                Control::ScreenGui => canvas,
                Control::BillboardGui {
                    world_position,
                    max_distance,
                } => {
                    if camera.eye.distance(*world_position) > *max_distance {
                        continue;
                    }
                    let Some((x, y)) = camera.project(*world_position, ui.width, ui.height) else {
                        continue;
                    };
                    let mut rect = self.nodes[id.0].style.resolve(canvas);
                    rect.pos = Vec2::new(x, y) / scale
                        + self.nodes[id.0].style.position.resolve(canvas.size)
                        - rect.size * self.nodes[id.0].style.anchor;
                    rect
                }
                Control::SurfaceGui {
                    origin,
                    normal,
                    world_size,
                } => {
                    let Some((x, y)) = camera.project(*origin, ui.width, ui.height) else {
                        continue;
                    };
                    let right = normal.cross(Vec3::Y).normalize_or_zero();
                    let up = if right.length_squared() > 0.0 {
                        right.cross(*normal).normalize_or_zero()
                    } else {
                        Vec3::Y
                    };
                    let dx = camera
                        .project(*origin + right * world_size.x, ui.width, ui.height)
                        .map_or(80.0, |(u, _)| (u - x).abs());
                    let dy = camera
                        .project(*origin + up * world_size.y, ui.width, ui.height)
                        .map_or(40.0, |(_, v)| (v - y).abs());
                    Rect {
                        pos: Vec2::new(x - dx * 0.5, y - dy * 0.5) / scale,
                        size: Vec2::new(dx.max(1.0), dy.max(1.0)) / scale,
                    }
                }
                _ => continue,
            };
            self.draw_children(id, rect, scale, ui, localization, 0);
        }
    }
    fn draw_children(
        &mut self,
        parent: NodeId,
        rect: Rect,
        scale: f32,
        ui: &mut Ui,
        localization: &Localization,
        depth: usize,
    ) {
        if depth > 64 {
            return;
        }
        let mut children = self.nodes[parent.0].children.clone();
        children.sort_by_key(|id| self.nodes[id.0].style.z_index);
        let layout = self.nodes[parent.0].layout;
        let mut cursor = match layout {
            Layout::List { padding, .. } | Layout::Grid { padding, .. } => padding,
            Layout::Absolute => 0.0,
        };
        let mut grid_index = 0;
        for child in children {
            let node = &self.nodes[child.0];
            if !node.style.visible {
                continue;
            }
            let mut bounds = node.style.resolve(rect);
            if let Layout::List { axis, gap, padding } = layout {
                let content = rect.size - Vec2::splat(2.0 * padding);
                bounds.size = node.style.size.resolve(content).max(Vec2::ZERO);
                bounds.pos = match axis {
                    Axis::Horizontal => rect.pos + Vec2::new(cursor, padding),
                    Axis::Vertical => rect.pos + Vec2::new(padding, cursor),
                };
                cursor += match axis {
                    Axis::Horizontal => bounds.size.x + gap,
                    Axis::Vertical => bounds.size.y + gap,
                };
            } else if let Layout::Grid {
                columns,
                cell_size,
                gap,
                padding,
            } = layout
            {
                let cols = columns.max(1);
                let col = grid_index % cols;
                let row = grid_index / cols;
                let content = (rect.size - Vec2::splat(padding * 2.0)).max(Vec2::ZERO);
                bounds.size = cell_size.resolve(content).max(Vec2::ZERO);
                bounds.pos = rect.pos
                    + Vec2::new(
                        padding + col as f32 * (bounds.size.x + gap),
                        padding + row as f32 * (bounds.size.y + gap),
                    );
                grid_index += 1;
            }
            self.draw_node(child, bounds, scale, ui, localization);
            self.draw_children(child, bounds, scale, ui, localization, depth + 1);
        }
    }
    #[allow(clippy::too_many_lines)]
    fn draw_node(&mut self, id: NodeId, rect: Rect, scale: f32, ui: &mut Ui, loc: &Localization) {
        let logical = |p: Vec2| p * scale;
        let bounds = Rect {
            pos: logical(rect.pos),
            size: logical(rect.size),
        };
        let draw_frame = |ui: &mut Ui, frame: Frame| {
            ui.rect(
                bounds.pos.x,
                bounds.pos.y,
                bounds.size.x,
                bounds.size.y,
                frame.color,
                frame.opacity,
            );
            if let Some((color, opacity)) = frame.border {
                ui.outline(
                    bounds.pos.x,
                    bounds.pos.y,
                    bounds.size.x,
                    bounds.size.y,
                    color,
                    opacity,
                );
            }
        };
        match &self.nodes[id.0].control {
            Control::Frame(frame) => draw_frame(ui, *frame),
            Control::TextLabel(label) => draw_text(ui, label, rect, scale, loc),
            Control::TextButton(button) => {
                draw_frame(ui, button.frame);
                // Native button text should be centered along both axes,
                // matching the reference HTML .btn line-height/padding.
                // Free-standing TextLabel nodes retain top alignment.
                let font_height = (button.label.font_size * 8.0 * scale).clamp(8.0, 208.0);
                let inset = ((rect.size.y * scale - font_height) * 0.5).max(0.0);
                let inset = inset / scale;
                draw_text(
                    ui,
                    &button.label,
                    Rect {
                        pos: rect.pos + Vec2::Y * inset,
                        size: rect.size,
                    },
                    scale,
                    loc,
                );
                self.click_regions
                    .push((id, rect, self.nodes[id.0].style.z_index));
            }
            Control::ImageLabel(image) => {
                ui.rect(
                    bounds.pos.x,
                    bounds.pos.y,
                    bounds.size.x,
                    bounds.size.y,
                    image.tint,
                    image.opacity,
                );
            }
            Control::ProgressBar(bar) => {
                ui.rect(
                    bounds.pos.x,
                    bounds.pos.y,
                    bounds.size.x,
                    bounds.size.y,
                    bar.track,
                    0.35,
                );
                ui.rect(
                    bounds.pos.x,
                    bounds.pos.y,
                    bounds.size.x * bar.value.clamp(0.0, 1.0),
                    bounds.size.y,
                    bar.fill,
                    1.0,
                );
            }
            Control::Segments(segments) => {
                let n = segments.total.min(80);
                if n > 0 {
                    let pitch = bounds.size.x / n as f32;
                    for i in 0..n {
                        let filled = i < segments.filled;
                        ui.rect(
                            bounds.pos.x + i as f32 * pitch,
                            bounds.pos.y,
                            pitch * 0.63,
                            bounds.size.y,
                            if filled {
                                segments.fill
                            } else {
                                segments.empty
                            },
                            if filled { 0.9 } else { 0.25 },
                        );
                    }
                }
            }
            Control::Crosshair(crosshair) => {
                let gap = crosshair.gap * scale;
                let x = bounds.pos.x + bounds.size.x * 0.5;
                let y = bounds.pos.y + bounds.size.y * 0.5;
                let bar = 9.0 * scale;
                let weight = 2.0 * scale;
                for (rx, ry, rw, rh) in [
                    (x - weight * 0.5, y - gap - bar, weight, bar),
                    (x - weight * 0.5, y + gap, weight, bar),
                    (x - gap - bar, y - weight * 0.5, bar, weight),
                    (x + gap, y - weight * 0.5, bar, weight),
                    (x - weight * 0.5, y - weight * 0.5, weight, weight),
                ] {
                    ui.rect(
                        rx,
                        ry,
                        rw,
                        rh,
                        crosshair.color,
                        crosshair.opacity.clamp(0.0, 1.0) * 0.92,
                    );
                }
            }
            Control::Compass(compass) => {
                let x = bounds.pos.x + bounds.size.x * 0.5;
                for offset in -45..=45 {
                    let bearing = (compass.heading + offset).rem_euclid(360);
                    if bearing % 5 != 0 {
                        continue;
                    }
                    let cx = x + offset as f32 * bounds.size.x / 90.0;
                    let major = bearing % 15 == 0;
                    ui.rect(
                        cx,
                        bounds.pos.y + 15.0 * scale,
                        scale,
                        if major { 5.0 * scale } else { 3.0 * scale },
                        compass.color,
                        0.7,
                    );
                    if major {
                        let label = match bearing {
                            0 => "N".into(),
                            45 => "NE".into(),
                            90 => "E".into(),
                            135 => "SE".into(),
                            180 => "S".into(),
                            225 => "SW".into(),
                            270 => "W".into(),
                            315 => "NW".into(),
                            _ => format!("{bearing:03}"),
                        };
                        ui.text_commands.push(crate::presentation::ui::TextCommand {
                            text: label,
                            x: cx,
                            y: bounds.pos.y,
                            scale: scale * 1.1,
                            color: compass.color,
                            align: TextAlign::Center,
                        });
                    }
                }
                ui.text_commands.push(crate::presentation::ui::TextCommand {
                    text: format!("{:03}", compass.heading),
                    x: bounds.pos.x + bounds.size.x + 26.0 * scale,
                    y: bounds.pos.y + 4.0 * scale,
                    scale: scale * 1.1,
                    color: compass.color,
                    align: TextAlign::Left,
                });
                ui.rect(
                    x - scale,
                    bounds.pos.y + 11.0 * scale,
                    scale,
                    10.0 * scale,
                    compass.accent,
                    1.0,
                );
            }
            Control::ScreenGui | Control::BillboardGui { .. } | Control::SurfaceGui { .. } => {}
        }
    }
    /// Returns the topmost clickable TextButton at the provided physical pixel coordinate.
    pub fn hit_test(&self, physical_point: Vec2) -> Option<NodeId> {
        let point = physical_point / self.last_scale.max(0.001);
        self.click_regions
            .iter()
            .rev()
            .filter(|(_, bounds, _)| bounds.contains(point))
            .max_by_key(|(_, _, z)| *z)
            .map(|(id, _, _)| *id)
    }
    pub fn len(&self) -> usize {
        self.nodes.len()
    }
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }
}
fn draw_text(ui: &mut Ui, label: &TextLabel, rect: Rect, scale: f32, loc: &Localization) {
    let x = match label.align {
        TextAlign::Left => rect.pos.x,
        TextAlign::Center => rect.pos.x + rect.size.x * 0.5,
        TextAlign::Right => rect.pos.x + rect.size.x,
    } * scale;
    let y = rect.pos.y * scale;
    let text = label.text.resolve(loc);
    match label.align {
        TextAlign::Left => ui.text(text, x, y, label.font_size * scale, label.color),
        TextAlign::Center => ui.text_commands.push(crate::presentation::ui::TextCommand {
            text: text.to_owned(),
            x,
            y,
            scale: label.font_size * scale,
            color: label.color,
            align: TextAlign::Center,
        }),
        TextAlign::Right => ui.right(text, x, y, label.font_size * scale, label.color),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::localization::Lang;
    fn localization() -> Localization {
        Localization::from_sources(r#"{"demo.title":"Hello UI"}"#)
            .expect("generic UI test translations")
    }
    fn camera() -> Camera {
        Camera {
            eye: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: 74.0,
        }
    }
    #[test]
    fn screen_layout_scales_with_dpi_and_localizes_text() {
        let mut tree = GuiTree::new();
        let root = tree.add_root(GuiNode::new("screen", Control::ScreenGui, Style::default()));
        let node = tree.add_child(
            root,
            GuiNode::new(
                "localized",
                Control::TextLabel(TextLabel::localized(
                    "demo.title",
                    Color::hex(0xffffff),
                    2.0,
                )),
                Style::at(
                    UDim2::new(1.0, -20.0, 0.0, 20.0),
                    UDim2::pixels(180.0, 30.0),
                )
                .anchor(1.0, 0.0),
            ),
        );
        let mut ui = Ui::new(1280, 720);
        tree.render(&mut ui, &localization(), camera());
        assert_eq!(ui.text_commands[0].text, "Hello UI");
        assert!(ui.text_commands[0].x > 1000.0);
        let first = ui.text_commands[0].x;
        let mut doubled = Ui::new(2560, 1440);
        tree.render(&mut doubled, &localization(), camera());
        assert!((doubled.text_commands[0].x - first * 2.0).abs() < 1.0);
        let mut high_dpi = Ui::new(1280, 720);
        high_dpi.set_dpi_scale(1.25);
        tree.render(&mut high_dpi, &localization(), camera());
        assert_eq!(high_dpi.dpi_scale(), 1.25);
        assert!((high_dpi.text_commands[0].scale - 2.5).abs() < 1e-6);
        assert!(high_dpi.text_commands[0].x < first);
    }
    #[test]
    fn billboard_and_surface_project_without_panics_if_behind_camera() {
        let mut tree = GuiTree::new();
        let bill = tree.add_root(GuiNode::new(
            "marker",
            Control::BillboardGui {
                world_position: Vec3::new(0.0, 0.0, -10.0),
                max_distance: 100.0,
            },
            Style::at(UDim2::default(), UDim2::pixels(80.0, 35.0)).anchor(0.5, 1.0),
        ));
        tree.add_child(
            bill,
            GuiNode::new(
                "label",
                Control::TextLabel(TextLabel::literal("A", Color::hex(0xffffff), 1.5)),
                Style::default(),
            ),
        );
        let s = tree.add_root(GuiNode::new(
            "surface",
            Control::SurfaceGui {
                origin: Vec3::new(0.0, 0.0, -5.0),
                normal: Vec3::Z,
                world_size: Vec2::new(2.0, 1.0),
            },
            Style::default(),
        ));
        tree.add_child(
            s,
            GuiNode::new(
                "panel",
                Control::Frame(Frame::new(Color::hex(0xff0000), 1.0)),
                Style::default(),
            ),
        );
        let mut ui = Ui::new(1280, 720);
        tree.render(&mut ui, &localization(), camera());
        assert!(!ui.vertices.is_empty());
        assert_eq!(ui.text_commands[0].text, "A");
        tree.set_world_position(bill, Vec3::new(0.0, 0.0, 5.0));
        assert!(tree.get_node(bill).style.visible);
    }
    #[test]
    fn text_buttons_center_vertically_without_changing_text_label_alignment() {
        let mut tree = GuiTree::new();
        let root = tree.add_root(GuiNode::new("root", Control::ScreenGui, Style::default()));
        let button = tree.add_child(
            root,
            GuiNode::new(
                "start",
                Control::TextButton(TextButton {
                    label: TextLabel::literal("START", Color::hex(0xffffff), 2.0)
                        .aligned(TextAlign::Center),
                    frame: Frame::new(Color::hex(0x343434), 1.0),
                }),
                Style::at(UDim2::pixels(50.0, 50.0), UDim2::pixels(200.0, 50.0)),
            ),
        );
        tree.add_child(
            root,
            GuiNode::new(
                "heading",
                Control::TextLabel(TextLabel::literal("HEADING", Color::hex(0xffffff), 2.0)),
                Style::at(UDim2::pixels(50.0, 150.0), UDim2::pixels(200.0, 50.0)),
            ),
        );
        let mut ui = Ui::new(1280, 720);
        tree.render(&mut ui, &localization(), camera());
        let button_y = ui
            .text_commands
            .iter()
            .find(|c| c.text == "START")
            .expect("rendered START button text")
            .y;
        let label_y = ui
            .text_commands
            .iter()
            .find(|c| c.text == "HEADING")
            .expect("rendered HEADING label text")
            .y;
        assert!(
            (button_y - 67.0).abs() < 0.01,
            "50px button should center 16px font within its bounds"
        );
        assert_eq!(
            label_y, 150.0,
            "standalone labels retain normal top alignment"
        );
        assert_eq!(tree.hit_test(Vec2::new(65.0, 60.0)), Some(button));
    }
    #[test]
    fn crosshair_opacity_is_independent_of_visibility_and_glyph_layout() {
        let mut tree = GuiTree::new();
        let root = tree.add_root(GuiNode::new("root", Control::ScreenGui, Style::default()));
        let id = tree.add_child(
            root,
            GuiNode::new(
                "aim",
                Control::Crosshair(Crosshair {
                    gap: 6.0,
                    color: Color::hex(0xffffff),
                    opacity: 0.0,
                }),
                Style::at(UDim2::pixels(600.0, 320.0), UDim2::pixels(80.0, 80.0)),
            ),
        );
        let mut ui = Ui::new(1280, 720);
        tree.render(&mut ui, &localization(), camera());
        assert!(tree.get_node(id).style.visible);
        assert!(
            ui.vertices
                .as_chunks::<6>()
                .0
                .iter()
                .all(|patch| patch[0].color[3] == 0.0)
        );
    }

    #[test]
    fn grid_layout_places_buttons_in_rows_and_columns() {
        let mut tree = GuiTree::new();
        let root = tree.add_root(GuiNode::new("screen", Control::ScreenGui, Style::default()));
        let grid = tree.add_child(
            root,
            GuiNode::new(
                "grid",
                Control::Frame(Frame::new(Color::hex(0x000000), 0.0)),
                Style::at(UDim2::pixels(100.0, 200.0), UDim2::pixels(200.0, 150.0)),
            )
            .layout(Layout::Grid {
                columns: 2,
                cell_size: UDim2::pixels(40.0, 30.0),
                gap: 10.0,
                padding: 8.0,
            }),
        );
        let ids: [NodeId; 3] = std::array::from_fn(|i| {
            tree.add_child(
                grid,
                GuiNode::new(
                    format!("cell_{i}"),
                    Control::TextButton(TextButton {
                        label: TextLabel::literal("X", Color::hex(0xffffff), 1.0),
                        frame: Frame::new(Color::hex(0x444444), 1.0),
                    }),
                    Style::default(),
                ),
            )
        });
        let mut ui = Ui::new(1280, 720);
        tree.render(&mut ui, &localization(), camera());
        assert_eq!(tree.hit_test(Vec2::new(115.0, 215.0)), Some(ids[0]));
        assert_eq!(tree.hit_test(Vec2::new(165.0, 215.0)), Some(ids[1]));
        assert_eq!(tree.hit_test(Vec2::new(115.0, 255.0)), Some(ids[2]));
        assert_eq!(tree.hit_test(Vec2::new(205.0, 215.0)), None);
    }

    #[test]
    fn controls_hit_test_and_horizontal_list_layout() {
        let mut tree = GuiTree::new();
        let screen = tree.add_root(GuiNode::new("root", Control::ScreenGui, Style::default()));
        let row = tree.add_child(
            screen,
            GuiNode::new(
                "row",
                Control::Frame(Frame::new(Color::hex(0x000000), 0.0)),
                Style::at(UDim2::pixels(20.0, 20.0), UDim2::pixels(250.0, 60.0)),
            )
            .layout(Layout::List {
                axis: Axis::Horizontal,
                gap: 10.0,
                padding: 5.0,
            }),
        );
        let button = tree.add_child(
            row,
            GuiNode::new(
                "go",
                Control::TextButton(TextButton {
                    label: TextLabel::literal("Go", Color::hex(0xffffff), 2.0),
                    frame: Frame::new(Color::hex(0xffaa00), 1.0),
                }),
                Style::at(UDim2::default(), UDim2::pixels(100.0, 35.0)),
            ),
        );
        let mut ui = Ui::new(1280, 720);
        tree.render(&mut ui, &localization(), camera());
        assert_eq!(tree.hit_test(Vec2::new(30.0, 30.0)), Some(button));
        assert_eq!(tree.hit_test(Vec2::new(500.0, 500.0)), None);
        let mut high_dpi = Ui::new(1280, 720);
        high_dpi.set_dpi_scale(1.25);
        tree.render(&mut high_dpi, &localization(), camera());
        assert_eq!(tree.hit_test(Vec2::new(35.0, 35.0)), Some(button));
        assert_eq!(tree.hit_test(Vec2::new(500.0, 500.0)), None);
    }
}
