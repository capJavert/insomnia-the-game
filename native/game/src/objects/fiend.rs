// Fiend.js: the ground shadow's lurk, attack and cooldown.

use sdl2::rect::FRect;

use crate::engine::sprite::{Animations, FrameId, frame_names};
use crate::engine::Engine;

pub const ATLAS: &str = "shadow-hand";
pub const INITIAL_FRAME: &str = "shadow-hand-high-atk1";
const HIT_RADIUS: f64 = 160.0;
const LURK_DISTANCE: f64 = 600.0;

enum Attack {
    Ready,
    Pending,
    Cooldown(f32),
    Trapped(f32),
    Gone,
}

pub struct Fiend {
    scale: f32,
    poses: Animations,
    attack: Attack,
}

impl Fiend {
    pub fn new(scale: f32) -> Self {
        let mut poses = Animations::new(FrameId::Name(INITIAL_FRAME.to_owned()));
        poses.add("idle", frame_names("shadow-hand-idle", 1, 9), 6.0, true);
        poses.add("high-lurk", frame_names("shadow-hand-high-atk", 1, 1), 1.0, true);
        poses.add("low-lurk", frame_names("shadow-hand-low-atk", 1, 1), 1.0, true);
        poses.add("high-hit", frame_names("shadow-hand-high-atk", 3, 3), 1.0, true);
        poses.add("low-hit", frame_names("shadow-hand-low-atk", 2, 2), 1.0, true);
        Self { scale, poses, attack: Attack::Ready }
    }

    pub fn radius(&self) -> f64 {
        HIT_RADIUS * f64::from(self.scale)
    }

    /// The broadphase queues the attack; both sprites react on the next update.
    pub fn queue_attack(&mut self) -> bool {
        if matches!(self.attack, Attack::Ready) {
            self.attack = Attack::Pending;
            true
        } else {
            // forceHit's cooldown gates its animation/sound, while
            // Main.handleContact may still flag player damage.
            !self.trapped()
        }
    }

    pub fn trap_hit(&mut self) {
        if !matches!(self.attack, Attack::Trapped(_) | Attack::Gone) {
            self.poses.play("low-hit");
            self.attack = Attack::Trapped(0.0);
        }
    }

    pub fn trapped(&self) -> bool {
        matches!(self.attack, Attack::Trapped(_) | Attack::Gone)
    }

    /// Returns true on the tick the attack sound should play.
    pub fn update(&mut self, dt: f32, distance: f64, jumping: bool) -> bool {
        match self.attack {
            Attack::Trapped(elapsed) => {
                self.attack = if elapsed + dt >= 0.5 { Attack::Gone } else { Attack::Trapped(elapsed + dt) };
                return false;
            }
            Attack::Gone => return false,
            Attack::Pending => {
                self.poses.play(if jumping { "high-hit" } else { "low-hit" });
                self.attack = Attack::Cooldown(1.0);
                return true;
            }
            Attack::Cooldown(remaining) if remaining > dt => {
                self.attack = Attack::Cooldown(remaining - dt);
                return false;
            }
            _ => self.attack = Attack::Ready,
        }
        let pose = if jumping {
            "high-lurk"
        } else if distance < LURK_DISTANCE {
            "low-lurk"
        } else {
            "idle"
        };
        self.poses.play(pose);
        self.poses.update(dt);
        false
    }

    pub fn half_width(&self, engine: &Engine) -> f64 {
        f64::from(engine.assets.frame(ATLAS, self.poses.frame()).width()) * f64::from(self.scale) / 2.0
    }

    pub fn render(&self, engine: &mut Engine, x: f64, y: f64) -> Result<(), String> {
        let alpha = match self.attack {
            Attack::Gone => return Ok(()),
            Attack::Trapped(elapsed) => (255.0 * (1.0 - elapsed / 0.5)).round() as u8,
            _ => u8::MAX,
        };
        let src = engine.assets.frame(ATLAS, self.poses.frame());
        let w = src.width() as f32 * self.scale;
        let h = src.height() as f32 * self.scale;
        let dst = FRect::new(x as f32 - w / 2.0, y as f32 - h / 2.0, w, h);
        engine.assets.set_alpha(ATLAS, alpha);
        let result = engine.canvas.copy_f(engine.assets.texture(ATLAS), src, dst);
        engine.assets.set_alpha(ATLAS, u8::MAX);
        result
    }
}
