// Rock.js, Bitmap.js and Orb.js: objects that move with the level.

use std::sync::Arc;

use sdl2::pixels::Color;
use sdl2::rect::FRect;

use crate::engine::sprite::FrameId;
use crate::engine::{Engine, GAME_HEIGHT, GAME_WIDTH};
use crate::level_data::{ObjectKind, Placement};
use crate::physics::{Body, BodyId, ConvexFixtures, World};

const ROCK: &str = "rock";
const PLATFORM: &str = "platform-fill";
const ORB: &str = "orb";
const ORB_RADIUS: f64 = 20.0;
const ORB_BOB_SPEED: f64 = 10.0;
const ORB_HALF_CYCLE: u64 = crate::UPDATES_PER_SECOND / 2;

enum Object {
    Rock,
    Platform { width: i32, height: i32, angle: i32 },
    Orb(Orb),
}

#[derive(PartialEq)]
enum Orb {
    Visible,
    PendingCollection,
    Collected,
}

pub struct LevelObjects {
    objects: Vec<(BodyId, Object)>,
    rock_radius: f64,
    orb_half_size: f64,
    bob_tick: u64,
}

impl LevelObjects {
    pub fn spawn(engine: &mut Engine, world: &mut World, layout: &[Placement]) -> Result<Self, String> {
        let orb_half_size = f64::from(engine.assets.texture(ORB).query().height) / 2.0;
        let rock_size = engine.assets.texture(ROCK).query();
        let half_width = f64::from(rock_size.width) / 2.0;
        let half_height = f64::from(rock_size.height) / 2.0;
        let rocks = if layout.iter().any(|item| matches!(item.kind, ObjectKind::Rock)) {
            let polygons = engine.assets.load_polygons("rock-physics", ROCK)?;
            // Phaser centers the PhysicsEditor coordinates on the sprite's anchor.
            let centered = polygons.into_iter().map(|vertices| {
                vertices.into_iter().map(|[x, y]| [x - half_width, y - half_height]).collect()
            });
            Some(Arc::new(ConvexFixtures::from_pixels(centered, 0.0)))
        } else {
            None
        };
        if layout.iter().any(|item| matches!(item.kind, ObjectKind::Platform { .. })) {
            engine.assets.insert_solid(PLATFORM, 1, 1, Color::RGB(0x11, 0x11, 0x11))?;
        }

        let objects = layout.iter().map(|item| {
            let x = f64::from(item.x);
            let y = f64::from(GAME_HEIGHT) - f64::from(item.y);
            let (body, object) = match item.kind {
                ObjectKind::Rock => (
                    Body::kinematic_convex((x, y), Arc::clone(rocks.as_ref().unwrap())),
                    Object::Rock,
                ),
                ObjectKind::Platform { width, height, angle } => {
                    let (w, h) = (f64::from(width), f64::from(height));
                    // Bitmap.render lifts the sprite by half its height before
                    // creating the body and applying its rotation.
                    (
                        Body::kinematic_box((x, y - h / 2.0), w, h, f64::from(angle).to_radians()),
                        Object::Platform { width, height, angle },
                    )
                }
                ObjectKind::Orb => (
                    Body::kinematic_circle((x, y - orb_half_size), ORB_RADIUS),
                    Object::Orb(Orb::Visible),
                ),
            };
            (world.add(body), object)
        }).collect();

        Ok(Self { objects, rock_radius: half_width, orb_half_size, bob_tick: 0 })
    }

    /// Updates scroll velocity and consumes pickups queued by the last physics step.
    pub fn update(&mut self, world: &mut World, scroll_speed: f64) -> u32 {
        let bob_speed = if self.bob_tick < ORB_HALF_CYCLE { -ORB_BOB_SPEED } else { ORB_BOB_SPEED };
        self.bob_tick = (self.bob_tick + 1) % (2 * ORB_HALF_CYCLE);
        let mut collected = 0;
        for (body, object) in &mut self.objects {
            if let Object::Orb(state) = object {
                match state {
                    Orb::Visible => world.bodies[*body].set_velocity_y_px(bob_speed),
                    Orb::PendingCollection => {
                        world.deactivate_kinematic(*body);
                        *state = Orb::Collected;
                        collected += 1;
                        continue;
                    }
                    Orb::Collected => continue,
                }
            }
            world.bodies[*body].set_velocity_x_px(scroll_speed);
        }
        collected
    }

    /// Main.handleContact receives sprite pairs on AABB overlap. Orb pickups
    /// enqueue a gameplay effect and never produce physical contact equations.
    pub fn handle_player_overlap(&mut self, other: BodyId, can_interact: bool) -> bool {
        if let Ok(index) = self.objects.binary_search_by_key(&other, |(id, _)| *id) {
            if let Object::Orb(state) = &mut self.objects[index].1 {
                if can_interact && *state == Orb::Visible {
                    *state = Orb::PendingCollection;
                }
                return false;
            }
        }
        can_interact
    }

    pub fn render(&self, engine: &mut Engine, world: &World) -> Result<(), String> {
        for (body, object) in &self.objects {
            let (x, y) = world.bodies[*body].position_px();
            let radius = match *object {
                Object::Rock => self.rock_radius,
                Object::Orb(Orb::Collected) => continue,
                Object::Orb(_) => self.orb_half_size,
                Object::Platform { width, height, .. } => f64::from(width).hypot(f64::from(height)) / 2.0,
            };
            if x + radius < 0.0 || x - radius > f64::from(GAME_WIDTH) {
                continue;
            }

            match *object {
                Object::Rock => engine.draw_frame(ROCK, &FrameId::Index(0), (x as f32, y as f32), (0.5, 0.5))?,
                Object::Orb(_) => engine.draw_frame(ORB, &FrameId::Index(0), (x as f32, y as f32), (0.5, 0.5))?,
                Object::Platform { width, height, angle } => {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orb_collects_once_on_bounding_box_overlap_without_a_contact() {
        let mut world = World::with_bounds(-1024.0, 0.0, 2944.0, 1080.0);
        let player = world.add(Body::dynamic_circle((500.0, 500.0), 90.0, 1.0));
        // A diagonal overlap of the boxes, with a gap between the circles.
        let orb = world.add(Body::kinematic_circle((600.0, 600.0), ORB_RADIUS));
        let mut objects = LevelObjects {
            objects: vec![(orb, Object::Orb(Orb::Visible))],
            rock_radius: 228.0,
            orb_half_size: 45.0,
            bob_tick: 0,
        };

        let mut overlaps = 0;
        for (can_interact, expected_pickups) in [(false, 0), (true, 1)] {
            world.step(crate::FIXED_STEP, &mut |a, b| {
                assert!(matches!((a, b), pair if pair == (player, orb) || pair == (orb, player)));
                overlaps += 1;
                objects.handle_player_overlap(orb, can_interact)
            });
            assert!(world.contacts.is_empty());
            assert_eq!(objects.update(&mut world, 0.0), expected_pickups);
        }
        assert_eq!(overlaps, 2);
        world.step(crate::FIXED_STEP, &mut |_, _| panic!("collected orb still in the broadphase"));
        assert_eq!(objects.update(&mut world, 0.0), 0);
    }
}
