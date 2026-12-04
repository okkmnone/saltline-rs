//! Saltline game-built tactical HUD controls and responsive anchors.
use super::*;

impl TacticalUi {
    /// Allocate the entire styled tactical interface once, including scene markers.
    #[allow(clippy::too_many_lines)]
    pub fn new() -> Self {
        let mut tree = GuiTree::new();
        let root = tree.add_root(GuiNode::new("screen", Control::ScreenGui, Style::default()));
        let title = panel(
            &mut tree,
            root,
            "title_screen",
            Style::default(),
            BLACK,
            0.0,
        );
        // Source title uses a left reading scrim over the still-visible yard.
        for (column, alpha) in [0.68_f32, 0.53, 0.35, 0.16, 0.035].into_iter().enumerate() {
            panel(
                &mut tree,
                title,
                &format!("title_scrim_{column}"),
                Style::at(
                    UDim2::scale(column as f32 * 0.2, 0.0),
                    UDim2::scale(0.205, 1.0),
                ),
                BLACK,
                alpha,
            );
        }
        panel(
            &mut tree,
            title,
            "title_top",
            Style::at(UDim2::default(), UDim2::new(1.0, 0.0, 0.0, 40.0)),
            BLACK,
            1.0,
        );
        panel(
            &mut tree,
            title,
            "title_bottom",
            Style::at(
                UDim2::new(0.0, 0.0, 1.0, -40.0),
                UDim2::new(1.0, 0.0, 0.0, 40.0),
            ),
            BLACK,
            1.0,
        );
        panel(
            &mut tree,
            title,
            "title_accent",
            style(0.07, 22.0, 0.44, 167.0, 72.0, 3.0),
            SIGNAL,
            1.0,
        );
        let subtitle = text(
            &mut tree,
            title,
            "subtitle",
            style(0.07, 22.0, 0.40, 0.0, 620.0, 27.0),
            2.2,
            SIGNAL,
            TextAlign::Left,
        );
        let title_text = text(
            &mut tree,
            title,
            "heading",
            style(0.07, 22.0, 0.425, 0.0, 1080.0, 180.0),
            39.0,
            BONE,
            TextAlign::Left,
        );
        let location = text(
            &mut tree,
            title,
            "location",
            style(0.07, 330.0, 0.40, 0.0, 660.0, 26.0),
            2.0,
            DIM,
            TextAlign::Left,
        );
        let premise = text(
            &mut tree,
            title,
            "premise",
            style(0.07, 22.0, 0.44, 173.0, 870.0, 31.0),
            1.8,
            BONE,
            TextAlign::Left,
        );
        let mission = text(
            &mut tree,
            title,
            "mission",
            style(0.07, 22.0, 0.44, 201.0, 870.0, 27.0),
            1.8,
            BONE,
            TextAlign::Left,
        );
        // Browser title: one horizontal wrapping row; vertical buttons belong
        // to paused/dead cards only.
        let title_actions = tree.add_child(
            title,
            GuiNode::new(
                "title_actions",
                Control::Frame(Frame::new(BLACK, 0.0)),
                style(0.07, 22.0, 0.44, 247.0, 572.0, 52.0),
            )
            .layout(Layout::List {
                axis: Axis::Horizontal,
                gap: 10.0,
                padding: 0.0,
            }),
        );
        let deploy = tree.add_child(
            title_actions,
            GuiNode::new(
                "deploy",
                Control::TextButton(TextButton {
                    label: TextLabel::literal("", BLACK, 2.6).aligned(TextAlign::Center),
                    frame: Frame::new(SIGNAL, 1.0),
                }),
                Style::at(UDim2::default(), UDim2::pixels(220.0, 52.0)),
            ),
        );
        let settings_button = tree.add_child(
            title_actions,
            GuiNode::new(
                "settings",
                Control::TextButton(TextButton {
                    label: TextLabel::literal("", BONE, 1.9).aligned(TextAlign::Center),
                    frame: Frame {
                        color: BLACK,
                        opacity: 0.76,
                        border: Some((DIM, 0.7)),
                    },
                }),
                Style::at(UDim2::default(), UDim2::pixels(150.0, 52.0)),
            ),
        );
        let controls_button = tree.add_child(
            title_actions,
            GuiNode::new(
                "controls",
                Control::TextButton(TextButton {
                    label: TextLabel::literal("", BONE, 1.9).aligned(TextAlign::Center),
                    frame: Frame {
                        color: BLACK,
                        opacity: 0.76,
                        border: Some((DIM, 0.7)),
                    },
                }),
                Style::at(UDim2::default(), UDim2::pixels(150.0, 52.0)),
            ),
        );
        let movement = text(
            &mut tree,
            title,
            "movement",
            right(-86.0, 1100.0, 23.0),
            1.6,
            DIM,
            TextAlign::Left,
        );
        let actions = text(
            &mut tree,
            title,
            "actions",
            right(-66.0, 1100.0, 23.0),
            1.6,
            DIM,
            TextAlign::Left,
        );
        let motto = text(
            &mut tree,
            title,
            "motto",
            style(0.07, 22.0, 0.44, 314.0, 800.0, 23.0),
            1.3,
            DIM,
            TextAlign::Left,
        );
        let language_button = tree.add_child(
            title,
            GuiNode::new(
                "language_button",
                Control::TextButton(TextButton {
                    label: TextLabel::literal("", BONE, 1.35).aligned(TextAlign::Right),
                    frame: Frame::new(BLACK, 0.0),
                }),
                style(1.0, -24.0, 0.0, 15.0, 200.0, 35.0).anchor(1.0, 0.0),
            ),
        );
        let help_panel = panel(
            &mut tree,
            title,
            "menu_help_panel",
            center(0.28, 0.0, 550.0, 304.0),
            BLACK,
            0.97,
        );
        if let Control::Frame(frame) = &mut tree.get_node_mut(help_panel).control {
            frame.border = Some((SIGNAL, 0.94));
        }
        let help_heading = text(
            &mut tree,
            help_panel,
            "help_heading",
            style(0.0, 24.0, 0.0, 24.0, 405.0, 55.0),
            3.8,
            SIGNAL,
            TextAlign::Left,
        );
        let help_body = text(
            &mut tree,
            help_panel,
            "help_body",
            style(0.0, 24.0, 0.0, 99.0, 490.0, 180.0),
            1.65,
            BONE,
            TextAlign::Left,
        );
        let help_close = tree.add_child(
            help_panel,
            GuiNode::new(
                "help_close",
                Control::TextButton(TextButton {
                    label: TextLabel::literal("", BLACK, 1.7).aligned(TextAlign::Center),
                    frame: Frame::new(SIGNAL, 1.0),
                }),
                style(1.0, -22.0, 0.0, 22.0, 104.0, 40.0).anchor(1.0, 0.0),
            ),
        );
        tree.set_visible(help_panel, false);
        let overlay = panel(&mut tree, root, "overlay", Style::default(), BLACK, 0.0);
        let objective_group = panel(
            &mut tree,
            overlay,
            "objective_group",
            style(0.0, 0.0, 0.0, 0.0, 338.0, 112.0),
            BLACK,
            0.0,
        );
        let operation = text(
            &mut tree,
            objective_group,
            "operation",
            style(0.0, 15.0, 0.0, 7.0, 250.0, 13.0),
            1.05,
            DIM,
            TextAlign::Left,
        );
        let objective = text(
            &mut tree,
            objective_group,
            "objective",
            style(0.0, 15.0, 0.0, 19.0, 310.0, 18.0),
            1.8,
            BONE,
            TextAlign::Left,
        );
        let relay_label = text(
            &mut tree,
            objective_group,
            "relay_label",
            style(0.0, 15.0, 0.0, 38.0, 31.0, 16.0),
            1.15,
            DIM,
            TextAlign::Left,
        );
        let counter = text(
            &mut tree,
            objective_group,
            "counter",
            style(0.0, 82.0, 0.0, 38.0, 50.0, 16.0),
            1.15,
            BONE,
            TextAlign::Left,
        );
        panel(
            &mut tree,
            objective_group,
            "operation_accent",
            style(0.0, 7.0, 0.0, 7.0, 1.0, 42.0),
            SIGNAL,
            1.0,
        );
        let list = tree.add_child(
            objective_group,
            GuiNode::new(
                "relay_list",
                Control::Frame(Frame::new(BLACK, 0.0)),
                style(0.0, 49.0, 0.0, 40.0, 30.0, 7.0),
            )
            .layout(Layout::List {
                axis: Axis::Horizontal,
                gap: 3.0,
                padding: 0.0,
            }),
        );
        let relay_indicators = std::array::from_fn(|i| {
            panel(
                &mut tree,
                list,
                &format!("relay_{}", i),
                style(0.0, 0.0, 0.0, 0.0, 7.0, 7.0),
                DIM,
                0.35,
            )
        });
        let compass = tree.add_child(
            overlay,
            GuiNode::new(
                "compass",
                Control::Compass(Compass {
                    heading: 0,
                    color: DIM,
                    accent: SIGNAL,
                }),
                style(0.5, 0.0, 0.0, 5.0, COMPASS_WIDTH, 49.0).anchor(0.5, 0.0),
            ),
        );
        let compass_markers = std::array::from_fn(|i| {
            text(
                &mut tree,
                overlay,
                &format!("compass_marker_{i}"),
                center(0.0, 35.0, 48.0, 14.0),
                1.0,
                SIGNAL,
                TextAlign::Center,
            )
        });
        let crosshair = tree.add_child(
            overlay,
            GuiNode::new(
                "crosshair",
                Control::Crosshair(Crosshair {
                    gap: 6.0,
                    color: BONE,
                    opacity: 1.0,
                }),
                center(0.5, -40.0, 80.0, 80.0),
            ),
        );
        let hit_markers = std::array::from_fn(|i| {
            let x = if i % 2 == 0 { -15.0 } else { 15.0 };
            let y = if i < 2 { -15.0 } else { 15.0 };
            panel(
                &mut tree,
                overlay,
                &format!("hit_{i}"),
                style(0.5, x, 0.5, y, 4.0, 4.0),
                SIGNAL,
                1.0,
            )
        });
        let markers = std::array::from_fn(|i| {
            let root = tree.add_root(GuiNode::new(
                format!("world_marker_{i}"),
                Control::BillboardGui {
                    world_position: Vector3::ZERO,
                    max_distance: 500.0,
                },
                Style::at(UDim2::default(), UDim2::pixels(98.0, 66.0)).anchor(0.5, 0.5),
            ));
            tree.add_child(
                root,
                GuiNode::new(
                    "marker_target",
                    Control::Frame(Frame {
                        color: BLACK,
                        opacity: 0.0,
                        border: Some((SIGNAL, 0.88)),
                    }),
                    style(0.5, 0.0, 0.5, -6.0, 11.0, 11.0).anchor(0.5, 0.5),
                ),
            );
            let name = text(
                &mut tree,
                root,
                "marker_name",
                style(0.0, 0.0, 0.0, 0.0, 98.0, 20.0),
                1.5,
                SIGNAL,
                TextAlign::Center,
            );
            let range = text(
                &mut tree,
                root,
                "marker_range",
                style(0.0, 0.0, 1.0, -19.0, 98.0, 18.0),
                1.1,
                BONE,
                TextAlign::Center,
            );
            (root, name, range)
        });
        let warning = text(
            &mut tree,
            overlay,
            "wave",
            center(0.21, 0.0, 850.0, 35.0),
            2.4,
            SIGNAL,
            TextAlign::Center,
        );
        let prompt = panel(
            &mut tree,
            overlay,
            "prompt",
            center(0.61, 0.0, 380.0, 47.0),
            BLACK,
            0.78,
        );
        panel(
            &mut tree,
            prompt,
            "prompt_accent",
            style(0.0, 0.0, 0.0, 0.0, 3.0, 47.0),
            SIGNAL,
            1.0,
        );
        let prompt_label = text(
            &mut tree,
            prompt,
            "prompt_text",
            style(0.0, 0.0, 0.0, 10.0, 380.0, 27.0),
            2.1,
            BONE,
            TextAlign::Center,
        );
        let prompt_progress = tree.add_child(
            prompt,
            GuiNode::new(
                "prompt_progress",
                Control::ProgressBar(ProgressBar {
                    value: 0.0,
                    fill: SIGNAL,
                    track: DIM,
                }),
                style(0.0, 9.0, 0.0, 38.0, 362.0, 3.0),
            ),
        );
        let message = panel(
            &mut tree,
            overlay,
            "radio_message",
            center(0.85, -36.0, 443.0, 41.0),
            BLACK,
            0.0,
        );
        let message_plates = std::array::from_fn(|i| {
            panel(
                &mut tree,
                message,
                if i == 0 {
                    "radio_plate"
                } else {
                    "radio_continuation_plate"
                },
                center(0.0, 13.0 + i as f32 * 16.0, 1.0, 14.0),
                BLACK,
                0.6,
            )
        });
        let message_speaker = text(
            &mut tree,
            message,
            "radio_speaker",
            style(0.0, 0.0, 0.0, 0.0, 443.0, 13.0),
            1.0,
            SIGNAL,
            TextAlign::Center,
        );
        let message_label = text(
            &mut tree,
            message,
            "message_text",
            style(0.0, 0.0, 0.0, 13.0, 443.0, 14.0),
            1.55,
            BONE,
            TextAlign::Center,
        );
        let message_continuation = text(
            &mut tree,
            message,
            "radio_continuation",
            style(0.0, 0.0, 0.0, 29.0, 443.0, 14.0),
            1.55,
            BONE,
            TextAlign::Center,
        );
        let ammo = text(
            &mut tree,
            overlay,
            "ammo",
            style(1.0, -41.0, 1.0, -79.0, 110.0, 55.0).anchor(1.0, 0.0),
            8.5,
            BONE,
            TextAlign::Right,
        );
        let reserve = text(
            &mut tree,
            overlay,
            "reserve",
            style(1.0, -5.0, 1.0, -44.0, 38.0, 12.0).anchor(1.0, 0.0),
            1.4,
            DIM,
            TextAlign::Right,
        );
        let weapon = text(
            &mut tree,
            overlay,
            "weapon",
            style(1.0, -5.0, 1.0, -14.0, 230.0, 12.0).anchor(1.0, 0.0),
            1.05,
            BONE,
            TextAlign::Right,
        );
        let ammo_segments = tree.add_child(
            overlay,
            GuiNode::new(
                "ammo_segments",
                Control::Segments(Segments {
                    total: 30,
                    filled: 30,
                    fill: BONE,
                    empty: DIM,
                }),
                style(1.0, -5.0, 1.0, -24.0, 98.0, 7.0).anchor(1.0, 0.0),
            ),
        );
        let reloading = text(
            &mut tree,
            overlay,
            "reload",
            right(-151.0, 280.0, 28.0),
            1.9,
            SIGNAL,
            TextAlign::Right,
        );
        let expanded_text = text(
            &mut tree,
            overlay,
            "weapon_slot",
            right(-15.0, 380.0, 20.0),
            1.32,
            DIM,
            TextAlign::Right,
        );
        let expanded_hint = text(
            &mut tree,
            overlay,
            "switch_hint",
            right(-175.0, 380.0, 24.0),
            1.4,
            DIM,
            TextAlign::Right,
        );
        let health_group = panel(
            &mut tree,
            overlay,
            "health_group",
            Style::at(
                UDim2::new(0.0, 25.0, 1.0, -89.0),
                UDim2::pixels(250.0, 80.0),
            ),
            BLACK,
            0.0,
        );
        let _ = text(
            &mut tree,
            health_group,
            "health_caption",
            style(0.0, 0.0, 0.0, 0.0, 180.0, 22.0),
            1.65,
            DIM,
            TextAlign::Left,
        );
        let health_value = text(
            &mut tree,
            health_group,
            "health_value",
            style(0.0, 0.0, 0.0, 25.0, 95.0, 46.0),
            4.1,
            BONE,
            TextAlign::Left,
        );
        let health_bar = tree.add_child(
            health_group,
            GuiNode::new(
                "health_bar",
                Control::ProgressBar(ProgressBar {
                    value: 1.0,
                    fill: BONE,
                    track: DIM,
                }),
                style(0.0, 82.0, 0.0, 39.0, 118.0, 5.0),
            ),
        );
        let damage_bars = std::array::from_fn(|i| {
            let bounds = match i {
                0 => Style::at(UDim2::default(), UDim2::new(1.0, 0.0, 0.0, 7.0)),
                1 => Style::at(
                    UDim2::new(0.0, 0.0, 1.0, -7.0),
                    UDim2::new(1.0, 0.0, 0.0, 7.0),
                ),
                2 => Style::at(UDim2::default(), UDim2::new(0.0, 7.0, 1.0, 0.0)),
                _ => Style::at(
                    UDim2::new(1.0, -7.0, 0.0, 0.0),
                    UDim2::new(0.0, 7.0, 1.0, 0.0),
                ),
            };
            panel(&mut tree, overlay, &format!("damage_{i}"), bounds, RED, 0.0)
        });
        let intro_group = panel(
            &mut tree,
            overlay,
            "intro_group",
            Style::at(
                UDim2::new(0.052, 0.0, 0.72, -33.0),
                UDim2::new(0.9, 0.0, 0.0, 40.0),
            ),
            BLACK,
            0.0,
        );
        panel(
            &mut tree,
            intro_group,
            "intro_accent",
            style(0.0, 0.0, 0.0, 1.0, 2.0, 36.0),
            SIGNAL,
            1.0,
        );
        let intro_location = text(
            &mut tree,
            intro_group,
            "intro_place",
            style(0.0, 10.0, 0.0, 0.0, 1000.0, 28.0),
            3.3,
            BONE,
            TextAlign::Left,
        );
        let intro_time = text(
            &mut tree,
            intro_group,
            "intro_time",
            style(0.0, 10.0, 0.0, 28.0, 1000.0, 12.0),
            1.4,
            DIM,
            TextAlign::Left,
        );
        let end = panel(&mut tree, root, "end", Style::default(), BLACK, 0.75);
        panel(
            &mut tree,
            end,
            "end_top",
            Style::at(UDim2::default(), UDim2::new(1.0, 0.0, 0.07, 0.0)),
            BLACK,
            1.0,
        );
        panel(
            &mut tree,
            end,
            "end_bottom",
            Style::at(
                UDim2::new(0.0, 0.0, 0.93, 0.0),
                UDim2::new(1.0, 0.0, 0.07, 0.0),
            ),
            BLACK,
            1.0,
        );
        panel(
            &mut tree,
            end,
            "end_accent",
            Style::at(
                UDim2::new(0.14, 0.0, 0.35, 0.0),
                UDim2::new(0.0, 4.0, 0.29, 0.0),
            ),
            SIGNAL,
            1.0,
        );
        let end_heading = text(
            &mut tree,
            end,
            "end_heading",
            center(0.35, 0.0, 980.0, 75.0),
            5.5,
            BONE,
            TextAlign::Center,
        );
        let end_sub = text(
            &mut tree,
            end,
            "end_sub",
            center(0.48, 0.0, 1000.0, 36.0),
            2.3,
            SIGNAL,
            TextAlign::Center,
        );
        let end_action = text(
            &mut tree,
            end,
            "end_action",
            center(0.62, 0.0, 1000.0, 35.0),
            2.0,
            BONE,
            TextAlign::Center,
        );
        let end_stats = text(
            &mut tree,
            end,
            "end_stats",
            center(0.74, 0.0, 1100.0, 30.0),
            1.65,
            DIM,
            TextAlign::Center,
        );
        // Browser menu: paused uses a centered 430px m-card, never the
        // full-screen death/debrief treatment. A translucent veil keeps the
        // live port clearly visible behind the modal.
        let pause = panel(
            &mut tree,
            root,
            "paused_veil",
            Style::default(),
            BLACK,
            0.38,
        );
        let pause_card = panel(
            &mut tree,
            pause,
            "paused_card",
            Style::at(UDim2::scale(0.5, 0.5), UDim2::pixels(430.0, 400.0)).anchor(0.5, 0.5),
            BLACK,
            0.975,
        );
        if let Control::Frame(frame) = &mut tree.get_node_mut(pause_card).control {
            frame.border = Some((DIM, 0.55));
        }
        panel(
            &mut tree,
            pause_card,
            "paused_accent",
            Style::at(UDim2::pixels(0.0, 0.0), UDim2::pixels(430.0, 3.0)),
            SIGNAL,
            1.0,
        );
        let pause_kicker_label = text(
            &mut tree,
            pause_card,
            "pause_kicker",
            style(0.0, 26.0, 0.0, 21.0, 376.0, 18.0),
            1.45,
            DIM,
            TextAlign::Left,
        );
        let pause_heading = text(
            &mut tree,
            pause_card,
            "pause_heading",
            style(0.0, 26.0, 0.0, 53.0, 376.0, 57.0),
            6.7,
            BONE,
            TextAlign::Left,
        );
        let pause_hint = text(
            &mut tree,
            pause_card,
            "pause_input",
            style(0.0, 26.0, 0.0, 109.0, 376.0, 22.0),
            1.25,
            DIM,
            TextAlign::Left,
        );
        let buttons = std::array::from_fn(|i| {
            let is_primary = i == 0;
            let labels = ["resume", "settings", "controls", "restart"];
            tree.add_child(
                pause_card,
                GuiNode::new(
                    format!("pause_{}", labels[i]),
                    Control::TextButton(TextButton {
                        label: TextLabel::literal(
                            "",
                            if is_primary { BLACK } else { BONE },
                            if is_primary { 2.3 } else { 1.85 },
                        )
                        .aligned(TextAlign::Center),
                        frame: if is_primary {
                            Frame::new(SIGNAL, 1.0)
                        } else {
                            Frame {
                                color: BLACK,
                                opacity: 0.76,
                                border: Some((DIM, 0.68)),
                            }
                        },
                    }),
                    Style::at(
                        UDim2::pixels(26.0, 147.0 + i as f32 * 58.0),
                        UDim2::pixels(378.0, 50.0),
                    ),
                ),
            )
        });
        let [pause_resume, pause_settings, pause_controls, pause_restart] = buttons;
        // The source settings/controls panel is docked to the RIGHT, not a
        // screen-wide opaque box and not part of the centered pause card.
        let pause_help = panel(
            &mut tree,
            pause,
            "pause_right_panel",
            Style::at(UDim2::scale(1.0, 0.0), UDim2::new(0.0, 440.0, 1.0, 0.0)).anchor(1.0, 0.0),
            BLACK,
            0.975,
        );
        panel(
            &mut tree,
            pause_help,
            "pause_help_accent",
            Style::at(UDim2::pixels(0.0, 0.0), UDim2::pixels(3.0, 720.0)),
            SIGNAL,
            0.82,
        );
        let pause_help_heading = text(
            &mut tree,
            pause_help,
            "pause_help_heading",
            style(0.0, 22.0, 0.0, 65.0, 360.0, 50.0),
            3.8,
            SIGNAL,
            TextAlign::Left,
        );
        let pause_help_body = text(
            &mut tree,
            pause_help,
            "pause_help_text",
            style(0.0, 22.0, 0.0, 145.0, 396.0, 270.0),
            1.7,
            BONE,
            TextAlign::Left,
        );
        let pause_help_close = tree.add_child(
            pause_help,
            GuiNode::new(
                "pause_help_close",
                Control::TextButton(TextButton {
                    label: TextLabel::literal("", BLACK, 1.6).aligned(TextAlign::Center),
                    frame: Frame::new(SIGNAL, 1.0),
                }),
                style(1.0, -18.0, 0.0, 16.0, 100.0, 38.0).anchor(1.0, 0.0),
            ),
        );
        tree.set_visible(pause, false);
        tree.set_visible(pause_help, false);

        Self {
            tree,
            title,
            overlay,
            end,
            pause,
            pause_card,
            pause_kicker_label,
            pause_heading,
            pause_hint,
            pause_resume,
            pause_settings,
            pause_controls,
            pause_restart,
            pause_help,
            pause_help_heading,
            pause_help_body,
            pause_help_close,
            deploy,
            settings_button,
            controls_button,
            title_actions,
            language_button,
            help_panel,
            help_heading,
            help_body,
            help_close,
            panel_mode: None,
            tweens: TweenService::new(),
            last_screen: None,
            last_message: false,
            last_warning: false,
            was_aiming: false,
            subtitle,
            title_text,
            location,
            premise,
            mission,
            movement,
            actions,
            motto,
            objective_group,
            operation,
            objective,
            relay_label,
            counter,
            relay_indicators,
            compass,
            compass_markers,
            crosshair,
            hit_markers,
            markers,
            warning,
            prompt,
            prompt_label,
            prompt_progress,
            message,
            message_label,
            message_speaker,
            message_plates,
            message_continuation,
            ammo,
            reserve,
            weapon,
            ammo_segments,
            reloading,
            expanded_text,
            expanded_hint,
            health_group,
            health_value,
            health_bar,
            damage_bars,
            intro_group,
            intro_location,
            intro_time,
            end_heading,
            end_sub,
            end_action,
            end_stats,
        }
    }
}
