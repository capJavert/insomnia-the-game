// states/Menu.js: logo and the main menu.

use super::ui::{self, Button, Buttons};
use super::{Scene, SceneId};
use crate::engine::{Engine, GAME_WIDTH};

pub struct Menu {
    buttons: Buttons,
}

impl Menu {
    pub fn new(engine: &mut Engine) -> Result<Self, String> {
        // game.sound.pauseAll(): silence the level's loops when returning here.
        sdl2::mixer::Channel::all().pause();

        let x = GAME_WIDTH as f32 / 2.0;
        let play = Button::new(engine, "Play", x, ui::logo_bottom(engine) + 100.0, Some(SceneId::LevelSelect))?;
        let controls = Button::new(engine, "Controls", x, play.y + play.height + 20.0, Some(SceneId::Controls))?;
        let stats = Button::new(engine, "Achievements", x, controls.y + controls.height + 20.0, Some(SceneId::Stats))?;
        let credits = Button::new(engine, "Credits", x, stats.y + stats.height + 20.0, Some(SceneId::Credits))?;
        let mut buttons = Buttons::new(vec![play, controls, stats, credits]);
        buttons.select(engine.menu_selection);
        Ok(Self { buttons })
    }
}

impl Scene for Menu {
    fn update(&mut self, engine: &mut Engine, _dt: f32) -> Result<Option<SceneId>, String> {
        let next = self.buttons.update(engine);
        if let Some(selected) = next {
            engine.menu_selection = selected;
        }
        Ok(next)
    }

    fn render(&mut self, engine: &mut Engine) -> Result<(), String> {
        ui::draw_logo(engine)?;
        self.buttons.render(engine)
    }
}
