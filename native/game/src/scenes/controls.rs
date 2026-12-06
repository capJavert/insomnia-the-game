// states/Controls.js: control reference. Desktop keeps the web text; Vita
// lists its buttons instead.

use super::ui::{self, Button, Buttons};
use super::{Scene, SceneId};
use crate::engine::input::Action;
use crate::engine::{Engine, GAME_WIDTH};

#[cfg(not(target_os = "vita"))]
const LINES: [&str; 4] = [
    "Movement: Cursors <Left>, <Right>",
    "Jump: Cursor <Up>",
    "Interact with objects: Hold <A>",
    "Quit game <ESC>",
];
#[cfg(target_os = "vita")]
const LINES: [&str; 4] = [
    "Movement: D-pad <Left>, <Right>",
    "Jump: D-pad <Up> or <Cross>",
    "Interact with objects: Hold <Square>",
    "Quit game <Start>",
];

pub struct Controls {
    buttons: Buttons,
}

impl Controls {
    pub fn new(engine: &mut Engine) -> Result<Self, String> {
        let x = GAME_WIDTH as f32 / 2.0;
        let back = Button::new(engine, "Back", x, ui::logo_bottom(engine) + 100.0, Some(SceneId::Menu))?;
        let mut y = back.y + back.height + 40.0;
        let mut buttons = vec![back];
        for line in LINES {
            let label = Button::new(engine, line, x, y, None)?;
            y = label.y + label.height + 20.0;
            buttons.push(label);
        }
        Ok(Self { buttons: Buttons::new(buttons) })
    }
}

impl Scene for Controls {
    fn update(&mut self, engine: &mut Engine, _dt: f32) -> Result<Option<SceneId>, String> {
        if engine.input.pressed(Action::Back) {
            return Ok(Some(SceneId::Menu));
        }
        Ok(self.buttons.update(engine))
    }

    fn render(&mut self, engine: &mut Engine) -> Result<(), String> {
        ui::draw_logo(engine)?;
        self.buttons.render(engine)
    }
}
