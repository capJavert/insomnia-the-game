// objects/Weather.js: rain particles and the fog overlay.

use sdl2::pixels::Color;
use sdl2::rect::{FPoint, FRect, Rect};
use sdl2::render::BlendMode;

use crate::engine::rng::Rng;
use crate::engine::tween::Tween;
use crate::engine::{Engine, GAME_HEIGHT, GAME_WIDTH};

const RAIN_TEXTURE: &str = "rain-particle";

// addRain: an emitter at (world.centerX, -300) as wide as the world (x from
// -1024 to 1920), rotated 10 degrees as a whole. Particles are 15x50
// #9cc9de rects scaled 0.1-0.3 with Arcade gravity 100, living 1.6 s.
// Frequency is 5 ms but Phaser emits at most one particle per frame, so at
// 60 fps it is 60 per second (~97 on screen, as measured in Chrome).
const EMITTER: (f32, f32) = (448.0, -300.0);
const EMITTER_LEFT: f32 = -1024.0;
const EMITTER_RIGHT: f32 = 1920.0;
const ANGLE_DEGREES: f32 = 10.0;
const PER_SECOND: f32 = 60.0;
const LIFESPAN: f32 = 1.6;
const GRAVITY: f32 = 100.0;
const SPEED_X: (f32, f32) = (-400.0, -200.0);
const SPEED_Y: (f32, f32) = (600.0, 1000.0);
const SCALE: (f32, f32) = (0.1, 0.3);
const SIZE: (f32, f32) = (15.0, 50.0);
const MAX_PARTICLES: usize = 400;

// addFog: full-screen #b2ddc8 tweened from alpha 0 to 0.3 over 6 s.
const FOG_COLOR: Color = Color::RGB(0xb2, 0xdd, 0xc8);
const FOG_ALPHA: f32 = 0.3;
const FOG_FADE: f32 = 6.0;

struct Drop {
    // Position and velocity in the emitter's local (unrotated) space.
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    scale: f32,
    age: f32,
}

pub struct Weather {
    rng: Rng,
    drops: Vec<Drop>,
    spawn_timer: f32,
    fog: Option<Tween>,
}

impl Weather {
    pub fn new(engine: &mut Engine, fog: bool) -> Result<Self, String> {
        engine.assets.insert_solid(RAIN_TEXTURE, SIZE.0 as u32, SIZE.1 as u32, Color::RGB(0x9c, 0xc9, 0xde))?;
        Ok(Self {
            rng: Rng::new(0x1a5c_0de5),
            drops: Vec::with_capacity(MAX_PARTICLES),
            spawn_timer: 0.0,
            fog: fog.then(|| Tween::new(0.0, FOG_ALPHA, FOG_FADE)),
        })
    }

    pub fn update(&mut self, dt: f32) {
        for drop in &mut self.drops {
            drop.vy += GRAVITY * dt;
            drop.x += drop.vx * dt;
            drop.y += drop.vy * dt;
            drop.age += dt;
        }
        self.drops.retain(|drop| drop.age < LIFESPAN);

        self.spawn_timer += dt;
        while self.spawn_timer >= 1.0 / PER_SECOND {
            self.spawn_timer -= 1.0 / PER_SECOND;
            if self.drops.len() < MAX_PARTICLES {
                // Particles are children of the emitter but spawn at the
                // emitter's own x/y, so local space starts at (left..right, -300).
                self.drops.push(Drop {
                    x: self.rng.range(EMITTER_LEFT, EMITTER_RIGHT),
                    y: EMITTER.1,
                    vx: self.rng.range(SPEED_X.0, SPEED_X.1),
                    vy: self.rng.range(SPEED_Y.0, SPEED_Y.1),
                    scale: self.rng.range(SCALE.0, SCALE.1),
                    age: 0.0,
                });
            }
        }

        if let Some(fog) = &mut self.fog {
            fog.update(dt);
        }
    }

    pub fn render_rain(&self, engine: &mut Engine) -> Result<(), String> {
        let (sin, cos) = ANGLE_DEGREES.to_radians().sin_cos();
        let texture = engine.assets.texture(RAIN_TEXTURE);
        for drop in &self.drops {
            // Emitter transform: rotate local position, then translate.
            let x = EMITTER.0 + drop.x * cos - drop.y * sin;
            let y = EMITTER.1 + drop.x * sin + drop.y * cos;
            let (width, height) = (SIZE.0 * drop.scale, SIZE.1 * drop.scale);
            if !(-height..GAME_HEIGHT as f32 + height).contains(&y) || !(-height..GAME_WIDTH as f32 + height).contains(&x) {
                continue;
            }
            // Anchor (0.5, 0.5), rotated with the emitter.
            let dst = FRect::new(x - width / 2.0, y - height / 2.0, width, height);
            engine.canvas.copy_ex_f(texture, None, dst, ANGLE_DEGREES as f64, FPoint::new(width / 2.0, height / 2.0), false, false)?;
        }
        Ok(())
    }

    pub fn render_fog(&self, engine: &mut Engine) -> Result<(), String> {
        let Some(fog) = &self.fog else { return Ok(()) };
        let canvas = &mut engine.canvas;
        canvas.set_blend_mode(BlendMode::Blend);
        canvas.set_draw_color(Color::RGBA(FOG_COLOR.r, FOG_COLOR.g, FOG_COLOR.b, (fog.value() * 255.0).round() as u8));
        canvas.fill_rect(Rect::new(0, 0, GAME_WIDTH, GAME_HEIGHT))?;
        canvas.set_blend_mode(BlendMode::None);
        Ok(())
    }
}
