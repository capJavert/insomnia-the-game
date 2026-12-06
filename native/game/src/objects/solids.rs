// Rock.js and Bitmap.js: solid obstacles that move with the level.

use std::sync::Arc;

use sdl2::pixels::Color;
use sdl2::rect::FRect;

use crate::engine::sprite::FrameId;
use crate::engine::{Engine, GAME_HEIGHT, GAME_WIDTH};
use crate::level_data::{Solid, SolidKind};
use crate::physics::{Body, BodyId, ConvexFixtures, World};

const ROCK: &str = "rock";
const PLATFORM: &str = "platform-fill";

pub struct Solids {
    objects: Vec<(BodyId, SolidKind)>,
    rock_radius: f64,
}

impl Solids {
    pub fn spawn(engine: &mut Engine, world: &mut World, layout: &[Solid]) -> Result<Self, String> {
        let rock_size = engine.assets.texture(ROCK).query();
        let half_width = f64::from(rock_size.width) / 2.0;
        let half_height = f64::from(rock_size.height) / 2.0;
        let rocks = if layout.iter().any(|solid| matches!(solid.kind, SolidKind::Rock)) {
            let polygons = engine.assets.load_polygons("rock-physics", ROCK)?;
            // Phaser centers the PhysicsEditor coordinates on the sprite's anchor.
            let centered = polygons.into_iter().map(|vertices| {
                vertices.into_iter().map(|[x, y]| [x - half_width, y - half_height]).collect()
            });
            Some(Arc::new(ConvexFixtures::from_pixels(centered, 0.0)))
        } else {
            None
        };
        if layout.iter().any(|solid| matches!(solid.kind, SolidKind::Platform { .. })) {
            engine.assets.insert_solid(PLATFORM, 1, 1, Color::RGB(0x11, 0x11, 0x11))?;
        }

        let objects = layout.iter().map(|solid| {
            let x = f64::from(solid.x);
            let y = f64::from(GAME_HEIGHT) - f64::from(solid.y);
            let body = match solid.kind {
                SolidKind::Rock => Body::kinematic_convex((x, y), Arc::clone(rocks.as_ref().unwrap())),
                SolidKind::Platform { width, height, angle } => {
                    let (width, height) = (f64::from(width), f64::from(height));
                    // Bitmap.render lifts the sprite by half its height before
                    // creating the body and applying its rotation.
                    Body::kinematic_box((x, y - height / 2.0), width, height, f64::from(angle).to_radians())
                }
            };
            (world.add(body), solid.kind)
        }).collect();

        Ok(Self { objects, rock_radius: half_width })
    }

    pub fn scroll(&self, world: &mut World, speed: f64) {
        for &(body, _) in &self.objects {
            world.bodies[body].set_velocity_x_px(speed);
        }
    }

    pub fn render(&self, engine: &mut Engine, world: &World) -> Result<(), String> {
        for &(body, kind) in &self.objects {
            let (x, y) = world.bodies[body].position_px();
            let radius = match kind {
                SolidKind::Rock => self.rock_radius,
                SolidKind::Platform { width, height, .. } => f64::from(width).hypot(f64::from(height)) / 2.0,
            };
            if x + radius < 0.0 || x - radius > f64::from(GAME_WIDTH) {
                continue;
            }

            match kind {
                SolidKind::Rock => engine.draw_frame(ROCK, &FrameId::Index(0), (x as f32, y as f32), (0.5, 0.5))?,
                SolidKind::Platform { width, height, angle } => {
                    let (width, height) = (width as f32, height as f32);
                    let rect = FRect::new(x as f32 - width / 2.0, y as f32 - height / 2.0, width, height);
                    let texture = engine.assets.texture(PLATFORM);
                    if angle == 0 {
                        engine.canvas.copy_f(texture, None, rect)?;
                    } else {
                        engine.canvas.copy_ex_f(texture, None, rect, f64::from(angle), None, false, false)?;
                    }
                }
            }
        }
        Ok(())
    }
}
