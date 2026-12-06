// states/Stats.js ("Achievements"): best progress per level, "/" if never played.

use super::ui::{self, Button, Buttons};
use super::{Scene, SceneId};
use crate::engine::input::Action;
use crate::engine::{Engine, GAME_WIDTH};

pub struct Stats {
    buttons: Buttons,
}

impl Stats {
    pub fn new(engine: &mut Engine) -> Result<Self, String> {
        let label = |engine: &Engine, level: u32| match engine.save.score(level) {
            Some(score) => format!("Level {level}: {score}"),
            None => format!("Level {level}: /"),
        };

        let x = GAME_WIDTH as f32 / 2.0;
        let back = Button::new(engine, "Back", x, ui::logo_bottom(engine) + 100.0, Some(SceneId::Menu))?;
        let row1 = back.y + back.height + 20.0;
        let level1 = Button::new(engine, &label(engine, 1), x - 200.0, row1, None)?;
        let level2 = Button::new(engine, &label(engine, 2), x + 200.0, row1, None)?;
        let row2 = level1.y + level1.height + 20.0;
        let level3 = Button::new(engine, &label(engine, 3), x - 200.0, row2, None)?;
        let level4 = Button::new(engine, &label(engine, 4), x + 200.0, row2, None)?;
        let row3 = level3.y + level3.height + 20.0;
        let level5 = Button::new(engine, &label(engine, 5), x, row3, None)?;
        Ok(Self { buttons: Buttons::new(vec![back, level1, level2, level3, level4, level5]) })
    }
}

impl Scene for Stats {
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
