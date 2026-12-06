// objects/MenuButton.js: centered text labels, optionally clickable. The web
// build makes the hovered label bold; here the D-pad focus does the same, and
// mouse hover / touch taps work like clicks on web.

use super::SceneId;
use crate::engine::input::Action;
use crate::engine::text::TextStyle;
use crate::engine::Engine;

const SIZE: u16 = 48;
const DISABLED_ALPHA: f32 = 0.4;

pub struct Button {
    pub label: String,
    pub x: f32,
    pub y: f32,
    /// Size captured at creation with the normal weight, as MenuButton does.
    pub width: f32,
    pub height: f32,
    pub action: Option<SceneId>,
    pub enabled: bool,
}

impl Button {
    pub fn new(engine: &mut Engine, label: &str, x: f32, y: f32, action: Option<SceneId>) -> Result<Self, String> {
        let (width, height) = engine.text.measure(label, &TextStyle::new(SIZE))?;
        Ok(Self { label: label.to_owned(), x, y, width, height, action, enabled: true })
    }

    /// MenuButton.disable: dimmed and no longer clickable.
    pub fn disable(&mut self) {
        self.enabled = false;
    }

    fn selectable(&self) -> bool {
        self.enabled && self.action.is_some()
    }

    fn contains(&self, (x, y): (i32, i32)) -> bool {
        let (x, y) = (x as f32, y as f32);
        (x - self.x).abs() <= self.width / 2.0 && (y - self.y).abs() <= self.height / 2.0
    }
}

pub struct Buttons {
    pub items: Vec<Button>,
    focus: Option<usize>,
}

impl Buttons {
    pub fn new(items: Vec<Button>) -> Self {
        let focus = items.iter().position(Button::selectable);
        Self { items, focus }
    }

    pub fn select(&mut self, action: SceneId) {
        if let Some(index) = self.items.iter().position(|button| button.selectable() && button.action == Some(action)) {
            self.focus = Some(index);
        }
    }

    /// Moves focus by `step` through selectable buttons in creation order.
    fn step(&mut self, step: isize) {
        let selectable: Vec<usize> = (0..self.items.len()).filter(|&i| self.items[i].selectable()).collect();
        if selectable.is_empty() {
            return;
        }
        let next = match self.focus.and_then(|f| selectable.iter().position(|&i| i == f)) {
            Some(at) => (at as isize + step).rem_euclid(selectable.len() as isize) as usize,
            None => 0,
        };
        self.focus = Some(selectable[next]);
    }

    /// Handles input; returns the action of a button that was activated.
    pub fn update(&mut self, engine: &Engine) -> Option<SceneId> {
        let input = &engine.input;
        if input.pressed(Action::Up) || input.pressed(Action::Left) {
            self.step(-1);
        }
        if input.pressed(Action::Down) || input.pressed(Action::Right) {
            self.step(1);
        }
        if input.pressed(Action::Confirm) {
            if let Some(focus) = self.focus {
                return self.items[focus].action;
            }
        }
        input.taps.iter().find_map(|&tap| self.items.iter().find(|b| b.selectable() && b.contains(tap))).and_then(|b| b.action)
    }

    pub fn render(&mut self, engine: &mut Engine) -> Result<(), String> {
        let hovered = engine.input.pointer;
        for (i, button) in self.items.iter().enumerate() {
            let highlighted = button.selectable() && (self.focus == Some(i) || hovered.is_some_and(|p| button.contains(p)));
            let style = TextStyle { bold: highlighted, ..TextStyle::new(SIZE) };
            let alpha = if button.enabled { 1.0 } else { DISABLED_ALPHA };
            engine.text.draw(&mut engine.canvas, &button.label, &style, (button.x, button.y), (0.5, 0.5), alpha)?;
        }
        Ok(())
    }
}

/// Menu.js / LevelSelect.js / Controls.js / Stats.js all put the logo at
/// (width/2, 140), scaled 0.5 with anchor (0.5, 0); returns the y below it.
pub const LOGO_Y: f32 = 140.0;
pub const LOGO_SCALE: f32 = 0.5;

pub fn logo_bottom(engine: &Engine) -> f32 {
    LOGO_Y + engine.assets.texture("logo").query().height as f32 * LOGO_SCALE
}

pub fn draw_logo(engine: &mut Engine) -> Result<(), String> {
    engine.draw_image("logo", (crate::engine::GAME_WIDTH as f32 / 2.0, LOGO_Y), (0.5, 0.0), LOGO_SCALE)
}
