// Pond.js and its ParticleEmitter: a pulsing column with ten recycling motes.

use sdl2::pixels::Color;
use sdl2::rect::FRect;

use crate::engine::rng::Rng;
use crate::engine::{Engine, GAME_HEIGHT};

pub const TEXTURE: &str = "pond";
pub const WIDTH: f64 = 250.0;
pub const HEIGHT: f64 = 400.0;
const PARTICLES: usize = 10;
const LIFESPAN: f32 = 0.2;

#[derive(Clone, Copy)]
struct Particle {
    x: f32,
    y: f32,
    speed: f32,
    age: f32,
    returning: bool,
}

pub struct Pond {
    pulse: f32,
    floor_y: f32,
    particles: Option<[Particle; PARTICLES]>,
    rng: Rng,
}

impl Pond {
    pub fn new(floor_y: f32, seed: u32) -> Self {
        Self { pulse: 0.0, floor_y, particles: None, rng: Rng::new(seed) }
    }

    pub fn update(&mut self, dt: f32, x: f32, scroll_speed: f32, ready: bool) {
        self.pulse = (self.pulse + dt) % 1.0;
        if !ready { return; }
        let Some(particles) = &mut self.particles else {
            self.particles = Some(std::array::from_fn(|_| Particle {
                x: self.rng.range(x - 100.0, x + 101.0).floor(),
                y: self.floor_y,
                speed: self.rng.range(-2000.0, 1.0).floor(),
                age: 0.0,
                returning: false,
            }));
            return;
        };
        for particle in particles {
            particle.age += dt;
            if particle.age >= LIFESPAN {
                particle.returning = true;
            }
            let speed = if particle.returning {
                if particle.y < GAME_HEIGHT as f32 {
                    2000.0
                } else {
                    particle.returning = false;
                    particle.age = 0.0;
                    particle.speed = self.rng.range(-2000.0, 1.0).floor();
                    // Particle.update retains the return velocity for this tick.
                    2000.0
                }
            } else {
                particle.speed
            };
            particle.x += scroll_speed * dt;
            particle.y += speed * dt;
        }
    }

    pub fn render(&self, engine: &mut Engine, x: f64, y: f64) -> Result<(), String> {
        let triangle = if self.pulse <= 0.5 { self.pulse * 2.0 } else { (1.0 - self.pulse) * 2.0 };
        engine.assets.set_alpha(TEXTURE, (255.0 * (1.0 - 0.2 * triangle)).round() as u8);
        let result = engine.draw_frame(TEXTURE, &crate::engine::sprite::FrameId::Index(0), (x as f32, y as f32), (0.5, 0.5));
        engine.assets.set_alpha(TEXTURE, u8::MAX);
        result
    }

    pub fn render_particles(&self, engine: &mut Engine) -> Result<(), String> {
        if let Some(particles) = &self.particles {
            engine.canvas.set_draw_color(Color::RGB(0x9c, 0xc9, 0xde));
            for particle in particles {
                engine.canvas.fill_frect(FRect::new(particle.x - 2.5, particle.y - 5.0, 5.0, 10.0))?;
            }
        }
        Ok(())
    }
}
