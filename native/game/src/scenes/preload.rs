// states/Preload.js: loads every asset, showing "... Loading N% ..." meanwhile.

use std::time::{Duration, Instant};

use super::{Scene, SceneId};
use crate::engine::assets::AssetSpec::{self, *};
use crate::engine::text::TextStyle;
use crate::engine::{Engine, GAME_HEIGHT, GAME_WIDTH};

// Same keys and files as Preload.js, in the same order.
const ASSETS: &[AssetSpec] = &[
    // sounds
    Audio { key: "background-rain", path: "sounds/background-rain.mp3" },
    Audio { key: "background-wind", path: "sounds/background-wind.mp3" },
    Audio { key: "fiend-hit", path: "sounds/fiend-hit.mp3" },
    Audio { key: "flying-shadow-idle", path: "sounds/flying-shadow-idle.mp3" },
    Audio { key: "girl-drop", path: "sounds/girl-drop.mp3" },
    Audio { key: "girl-move", path: "sounds/girl-move.mp3" },
    Audio { key: "girl-boost", path: "sounds/girl-boost.mp3" },
    Audio { key: "orb-collect", path: "sounds/orb-collect.mp3" },
    // menu images
    Image { key: "logo", path: "menu/logo.png" },
    // character
    Spritesheet { key: "girl-dummy-sprite", path: "girl-dummy-sprite.png", frame_width: 169, frame_height: 180 },
    Atlas { key: "girl", image: "girl.png", data: "girl.json" },
    Spritesheet { key: "hair", path: "hair.png", frame_width: 161, frame_height: 177 },
    Spritesheet { key: "hair-moving", path: "hair-moving.png", frame_width: 218, frame_height: 177 },
    Spritesheet { key: "hair-falling", path: "hair-falling.png", frame_width: 101, frame_height: 135 },
    // backgrounds
    Image { key: "background-mid-lvl1", path: "backgrounds/background-mid-lvl1.png" },
    Image { key: "background-mid-lvl2", path: "backgrounds/background-mid-lvl2.png" },
    Image { key: "background-mid-lvl3", path: "backgrounds/background-mid-lvl3.png" },
    Image { key: "background-mid-lvl4", path: "backgrounds/background-mid-lvl4.png" },
    Image { key: "background-mid-lvl5", path: "backgrounds/background-mid-lvl5.png" },
    Image { key: "background-bottom", path: "backgrounds/background-bottom.png" },
    // game objects
    Spritesheet { key: "rock", path: "objects/rock.png", frame_width: 456, frame_height: 469 },
    Physics { key: "rock-physics", path: "objects/rock-physics.json" },
    Spritesheet { key: "orb", path: "objects/orb.png", frame_width: 90, frame_height: 90 },
    Spritesheet { key: "ground-trap", path: "objects/ground-trap.png", frame_width: 222, frame_height: 41 },
    Spritesheet { key: "spikes", path: "objects/spikes.png", frame_width: 391, frame_height: 244 },
    Spritesheet { key: "pond", path: "objects/pond.png", frame_width: 250, frame_height: 400 },
    Spritesheet { key: "puzzle-obstacle", path: "objects/puzzle-obstacle.png", frame_width: 250, frame_height: 600 },
    // fiends
    Atlas { key: "shadow-hand", image: "shadow-hand.png", data: "shadow-hand.json" },
    Atlas { key: "flying-shadow", image: "flying-shadow.png", data: "flying-shadow.json" },
    // fx
    Image { key: "sun", path: "sun.png" },
    Image { key: "moon", path: "moon.png" },
];

// Load in slices so the progress text keeps updating.
const FRAME_BUDGET: Duration = Duration::from_millis(12);

pub struct Preload {
    loaded: usize,
    then: SceneId,
}

impl Preload {
    pub fn new(then: SceneId) -> Self {
        Self { loaded: 0, then }
    }
}

impl Scene for Preload {
    fn update(&mut self, engine: &mut Engine, _dt: f32) -> Result<Option<SceneId>, String> {
        let started = Instant::now();
        while self.loaded < ASSETS.len() {
            engine.assets.load(&ASSETS[self.loaded])?;
            self.loaded += 1;
            if started.elapsed() >= FRAME_BUDGET {
                break;
            }
        }
        Ok((self.loaded == ASSETS.len()).then_some(self.then))
    }

    fn render(&mut self, engine: &mut Engine) -> Result<(), String> {
        let progress = self.loaded * 100 / ASSETS.len();
        engine.text.draw(
            &mut engine.canvas,
            &format!("... Loading {progress}% ..."),
            &TextStyle::new(60),
            (GAME_WIDTH as f32 / 2.0, GAME_HEIGHT as f32 / 2.0),
            (0.5, 0.5),
            1.0,
        )
    }
}
