//! Frame-stable input snapshots, platform-independent game controls.
use crate::input::UserInputService;
use std::collections::HashSet;
use winit::{
    event::{ElementState, MouseButton, WindowEvent},
    keyboard::{KeyCode, PhysicalKey},
};

#[derive(Debug, Default, Clone)]
pub struct Input {
    held: HashSet<KeyCode>,
    pressed: HashSet<KeyCode>,
    pub look: (f32, f32),
    pub primary: bool,
    pub secondary: bool,
    pub primary_pressed: bool,
    pub focused: bool,
    service: UserInputService,
}

impl Input {
    pub fn event(&mut self, event: &WindowEvent) {
        self.service.event(event);
        match event {
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    self.set_key(code, event.state == ElementState::Pressed);
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if *button == MouseButton::Left {
                    self.primary_pressed |= *state == ElementState::Pressed;
                    self.primary = *state == ElementState::Pressed;
                }
                if *button == MouseButton::Right {
                    self.secondary = *state == ElementState::Pressed;
                }
            }
            WindowEvent::Focused(focused) => {
                self.focused = *focused;
                if !focused {
                    self.clear();
                }
            }
            _ => {}
        }
    }
    /// Inject keyboard state for deterministic replay and automated gameplay tests.
    pub fn set_key(&mut self, code: KeyCode, down: bool) {
        self.service.set_key(code, down);
        if down {
            if !self.held.contains(&code) {
                self.pressed.insert(code);
            }
            self.held.insert(code);
        } else {
            self.held.remove(&code);
        }
    }
    pub fn held(&self, key: KeyCode) -> bool {
        self.held.contains(&key)
    }
    pub fn pressed(&self, key: KeyCode) -> bool {
        self.pressed.contains(&key)
    }
    pub fn mouse_motion(&mut self, dx: f64, dy: f64) {
        self.look.0 += dx as f32;
        self.look.1 += dy as f32;
    }
    /// Access the Roblox-style input service owned by this platform snapshot.
    pub fn get_user_input_service(&self) -> &UserInputService {
        &self.service
    }
    pub fn get_user_input_service_mut(&mut self) -> &mut UserInputService {
        &mut self.service
    }
    pub fn end_frame(&mut self) {
        self.service.end_frame();
        self.look = (0.0, 0.0);
        self.pressed.clear();
        self.primary_pressed = false;
    }
    pub(super) fn collect_for_fixed_step(&mut self, current: &Self) {
        self.held.clone_from(&current.held);
        self.pressed.extend(&current.pressed);
        self.look.0 += current.look.0;
        self.look.1 += current.look.1;
        self.primary = current.primary;
        self.secondary = current.secondary;
        self.primary_pressed |= current.primary_pressed;
        self.focused = current.focused;
        self.service.clone_from(&current.service);
    }
    pub fn clear(&mut self) {
        self.service.clear();
        self.held.clear();
        self.pressed.clear();
        self.primary = false;
        self.primary_pressed = false;
        self.secondary = false;
        self.look = (0.0, 0.0);
    }
}
