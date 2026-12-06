// states/LevelSelect.js: levels above the saved progress are disabled.

use super::ui::{self, Button, Buttons};
use super::{Scene, SceneId};
use crate::engine::input::Action;
use crate::engine::{Engine, GAME_WIDTH};
use crate::LAST_LEVEL;

pub struct LevelSelect {
    buttons: Buttons,
}

impl LevelSelect {
    pub fn new(engine: &mut Engine) -> Result<Self, String> {
        let progress = match engine.save.progress() {
            Some(progress) => progress,
            None => {
                engine.save.set_progress(1);
                1
            }
        };

        let x = GAME_WIDTH as f32 / 2.0;
        let back = Button::new(engine, "Back", x, ui::logo_bottom(engine) + 100.0, Some(SceneId::Menu))?;
        let row1 = back.y + back.height + 40.0;
        let level1 = Button::new(engine, "Level 1", x - 110.0, row1, Some(SceneId::Main(1)))?;
        let row2 = level1.y + level1.height + 20.0;
        let level2 = Button::new(engine, "Level 2", x + 110.0, row1, Some(SceneId::Main(2)))?;
        let level3 = Button::new(engine, "Level 3", x - 110.0, row2, Some(SceneId::Main(3)))?;
        let level4 = Button::new(engine, "Level 4", x + 110.0, row2, Some(SceneId::Main(4)))?;
        let row3 = level3.y + level3.height + 20.0;
        let level5 = Button::new(engine, "Level 5", x, row3, Some(SceneId::Main(5)))?;

        let mut buttons = vec![back, level1, level2, level3, level4, level5];
        for level in 1..=LAST_LEVEL {
            if progress < level {
                buttons[level as usize].disable();
            }
        }
        let mut buttons = Buttons::new(buttons);
        // Completing the final level saves LAST_LEVEL + 1 as progress.
        let selected_level = if (1..=LAST_LEVEL).contains(&progress) { progress } else { 1 };
        buttons.select(SceneId::Main(selected_level));
        Ok(Self { buttons })
    }
}

impl Scene for LevelSelect {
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
