// Phaser states (src/states/*.js) as scenes. Boot.js only configured scaling,
// which main.rs does, so it has no scene.

mod controls;
mod credits;
mod level_select;
mod main;
mod menu;
mod preload;
mod stats;
mod ui;

use crate::engine::Engine;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SceneId {
    Menu,
    LevelSelect,
    Controls,
    Stats,
    Credits,
    /// The game itself, for level 1..=LAST_LEVEL (game.lvlId on web).
    Main(u32),
}

impl SceneId {
    /// Parses a --scene argument.
    pub fn parse(name: &str, level: u32) -> Option<Self> {
        Some(match name {
            "menu" => Self::Menu,
            "levels" => Self::LevelSelect,
            "controls" => Self::Controls,
            "stats" => Self::Stats,
            "credits" => Self::Credits,
            "main" => Self::Main(level),
            _ => return None,
        })
    }
}

pub trait Scene {
    /// Advances the scene by `dt` seconds; returning a scene id switches to it.
    fn update(&mut self, engine: &mut Engine, dt: f32) -> Result<Option<SceneId>, String>;
    fn render(&mut self, engine: &mut Engine) -> Result<(), String>;
}

/// The first scene: loads assets, then switches to `next` (Menu, as on web).
pub fn preload(next: SceneId) -> Box<dyn Scene> {
    Box::new(preload::Preload::new(next))
}

pub fn create(id: SceneId, engine: &mut Engine) -> Result<Box<dyn Scene>, String> {
    engine.text.clear();
    Ok(match id {
        SceneId::Menu => Box::new(menu::Menu::new(engine)?),
        SceneId::LevelSelect => Box::new(level_select::LevelSelect::new(engine)?),
        SceneId::Controls => Box::new(controls::Controls::new(engine)?),
        SceneId::Stats => Box::new(stats::Stats::new(engine)?),
        SceneId::Credits => Box::new(credits::Credits::new(engine)?),
        SceneId::Main(level) => Box::new(main::Main::new(engine, level)?),
    })
}
