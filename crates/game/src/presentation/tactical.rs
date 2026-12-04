//! Saltline-specific retained HUD composition, built exclusively from generic engine controls.
//! Layout, palette, three-relay mechanics and screen modes belong to this game.
mod builder;
use engine::{
    assets::localization::Localization,
    math::Vector2,
    presentation::ui::{TextAlign, Ui},
    ui::tween::{EasingDirection, EasingStyle, TweenInfo, TweenService, TweenValue},
    world::scene::{Camera, Color},
};
use engine::{
    math::Vector3,
    ui::{
        layout::{Axis, Layout, Style, UDim2},
        tree::{
            Compass, Control, Crosshair, Frame, GuiNode, GuiTree, NodeId, ProgressBar, Segments,
            TextButton, TextLabel,
        },
    },
};

const BONE: Color = Color::rgb(0.91, 0.89, 0.85);
const SIGNAL: Color = Color::rgb(1.0, 0.70, 0.28);
const RED: Color = Color::rgb(1.0, 0.34, 0.26);
const DIM: Color = Color::rgb(0.56, 0.62, 0.65);
const BLACK: Color = Color::rgb(0.04, 0.055, 0.066);
const COMPASS_WIDTH: f32 = 234.0;

/// Display modes whose layout is wholly owned by the engine.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HudScreen {
    Title,
    Intro,
    Playing,
    Paused,
    Dead,
    Complete,
}
/// World-anchored objective indicator.
#[derive(Clone, Debug)]
pub struct HudMarker {
    pub position: Vector3,
    pub label: String,
    pub distance: String,
    pub visible: bool,
}
impl Default for HudMarker {
    fn default() -> Self {
        Self {
            position: Vector3::ZERO,
            label: String::new(),
            distance: String::new(),
            visible: false,
        }
    }
}

/// Text, numeric state and world anchors supplied by a game.
#[derive(Clone, Debug)]
pub struct HudModel {
    pub screen: HudScreen,
    pub title: String,
    pub subtitle: String,
    pub location: String,
    pub premise: String,
    pub mission: String,
    pub deploy: String,
    pub settings: String,
    pub controls: String,
    pub resume: String,
    pub restart: String,
    pub pause_kicker: String,
    pub close: String,
    pub settings_description: String,
    pub controls_description: String,
    pub movement: String,
    pub actions: String,
    pub motto: String,
    pub language: String,
    pub operation: String,
    pub objective: String,
    pub relay_label: String,
    pub counter: String,
    pub relays_done: [bool; 3],
    pub heading: i32,
    pub markers: [HudMarker; 4],
    pub crosshair_bloom: Option<f32>,
    /// Holding aim should fade the hip reticle with TweenService.
    pub aiming: bool,
    pub hit_kill: Option<bool>,
    pub warning: Option<String>,
    pub progress_prompt: Option<(String, f32)>,
    pub message: Option<String>,
    pub radio_speaker: String,
    pub ammo: u32,
    pub magazine: u32,
    pub reserve: u32,
    pub weapon_name: String,
    pub reloading: Option<String>,
    pub expanded_mode: Option<(String, String)>,
    pub health: Option<(String, f32)>,
    pub hurt_flash: f32,
    pub intro: Option<(String, String)>,
    pub end_heading: String,
    pub end_subheading: String,
    pub end_action: String,
    pub end_stats: String,
}
impl Default for HudModel {
    fn default() -> Self {
        Self {
            screen: HudScreen::Playing,
            title: String::new(),
            subtitle: String::new(),
            location: String::new(),
            premise: String::new(),
            mission: String::new(),
            deploy: String::new(),
            settings: String::new(),
            controls: String::new(),
            resume: String::new(),
            restart: String::new(),
            pause_kicker: String::new(),
            close: String::new(),
            settings_description: String::new(),
            controls_description: String::new(),
            movement: String::new(),
            actions: String::new(),
            motto: String::new(),
            language: String::new(),
            operation: String::new(),
            objective: String::new(),
            relay_label: String::new(),
            counter: String::new(),
            relays_done: [false; 3],
            heading: 0,
            markers: std::array::from_fn(|_| HudMarker::default()),
            crosshair_bloom: Some(0.0),
            aiming: false,
            hit_kill: None,
            warning: None,
            progress_prompt: None,
            message: None,
            radio_speaker: String::new(),
            ammo: 0,
            magazine: 30,
            reserve: 0,
            weapon_name: String::new(),
            reloading: None,
            expanded_mode: None,
            health: None,
            hurt_flash: 0.0,
            intro: None,
            end_heading: String::new(),
            end_subheading: String::new(),
            end_action: String::new(),
            end_stats: String::new(),
        }
    }
}

