// Maps keyboard, Vita buttons and pointer (mouse / touch) onto game actions.
//
// Web controls (states/Controls.js): arrows move, Up jumps, hold A to interact,
// ESC quits. Vita: D-pad moves, Cross confirms/jumps, Square interacts,
// Circle goes back, Start quits.

use std::collections::HashSet;

use sdl2::controller::{Button, GameController};
use sdl2::event::{Event, WindowEvent};
use sdl2::keyboard::Keycode;
use sdl2::mouse::MouseButton;
use sdl2::GameControllerSubsystem;

use super::Screen;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Action {
    Left,
    Right,
    Up,
    Down,
    Confirm,
    Back,
    Interact,
    Quit,
    /// Dev builds: toggles the performance overlay.
    #[cfg(feature = "dev")]
    Debug,
}

impl Action {
    /// Parses a --input script entry.
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "left" => Self::Left,
            "right" => Self::Right,
            "up" => Self::Up,
            "down" => Self::Down,
            "confirm" => Self::Confirm,
            "back" => Self::Back,
            "interact" => Self::Interact,
            "quit" => Self::Quit,
            #[cfg(feature = "dev")]
            "debug" => Self::Debug,
            _ => return None,
        })
    }
}

// SDL_TOUCH_MOUSEID: mouse events SDL synthesizes from touch, which we
// already handle as finger events.
const TOUCH_MOUSE_ID: u32 = u32::MAX;

pub struct Input {
    controllers: GameControllerSubsystem,
    screen: Screen,
    open: Vec<GameController>,
    held: HashSet<Action>,
    pressed: HashSet<Action>,
    scripted: HashSet<Action>,
    /// Taps / clicks pending the next update, in game coordinates.
    pub taps: Vec<(i32, i32)>,
    /// Last mouse position in game coordinates, for menu hover on desktop.
    pub pointer: Option<(i32, i32)>,
}

impl Input {
    pub fn new(controllers: GameControllerSubsystem, screen: Screen) -> Self {
        Self {
            controllers,
            screen,
            open: Vec::new(),
            held: HashSet::new(),
            pressed: HashSet::new(),
            scripted: HashSet::new(),
            taps: Vec::new(),
            pointer: None,
        }
    }

    pub fn finish_update(&mut self) {
        self.pressed.clear();
        self.scripted.clear();
        self.taps.clear();
    }

    pub fn held(&self, action: Action) -> bool {
        self.held.contains(&action) || self.scripted.contains(&action)
    }

    pub fn pressed(&self, action: Action) -> bool {
        self.pressed.contains(&action)
    }

    /// A one-update press from a --input script (not held).
    pub fn inject(&mut self, action: Action) {
        self.pressed.insert(action);
        self.scripted.insert(action);
    }

    fn clear_held(&mut self) {
        self.held.clear();
        self.pressed.clear();
        self.scripted.clear();
        self.taps.clear();
        self.pointer = None;
    }

    fn press(&mut self, actions: &[Action]) {
        for &action in actions {
            self.held.insert(action);
            self.pressed.insert(action);
        }
    }

    fn release(&mut self, actions: &[Action]) {
        for action in actions {
            self.held.remove(action);
        }
    }

    pub fn handle(&mut self, event: &Event) {
        match *event {
            // Sent for every controller present at startup too; on Vita the
            // built-in buttons are controller 0.
            Event::ControllerDeviceAdded { which, .. } => {
                if let Ok(controller) = self.controllers.open(which) {
                    self.open.push(controller);
                }
            }
            Event::Window { win_event: WindowEvent::FocusLost, .. } => self.clear_held(),
            Event::ControllerDeviceRemoved { which, .. } => {
                self.open.retain(|controller| controller.instance_id() != which);
                self.clear_held();
            }
            Event::KeyDown { keycode: Some(key), repeat: false, .. } => self.press(key_actions(key)),
            Event::KeyUp { keycode: Some(key), .. } => self.release(key_actions(key)),
            Event::ControllerButtonDown { button, .. } => self.press(button_actions(button)),
            Event::ControllerButtonUp { button, .. } => self.release(button_actions(button)),
            Event::MouseMotion { which, x, y, .. } if which != TOUCH_MOUSE_ID => {
                self.pointer = Some((x, y));
            }
            Event::MouseButtonDown { which, mouse_btn: MouseButton::Left, x, y, .. } if which != TOUCH_MOUSE_ID => {
                self.taps.push((x, y));
            }
            // Finger coordinates are normalized to the touch panel, which covers
            // the whole screen; map them into the centered game area. (Mouse
            // events arrive already relative to it: SDL converts them using
            // the renderer's viewport.)
            Event::FingerDown { x, y, .. } => {
                let area = self.screen.game_area();
                let x = x * self.screen.width as f32 - area.x() as f32;
                let y = y * self.screen.height as f32 - area.y() as f32;
                self.taps.push((x as i32, y as i32));
            }
            _ => {}
        }
    }
}

fn key_actions(key: Keycode) -> &'static [Action] {
    match key {
        Keycode::Left => &[Action::Left],
        Keycode::Right => &[Action::Right],
        Keycode::Up => &[Action::Up],
        Keycode::Down => &[Action::Down],
        Keycode::Return | Keycode::Space => &[Action::Confirm],
        Keycode::Backspace => &[Action::Back],
        Keycode::A => &[Action::Interact],
        Keycode::Escape => &[Action::Quit, Action::Back],
        #[cfg(feature = "dev")]
        Keycode::F3 => &[Action::Debug],
        _ => &[],
    }
}

fn button_actions(button: Button) -> &'static [Action] {
    match button {
        Button::DPadLeft => &[Action::Left],
        Button::DPadRight => &[Action::Right],
        Button::DPadUp => &[Action::Up],
        Button::DPadDown => &[Action::Down],
        // SDL's A/B/X are the bottom/right/left face buttons: Cross, Circle, Square.
        Button::A => &[Action::Confirm],
        Button::B => &[Action::Back],
        Button::X => &[Action::Interact],
        Button::Start => &[Action::Quit],
        // Triangle
        #[cfg(feature = "dev")]
        Button::Y => &[Action::Debug],
        _ => &[],
    }
}
