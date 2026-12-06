// objects/Player.js. Step 1d: the sprite and its animations only; movement,
// physics and sounds come in phase 2.

use crate::engine::sprite::{frame_names, Animations, FrameId};
use crate::engine::Engine;

const ATLAS: &str = "girl";
const FPS: f32 = 11.0;
// P2 enables the body with the sprite anchored at its center.
const ANCHOR: (f32, f32) = (0.5, 0.5);

pub struct Player {
    pub x: f32,
    pub y: f32,
    animations: Animations,
}

impl Player {
    pub fn new(x: f32, y: f32) -> Self {
        // Phaser shows an atlas sprite's first frame until an animation plays.
        let mut animations = Animations::new(FrameId::Name("girl-falling1".to_owned()));
        animations.add("idle", frame_names("girl-idle", 1, 3), FPS, true);
        animations.add("right", frame_names("girl-right", 1, 3), FPS, true);
        animations.add("left", frame_names("girl-left", 1, 3), FPS, true);
        animations.add("jump", frame_names("girl-jump", 1, 1), FPS, true);
        animations.add("falling", frame_names("girl-falling", 1, 2), FPS, true);
        Self { x, y, animations }
    }

    pub fn update(&mut self, dt: f32) {
        // Until phase 2 adds movement she just stands, as Player.update does
        // with no input on the ground.
        self.animations.play("idle");
        self.animations.update(dt);
    }

    pub fn render(&self, engine: &mut Engine) -> Result<(), String> {
        engine.draw_frame(ATLAS, self.animations.frame(), (self.x, self.y), ANCHOR)
    }
}
