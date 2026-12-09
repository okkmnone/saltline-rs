//! Platform input state independent of widgets, UI layout and game-specific controls.
use std::collections::HashSet;

use winit::{
    event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent},
    keyboard::{KeyCode, PhysicalKey},
};

/// One input event delivered in the current frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InputEvent {
    Key { code: KeyCode, pressed: bool },
    MouseButton { button: MouseButton, pressed: bool },
    PointerMoved { x: f32, y: f32 },
    Wheel { delta: f32 },
}

/// Roblox-style UserInputService for native Win32/winit keyboard and mouse input.
/// Mouse positions are physical pixels; the retained UI performs DPI conversion.
#[derive(Clone, Debug, Default)]
pub struct UserInputService {
    held: HashSet<KeyCode>,
    pressed: HashSet<KeyCode>,
    mouse_down: HashSet<MouseButton>,
    mouse_pressed: HashSet<MouseButton>,
    position: (f32, f32),
    wheel: f32,
    focused: bool,
    events: Vec<InputEvent>,
}
impl UserInputService {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn event(&mut self, event: &WindowEvent) {
        match event {
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(key) = event.physical_key {
                    self.set_key(key, event.state == ElementState::Pressed);
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.position = (position.x as f32, position.y as f32);
                self.events.push(InputEvent::PointerMoved {
                    x: self.position.0,
                    y: self.position.1,
                });
            }
            WindowEvent::MouseInput { state, button, .. } => {
                self.set_mouse(*button, *state == ElementState::Pressed);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let amount = match delta {
                    MouseScrollDelta::LineDelta(_, v) => *v,
                    MouseScrollDelta::PixelDelta(p) => (p.y / 32.0) as f32,
                };
                if amount.is_finite() {
                    self.wheel += amount;
                    self.events.push(InputEvent::Wheel { delta: amount });
                }
            }
            WindowEvent::Focused(value) => {
                self.focused = *value;
                if !value {
                    self.clear();
                }
            }
            _ => {}
        }
    }

    pub fn set_key(&mut self, code: KeyCode, down: bool) {
        if down && self.held.insert(code) {
            self.pressed.insert(code);
            self.events.push(InputEvent::Key {
                code,
                pressed: true,
            });
        } else if !down && self.held.remove(&code) {
            self.events.push(InputEvent::Key {
                code,
                pressed: false,
            });
        }
    }

    pub fn set_mouse(&mut self, button: MouseButton, down: bool) {
        if down && self.mouse_down.insert(button) {
            self.mouse_pressed.insert(button);
            self.events.push(InputEvent::MouseButton {
                button,
                pressed: true,
            });
        } else if !down && self.mouse_down.remove(&button) {
            self.events.push(InputEvent::MouseButton {
                button,
                pressed: false,
            });
        }
    }

    /// Used by deterministic input/replay fixtures without OS window events.
    pub fn set_pointer(&mut self, x: f32, y: f32) {
        if x.is_finite() && y.is_finite() {
            self.position = (x, y);
            self.events.push(InputEvent::PointerMoved { x, y });
        }
    }

    pub fn focused(&self) -> bool {
        self.focused
    }

    pub fn key_down(&self, key: KeyCode) -> bool {
        self.held.contains(&key)
    }

    pub fn key_pressed(&self, key: KeyCode) -> bool {
        self.pressed.contains(&key)
    }

    pub fn mouse_down(&self, button: MouseButton) -> bool {
        self.mouse_down.contains(&button)
    }

    pub fn mouse_pressed(&self, button: MouseButton) -> bool {
        self.mouse_pressed.contains(&button)
    }

    pub fn pointer(&self) -> (f32, f32) {
        self.position
    }

    pub fn wheel(&self) -> f32 {
        self.wheel
    }

    pub fn events(&self) -> &[InputEvent] {
        &self.events
    }

    pub fn end_frame(&mut self) {
        self.pressed.clear();
        self.mouse_pressed.clear();
        self.wheel = 0.0;
        self.events.clear();
    }

    pub fn clear(&mut self) {
        self.held.clear();
        self.pressed.clear();
        self.mouse_down.clear();
        self.mouse_pressed.clear();
        self.wheel = 0.0;
        self.events.clear();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn key_mouse_pointer_have_frame_stable_edges_and_focus_clear() {
        let mut service = UserInputService::new();
        service.set_key(KeyCode::KeyL, true);
        service.set_key(KeyCode::KeyL, true);
        service.set_mouse(MouseButton::Left, true);
        service.set_pointer(300.0, 220.0);
        assert_eq!(service.events().len(), 3);
        assert_eq!(service.pointer(), (300.0, 220.0));
        assert!(service.key_pressed(KeyCode::KeyL));
        assert!(service.mouse_pressed(MouseButton::Left));
        service.end_frame();
        assert!(service.key_down(KeyCode::KeyL));
        assert!(!service.key_pressed(KeyCode::KeyL));
        assert!(service.mouse_down(MouseButton::Left));
        service.set_mouse(MouseButton::Left, false);
        service.clear();
        assert!(!service.mouse_down(MouseButton::Left));
        assert!(!service.key_down(KeyCode::KeyL));
    }
}
