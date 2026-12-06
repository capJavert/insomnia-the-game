// states/Main.js, the game itself. Placeholder until step 1c: shows the level
// number; Quit returns to the menu.

use super::{Scene, SceneId};
use crate::engine::input::Action;
use crate::engine::text::TextStyle;
use crate::engine::{Engine, GAME_HEIGHT, GAME_WIDTH};

pub struct Main {
    level: u32,
}

impl Main {
    pub fn new(level: u32) -> Self {
        Self { level }
    }
}

impl Scene for Main {
    fn update(&mut self, engine: &mut Engine, _dt: f32) -> Result<Option<SceneId>, String> {
        Ok(engine.input.pressed(Action::Quit).then_some(SceneId::Menu))
    }

    fn render(&mut self, engine: &mut Engine) -> Result<(), String> {
        let center = (GAME_WIDTH as f32 / 2.0, GAME_HEIGHT as f32 / 2.0);
        engine.text.draw(&mut engine.canvas, &format!("... Level {} ...", self.level), &TextStyle::new(60), center, (0.5, 0.5), 1.0)
    }
}