fn style(xs: f32, xo: f32, ys: f32, yo: f32, w: f32, h: f32) -> Style {
    Style::at(UDim2::new(xs, xo, ys, yo), UDim2::pixels(w, h))
}
fn right(y: f32, w: f32, h: f32) -> Style {
    style(1.0, -26.0, 1.0, y, w, h).anchor(1.0, 0.0)
}
fn center(y_fraction: f32, offset: f32, w: f32, h: f32) -> Style {
    style(0.5, 0.0, y_fraction, offset, w, h).anchor(0.5, 0.0)
}
fn panel(
    tree: &mut GuiTree,
    parent: NodeId,
    name: &str,
    pos: Style,
    color: Color,
    alpha: f32,
) -> NodeId {
    tree.add_child(
        parent,
        GuiNode::new(name, Control::Frame(Frame::new(color, alpha)), pos),
    )
}
fn text(
    tree: &mut GuiTree,
    parent: NodeId,
    name: &str,
    pos: Style,
    font: f32,
    color: Color,
    align: TextAlign,
) -> NodeId {
    tree.add_child(
        parent,
        GuiNode::new(
            name,
            Control::TextLabel(TextLabel::literal("", color, font).aligned(align)),
            pos,
        ),
    )
}

/// Standard screen actions from retained TextButton hit testing.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HudAction {
    DeployOrContinue,
    Language,
    Settings,
    Controls,
    ClosePanel,
    Resume,
    Restart,
}
/// Engine-level styled HUD, allocated once and updated in-place per game frame.
pub struct TacticalUi {
    tree: GuiTree,
    title: NodeId,
    overlay: NodeId,
    end: NodeId,
    pause: NodeId,
    pause_card: NodeId,
    pause_kicker_label: NodeId,
    pause_heading: NodeId,
    pause_hint: NodeId,
    pause_resume: NodeId,
    pause_settings: NodeId,
    pause_controls: NodeId,
    pause_restart: NodeId,
    pause_help: NodeId,
    pause_help_heading: NodeId,
    pause_help_body: NodeId,
    pause_help_close: NodeId,
    deploy: NodeId,
    settings_button: NodeId,
    controls_button: NodeId,
    title_actions: NodeId,
    language_button: NodeId,
    help_panel: NodeId,
    help_heading: NodeId,
    help_body: NodeId,
    help_close: NodeId,
    panel_mode: Option<HudAction>,
    tweens: TweenService,
    last_screen: Option<HudScreen>,
    last_message: bool,
    last_warning: bool,
    was_aiming: bool,
    subtitle: NodeId,
    title_text: NodeId,
    location: NodeId,
    premise: NodeId,
    mission: NodeId,
    movement: NodeId,
    actions: NodeId,
    motto: NodeId,
    objective_group: NodeId,
    operation: NodeId,
    objective: NodeId,
    relay_label: NodeId,
    counter: NodeId,
    relay_indicators: [NodeId; 3],
    compass: NodeId,
    compass_markers: [NodeId; 4],
    crosshair: NodeId,
    hit_markers: [NodeId; 4],
    markers: [(NodeId, NodeId, NodeId); 4],
    warning: NodeId,
    prompt: NodeId,
    prompt_label: NodeId,
    prompt_progress: NodeId,
    message: NodeId,
    message_label: NodeId,
    message_speaker: NodeId,
    message_plates: [NodeId; 2],
    message_continuation: NodeId,
    ammo: NodeId,
    reserve: NodeId,
    weapon: NodeId,
    ammo_segments: NodeId,
    reloading: NodeId,
    expanded_text: NodeId,
    expanded_hint: NodeId,
    health_group: NodeId,
    health_value: NodeId,
    health_bar: NodeId,
    damage_bars: [NodeId; 4],
    intro_group: NodeId,
    intro_location: NodeId,
    intro_time: NodeId,
    end_heading: NodeId,
    end_sub: NodeId,
    end_action: NodeId,
    end_stats: NodeId,
}
impl Default for TacticalUi {
    fn default() -> Self {
        Self::new()
    }
}
impl TacticalUi {
    pub fn action_at(&self, x: f32, y: f32) -> Option<HudAction> {
        let id = self.tree.hit_test(Vector2::new(x, y))?;

        if id == self.deploy {
            Some(HudAction::DeployOrContinue)
        } else if id == self.language_button {
            Some(HudAction::Language)
        } else if id == self.settings_button {
            Some(HudAction::Settings)
        } else if id == self.controls_button {
            Some(HudAction::Controls)
        } else if id == self.help_close || id == self.pause_help_close {
            Some(HudAction::ClosePanel)
        } else if id == self.pause_resume {
            Some(HudAction::Resume)
        } else if id == self.pause_restart {
            Some(HudAction::Restart)
        } else if id == self.pause_settings {
            Some(HudAction::Settings)
        } else if id == self.pause_controls {
            Some(HudAction::Controls)
        } else {
            None
        }
    }
    /// Action buttons are real retained controls, not painted inert rectangles.
    pub fn on_action(&mut self, action: HudAction) {
        match action {
            HudAction::Settings | HudAction::Controls => {
                self.panel_mode = Some(action);
                if self.last_screen == Some(HudScreen::Paused) {
                    self.tree.set_visible(self.pause_help, true);
                } else {
                    self.tree.set_visible(self.help_panel, true);
                }
                self.tree.set_frame(self.help_panel, BLACK, 0.0);
                self.tweens.play(
                    &self.tree,
                    self.help_panel,
                    TweenValue::Opacity(0.97),
                    TweenInfo::new(0.24, EasingStyle::Sine, EasingDirection::Out),
                );
            }
            HudAction::ClosePanel => {
                self.panel_mode = None;
                self.tree.set_visible(self.help_panel, false);
                self.tree.set_visible(self.pause_help, false);
            }
            _ => {}
        }
    }
    /// Advance all retained UI tweens using simulation time, never wall-clock
    /// time or a browser timer. Repeated rendering is side-effect free.
    pub fn advance(&mut self, dt: f32) {
        self.tweens.advance(&mut self.tree, dt);
    }
    /// Update the retained nodes from model data and submit engine GPU commands.
    #[allow(clippy::too_many_lines)]
    pub fn present(&mut self, model: &HudModel, ui: &mut Ui, camera: Camera, loc: &Localization) {
        let title = model.screen == HudScreen::Title;
        let overlay = matches!(model.screen, HudScreen::Playing | HudScreen::Intro);
        if self.last_screen != Some(model.screen) {
            if title {
                let target = self.tree.get_node(self.title_actions).style.position;
                let mut below = target;
                below.y.offset -= 12.0;
                self.tree.set_position(self.title_actions, below);
                self.tweens.play(
                    &self.tree,
                    self.title_actions,
                    TweenValue::Position(target),
                    TweenInfo::new(0.62, EasingStyle::Cubic, EasingDirection::Out).with_delay(0.10),
                );
            } else {
                self.panel_mode = None;
                self.tree.set_visible(self.help_panel, false);
                self.tree.set_visible(self.pause_help, false);
            }
        }
        self.last_screen = Some(model.screen);
        self.tree.set_visible(self.title, title);
        let paused = model.screen == HudScreen::Paused;
        self.tree.set_visible(self.pause, paused);
        let pause_help_open = paused && self.panel_mode.is_some();
        self.tree.set_visible(self.pause_help, pause_help_open);
        self.tree.set_visible(self.pause_card, !pause_help_open);
        let help_open = title && self.panel_mode.is_some();
        self.tree.set_visible(self.help_panel, help_open);
        // Text glyphs are composited after UI geometry; prevent title glyphs
        // from bleeding above the opaque modal rather than relying on z-index.
        for id in [
            self.title_text,
            self.subtitle,
            self.location,
            self.premise,
            self.mission,
            self.motto,
            self.movement,
            self.actions,
            self.title_actions,
        ] {
            self.tree.set_visible(id, !help_open);
        }
        if self.panel_mode.is_some() {
            let heading = if self.panel_mode == Some(HudAction::Settings) {
                &model.settings
            } else {
                &model.controls
            };
            let body = if self.panel_mode == Some(HudAction::Settings) {
                &model.settings_description
            } else {
                &model.controls_description
            };
            self.tree.set_text(self.help_heading, heading);
            self.tree.set_text(self.help_body, body);
            self.tree.set_text(self.pause_help_heading, heading);
            self.tree.set_text(self.pause_help_body, body);
        }
        self.tree.set_visible(self.overlay, overlay);
        self.tree.set_visible(
            self.end,
            matches!(model.screen, HudScreen::Dead | HudScreen::Complete),
        );
        for (id, text) in [
            (self.subtitle, &model.subtitle),
            (self.title_text, &model.title),
            (self.location, &model.location),
            (self.premise, &model.premise),
            (self.mission, &model.mission),
            (self.deploy, &model.deploy),
            (self.settings_button, &model.settings),
            (self.controls_button, &model.controls),
            (self.help_close, &model.close),
            (self.movement, &model.movement),
            (self.actions, &model.actions),
            (self.motto, &model.motto),
            (self.language_button, &model.language),
            (self.operation, &model.operation),
            (self.objective, &model.objective),
            (self.relay_label, &model.relay_label),
            (self.counter, &model.counter),
            (self.weapon, &model.weapon_name),
            (self.pause_kicker_label, &model.pause_kicker),
            (self.pause_heading, &model.end_heading),
            (self.pause_hint, &model.end_subheading),
            (self.pause_resume, &model.resume),
            (self.pause_settings, &model.settings),
            (self.pause_controls, &model.controls),
            (self.pause_restart, &model.restart),
            (self.pause_help_close, &model.close),
            (self.end_heading, &model.end_heading),
            (self.end_sub, &model.end_subheading),
            (self.end_action, &model.end_action),
            (self.end_stats, &model.end_stats),
        ] {
            self.tree.set_text(id, text);
        }
        let scale = GuiTree::scale_for(ui.width, ui.height, ui.dpi_scale());
        let inset = ui.top_left_inset() / scale;
        self.tree
            .set_position(self.objective_group, UDim2::pixels(0.0, inset));
        self.tree.set_compass(self.compass, model.heading);
        for (i, id) in self.relay_indicators.into_iter().enumerate() {
            self.tree.set_frame(
                id,
                if model.relays_done[i] { SIGNAL } else { DIM },
                if model.relays_done[i] { 1.0 } else { 0.35 },
            );
        }
        self.tree
            .set_visible(self.crosshair, model.crosshair_bloom.is_some());
        if model.aiming != self.was_aiming {
            self.was_aiming = model.aiming;
            // The browser .h-cross.off rule fades in ~0.10s on RMB press,
            // and returns in the same eased interval on release. Never
            // toggle visibility on ADS, or the transition cannot be seen.
            self.tweens.play(
                &self.tree,
                self.crosshair,
                TweenValue::Opacity(if model.aiming { 0.0 } else { 1.0 }),
                TweenInfo::new(0.10, EasingStyle::Sine, EasingDirection::Out),
            );
        }
        if let Some(bloom) = model.crosshair_bloom {
            self.tree
                .set_crosshair_gap(self.crosshair, 6.0 + bloom * 15.0);
        }
        for id in self.hit_markers {
            self.tree.set_visible(id, model.hit_kill.is_some());
            if let Some(kill) = model.hit_kill {
                self.tree
                    .set_frame(id, if kill { RED } else { SIGNAL }, 1.0);
            }
        }
        for ((root, label, distance), data) in self.markers.iter().zip(&model.markers) {
            self.tree.set_visible(*root, overlay && data.visible);
            self.tree.set_world_position(*root, data.position);
            self.tree.set_text(*label, &data.label);
            self.tree.set_text(*distance, &data.distance);
        }
        for (id, marker) in self.compass_markers.into_iter().zip(&model.markers) {
            self.tree.set_visible(id, overlay && marker.visible);
            if marker.visible {
                let delta = marker.position - camera.eye;
                let bearing = delta.x.atan2(-delta.z).to_degrees();
                let offset = (bearing - model.heading as f32 + 180.0).rem_euclid(360.0) - 180.0;
                let x = offset.clamp(-42.0, 42.0) * (COMPASS_WIDTH / 90.0);
                self.tree.set_position(id, UDim2::new(0.5, x, 0.0, 35.0));
                self.tree
                    .set_text(id, format!("{} {}", marker.label, marker.distance));
            }
        }
        let has_warning = model.warning.is_some();
        self.tree.set_visible(self.warning, has_warning);
        if has_warning && !self.last_warning {
            let target = self.tree.get_node(self.warning).style.position;
            let mut start = target;
            start.y.offset += 17.0;
            self.tree.set_position(self.warning, start);
            self.tweens.play(
                &self.tree,
                self.warning,
                TweenValue::Position(target),
                TweenInfo::new(0.35, EasingStyle::Back, EasingDirection::Out),
            );
        }
        self.last_warning = has_warning;
        if let Some(value) = &model.warning {
            self.tree.set_text(self.warning, value);
        }
        self.tree
            .set_visible(self.prompt, model.progress_prompt.is_some());
        if let Some((value, progress)) = &model.progress_prompt {
            self.tree.set_text(self.prompt_label, value);
            self.tree.set_progress(self.prompt_progress, *progress);
        }
        let has_message = model.message.is_some();
        self.tree.set_visible(self.message, has_message);
        if has_message && !self.last_message {
            for plate in self.message_plates {
                self.tree.set_frame(plate, BLACK, 0.0);
                self.tweens.play(
                    &self.tree,
                    plate,
                    TweenValue::Opacity(0.6),
                    TweenInfo::new(0.30, EasingStyle::Sine, EasingDirection::Out),
                );
            }
        }
        self.last_message = has_message;
        if let Some(value) = &model.message {
            let (line, continuation) = value.split_once('\n').unwrap_or((value, ""));
            let has_continuation = !continuation.is_empty();
            // Source .comms-t paints the inline line boxes, not the whole radio card.
            for (plate, text) in self.message_plates.into_iter().zip([line, continuation]) {
                self.tree.set_visible(plate, !text.is_empty());
                let glyphs = text
                    .chars()
                    .map(|c| if c.is_ascii() { 1.0 } else { 2.0 })
                    .sum::<f32>();
                self.tree
                    .set_size(plate, UDim2::pixels((glyphs * 4.5 + 14.0).min(443.0), 14.0));
            }
            self.tree
                .set_text(self.message_speaker, &model.radio_speaker);
            self.tree.set_text(self.message_label, line);
            self.tree.set_text(self.message_continuation, continuation);
            self.tree
                .set_visible(self.message_speaker, has_continuation);
            self.tree
                .set_visible(self.message_continuation, has_continuation);
        }
        self.tree.set_text(self.ammo, format!("{:02}", model.ammo));
        self.tree.set_text_color(
            self.ammo,
            if model.ammo <= model.magazine / 5 {
                SIGNAL
            } else {
                BONE
            },
        );
        self.tree
            .set_text(self.reserve, format!("/ {:03}", model.reserve));
        if let Control::Segments(segs) = &mut self.tree.get_node_mut(self.ammo_segments).control {
            segs.total = model.magazine.min(40);
        }
        self.tree.set_segments(self.ammo_segments, model.ammo);
        self.tree
            .set_visible(self.reloading, model.reloading.is_some());
        if let Some(value) = &model.reloading {
            self.tree.set_text(self.reloading, value);
        }
        self.tree
            .set_visible(self.expanded_text, model.expanded_mode.is_some());
        self.tree
            .set_visible(self.expanded_hint, model.expanded_mode.is_some());
        if let Some((slot, hint)) = &model.expanded_mode {
            self.tree.set_text(self.expanded_text, slot);
            self.tree.set_text(self.expanded_hint, hint);
        }
        self.tree
            .set_visible(self.health_group, model.health.is_some());
        if let Some((caption, hp)) = &model.health {
            let caption_node = self.tree.get_node(self.health_group).children[0];
            self.tree.set_text(caption_node, caption);
            self.tree
                .set_text(self.health_value, format!("{:03}", hp.ceil() as i32));
            self.tree
                .set_text_color(self.health_value, if *hp < 30.0 { RED } else { BONE });
            self.tree.set_progress(self.health_bar, *hp / 100.0);
            if let Control::ProgressBar(bar) = &mut self.tree.get_node_mut(self.health_bar).control
            {
                bar.fill = if *hp < 30.0 { RED } else { BONE };
            }
        }
        for id in self.damage_bars {
            self.tree.set_visible(id, model.hurt_flash > 0.0);
            self.tree
                .set_frame(id, RED, (model.hurt_flash * 0.46).min(0.42));
        }
        self.tree
            .set_visible(self.intro_group, model.intro.is_some());
        if let Some((place, time)) = &model.intro {
            self.tree.set_text(self.intro_location, place);
            self.tree.set_text(self.intro_time, time);
        }
        self.tree.render(ui, loc, camera);
    }
    #[cfg(test)]
    pub fn control_count(&self) -> usize {
        self.tree.len()
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_title_action_row_is_horizontal_with_functioning_help_buttons() {
        let mut hud = TacticalUi::new();
        assert!(matches!(
            hud.tree.get_node(hud.title_actions).layout,
            Layout::List {
                axis: Axis::Horizontal,
                ..
            }
        ));
        let loc = crate::presentation::locales::bundled();
        let camera = Camera {
            eye: Vector3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: 74.0,
        };
        let model = HudModel {
            screen: HudScreen::Title,
            title: "SALTLINE".into(),
            deploy: "DEPLOY".into(),
            settings: "SETTINGS".into(),
            controls: "CONTROLS".into(),
            close: "CLOSE".into(),
            settings_description: "Graphics and input settings".into(),
            controls_description: "WASD move and mouse look".into(),
            ..HudModel::default()
        };
        hud.present(&model, &mut Ui::new(1280, 720), camera, &loc);
        assert_eq!(
            hud.action_at(190.0, 582.0),
            Some(HudAction::DeployOrContinue)
        );
        assert_eq!(hud.action_at(400.0, 582.0), Some(HudAction::Settings));
        assert_eq!(hud.action_at(560.0, 582.0), Some(HudAction::Controls));
        hud.on_action(HudAction::Settings);
        hud.advance(0.24);
        let mut screen = Ui::new(1280, 720);
        hud.present(&model, &mut screen, camera, &loc);
        assert!(hud.tree.get_node(hud.help_panel).style.visible);
        assert!(
            screen
                .text_commands
                .iter()
                .any(|c| c.text == "Graphics and input settings")
        );
        hud.on_action(HudAction::ClosePanel);
        hud.present(&model, &mut Ui::new(1280, 720), camera, &loc);
        assert!(!hud.tree.get_node(hud.help_panel).style.visible);
    }
    #[test]
    fn ads_reticle_opacity_fades_out_and_back_using_tween_service() {
        let mut hud = TacticalUi::new();
        let loc = crate::presentation::locales::bundled();
        let camera = Camera {
            eye: Vector3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: 74.0,
        };
        let mut model = HudModel::default();
        hud.present(&model, &mut Ui::new(1280, 720), camera, &loc);
        model.aiming = true;
        hud.present(&model, &mut Ui::new(1280, 720), camera, &loc);
        hud.advance(0.05);
        let opacity = match hud.tree.get_node(hud.crosshair).control {
            Control::Crosshair(c) => c.opacity,
            _ => panic!("not crosshair"),
        };
        assert!(opacity > 0.0 && opacity < 1.0);
        hud.advance(0.06);
        assert!(matches!(hud.tree.get_node(hud.crosshair).control,
            Control::Crosshair(c) if c.opacity <= 0.0001));
        model.aiming = false;
        hud.present(&model, &mut Ui::new(1280, 720), camera, &loc);
        hud.advance(0.12);
        assert!(matches!(hud.tree.get_node(hud.crosshair).control,
            Control::Crosshair(c) if (c.opacity-1.0).abs()<0.0001));
    }
    #[test]
    fn source_pause_screen_is_a_clickable_430px_card_over_a_visible_world() {
        let mut hud = TacticalUi::new();
        let loc = crate::presentation::locales::bundled();
        let camera = Camera {
            eye: Vector3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: 74.0,
        };
        let model = HudModel {
            screen: HudScreen::Paused,
            pause_kicker: "OPERATION ON HOLD".into(),
            end_heading: "PAUSED".into(),
            resume: "RESUME".into(),
            restart: "RESTART MISSION".into(),
            settings: "SETTINGS".into(),
            controls: "CONTROLS".into(),
            ..HudModel::default()
        };
        let mut ui = Ui::new(1280, 720);
        hud.present(&model, &mut ui, camera, &loc);
        assert!(hud.tree.get_node(hud.pause).style.visible);
        assert!(!hud.tree.get_node(hud.end).style.visible);
        let card = hud.tree.get_node(hud.pause_card);
        assert_eq!(card.style.size.x.offset, 430.0);
        assert_eq!(card.style.size.y.offset, 400.0);
        assert_eq!(hud.action_at(510.0, 335.0), Some(HudAction::Resume));
        assert_eq!(hud.action_at(520.0, 510.0), Some(HudAction::Restart));
        hud.on_action(HudAction::Settings);
        hud.present(&model, &mut Ui::new(1280, 720), camera, &loc);
        assert!(hud.tree.get_node(hud.pause_help).style.visible);
        assert!(!hud.tree.get_node(hud.pause_card).style.visible);
    }
    #[test]
    fn retained_hud_updates_in_place_and_uses_screen_modes() {
        let mut hud = TacticalUi::new();
        let count = hud.control_count();
        let mut model = HudModel {
            screen: HudScreen::Playing,
            operation: "OPERATION SALTLINE".to_string(),
            objective: "CUT THE THREE UPLINKS".to_string(),
            ammo: 30,
            magazine: 30,
            reserve: 150,
            ..HudModel::default()
        };
        let loc = crate::presentation::locales::bundled();
        let camera = Camera {
            eye: Vector3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: 74.0,
        };
        let mut ui = Ui::new(1280, 720);
        hud.present(&model, &mut ui, camera, &loc);
        assert!(
            ui.text_commands
                .iter()
                .any(|x| x.text == "OPERATION SALTLINE")
        );
        assert!(ui.text_commands.iter().any(|x| x.text == "30"));
        model.screen = HudScreen::Title;
        model.title = "SALTLINE".into();
        model.deploy = "DEPLOY".into();
        ui = Ui::new(1280, 720);
        hud.present(&model, &mut ui, camera, &loc);
        assert!(ui.text_commands.iter().any(|x| x.text == "SALTLINE"));
        assert!(
            !ui.text_commands
                .iter()
                .any(|x| x.text == "CUT THE THREE UPLINKS")
        );
        assert_eq!(hud.control_count(), count);
        model.screen = HudScreen::Complete;
        model.end_heading = "MISSION COMPLETE".into();
        model.end_subheading = "ALL RELAYS CUT".into();
        model.end_stats = "3 RELAYS".into();
        ui = Ui::new(1280, 720);
        hud.present(&model, &mut ui, camera, &loc);
        assert!(
            ui.text_commands
                .iter()
                .any(|x| x.text == "MISSION COMPLETE")
        );
        assert!(ui.text_commands.iter().any(|x| x.text == "3 RELAYS"));
        assert!(
            !ui.text_commands
                .iter()
                .any(|x| x.text == "OPERATION SALTLINE")
        );
        assert_eq!(hud.control_count(), count);
    }
}
