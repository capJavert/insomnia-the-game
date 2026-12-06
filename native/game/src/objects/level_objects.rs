// Level objects scroll together and share the player broadphase callback.

use std::sync::Arc;

use sdl2::mixer::{self, Channel};
use sdl2::pixels::Color;
use sdl2::rect::FRect;

use crate::engine::sprite::FrameId;
use crate::engine::{Engine, GAME_HEIGHT, GAME_WIDTH};
use crate::level_data::{ObjectKind, Placement};
use crate::physics::{Body, BodyId, ConvexFixtures, World};

use super::fiend::{self, Fiend};
use super::flying_fiend::{FlyingFiend, FrameSizes, IdleSound};
use super::player::Player;

const ROCK: &str = "rock";
const PLATFORM: &str = "platform-fill";
const ORB: &str = "orb";
const CHECKPOINT_WIDTH: f64 = 10.0;
const ORB_RADIUS: f64 = 20.0;
const ORB_BOB_SPEED: f64 = 10.0;
const ORB_HALF_CYCLE: u64 = crate::UPDATES_PER_SECOND / 2;

enum Object {
    Rock,
    Platform { width: i32, height: i32, angle: i32 },
    Orb(Orb),
    Checkpoint,
    Finish,
    Fiend(Fiend),
    FlyingFiend { enemy: FlyingFiend, idle_channel: Channel },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PlayerOverlap {
    Solid,
    Ignore,
    Checkpoint,
    Finish,
    Hit,
}

#[derive(Default)]
pub struct ObjectEvents {
    pub orbs: u32,
    pub fiend_hits: u32,
    pub flying_audio: Vec<(Channel, IdleSound)>,
}

#[derive(PartialEq)]
enum Orb {
    Visible,
    PendingCollection,
    Collected,
}

#[derive(Default)]
pub struct PlayerContacts {
    pub checkpoint: bool,
    pub finish: bool,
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

        let fiend_half_height = f64::from(engine.assets.frame(
            fiend::ATLAS, &FrameId::Name(fiend::INITIAL_FRAME.to_owned()),
        ).height()) / 2.0;
        let flying_sizes = FrameSizes::from_engine(engine);
        let mut next_channel = crate::BACKGROUND_CHANNELS;
        let flying_count = layout.iter().filter(|item| matches!(item.kind, ObjectKind::FlyingFiend { .. })).count();
        mixer::reserve_channels(next_channel + flying_count as i32);
        let objects = layout.iter().map(|item| {
            let (x, y) = item.screen_position();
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
                ObjectKind::Checkpoint | ObjectKind::Finish => {
                    let height = f64::from(GAME_HEIGHT);
                    let body = Body::kinematic_box((x, y - height / 2.0), CHECKPOINT_WIDTH, height, 0.0);
                    let object = if matches!(item.kind, ObjectKind::Finish) { Object::Finish } else { Object::Checkpoint };
                    (body, object)
                }
                ObjectKind::Fiend { scale } => {
                    let fiend = Fiend::new(scale);
                    (
                        Body::kinematic_circle((x, y - fiend_half_height), fiend.radius()),
                        Object::Fiend(fiend),
                    )
                }
                ObjectKind::FlyingFiend { scale } => {
                    let enemy = FlyingFiend::new(scale, flying_sizes);
                    // FlyingFiend enables the body at the level position, before
                    // its temporary sprite-only y offsets.
                    let body = Body::kinematic_circle((x, y), enemy.radius());
                    let idle_channel = Channel(next_channel);
                    next_channel += 1;
                    (body, Object::FlyingFiend { enemy, idle_channel })
                }
            };
            (world.add(body), object)
        }).collect();

        Ok(Self { objects, rock_radius: half_width, orb_half_size, bob_tick: 0 })
    }

    /// Updates scroll velocity and consumes events queued by the last physics step.
    pub fn update(&mut self, world: &mut World, player: &Player, dt: f32) -> ObjectEvents {
        let bob_speed = if self.bob_tick < ORB_HALF_CYCLE { -ORB_BOB_SPEED } else { ORB_BOB_SPEED };
        self.bob_tick = (self.bob_tick + 1) % (2 * ORB_HALF_CYCLE);
        let mut events = ObjectEvents::default();
        let scroll_speed = player.scroll_speed();
        let player_x = player.sprite_position(world).0;
        for (body, object) in &mut self.objects {
            match object {
                Object::Orb(Orb::Visible) => world.bodies[*body].set_velocity_y_px(bob_speed),
                Object::Orb(state @ Orb::PendingCollection) => {
                    world.deactivate_kinematic(*body);
                    *state = Orb::Collected;
                    events.orbs += 1;
                    continue;
                }
                Object::Orb(Orb::Collected) => continue,
                Object::Fiend(fiend) => {
                    let distance = world.bodies[*body].position_px().0 - player_x;
                    if fiend.update(dt, distance, player.is_jumping()) {
                        events.fiend_hits += 1;
                    }
                }
                Object::FlyingFiend { enemy, idle_channel } => {
                    if !enemy.gone() {
                        let flight = enemy.update(dt, &mut world.bodies[*body], player_x, scroll_speed);
                        if flight.hit {
                            events.fiend_hits += 1;
                        }
                        if let Some(sound) = flight.sound {
                            events.flying_audio.push((*idle_channel, sound));
                        }
                        if flight.vanished {
                            world.deactivate_kinematic(*body);
                        }
                    }
                    // Flight applies the scrolling velocity only in the states that use it.
                    continue;
                }
                _ => {}
            }
            world.bodies[*body].set_velocity_x_px(scroll_speed);
        }
        events
    }

    /// Main.handleContact receives sprite pairs on AABB overlap.
    fn handle_player_overlap(&mut self, other: BodyId, can_interact: bool, can_take_hit: bool) -> PlayerOverlap {
        let Ok(index) = self.objects.binary_search_by_key(&other, |(id, _)| *id) else {
            return if can_interact { PlayerOverlap::Solid } else { PlayerOverlap::Ignore };
        };
        let object = &mut self.objects[index].1;
        if matches!(object, Object::Checkpoint) {
            return PlayerOverlap::Checkpoint;
        }
        if !can_interact {
            return PlayerOverlap::Ignore;
        }
        match object {
            Object::Orb(state) => {
                if *state == Orb::Visible {
                    *state = Orb::PendingCollection;
                }
                PlayerOverlap::Ignore
            }
            Object::Fiend(fiend) => {
                if can_take_hit && fiend.queue_attack() { PlayerOverlap::Hit } else { PlayerOverlap::Ignore }
            }
            Object::FlyingFiend { enemy, .. } => {
                if can_take_hit && enemy.queue_attack() { PlayerOverlap::Hit } else { PlayerOverlap::Ignore }
            }
            Object::Finish => PlayerOverlap::Finish,
            _ => PlayerOverlap::Solid,
        }
    }

    pub fn step(&mut self, world: &mut World, player: &Player) -> PlayerContacts {
        let mut contacts = PlayerContacts::default();
        let mut hit = false;
        world.step(crate::FIXED_STEP, &mut |a, b| {
            let other = if a == player.body { b } else if b == player.body { a } else { return true };
            match self.handle_player_overlap(other, player.can_interact(), !hit) {
                PlayerOverlap::Solid => return true,
                PlayerOverlap::Ignore => {}
                PlayerOverlap::Checkpoint => contacts.checkpoint = true,
                PlayerOverlap::Finish => {
                    contacts.finish = true;
                    return true;
                }
                PlayerOverlap::Hit => hit = true,
            }
            false
        });
        contacts
    }

    /// Checkpoint cleanup: discard sprites that have already passed the left edge.
    pub fn clear_behind(&mut self, engine: &Engine, world: &mut World) {
        let (rock_radius, orb_half_size) = (self.rock_radius, self.orb_half_size);
        self.objects.retain(|(body, object)| {
            let width = Self::half_width(engine, object, rock_radius, orb_half_size);
            let keep = world.bodies[*body].position_px().0 + width >= 0.0;
            if !keep {
                if let Object::FlyingFiend { idle_channel, .. } = object {
                    idle_channel.halt();
                }
                world.deactivate_kinematic(*body);
            }
            keep
        });
    }

    fn half_width(engine: &Engine, object: &Object, rock_radius: f64, orb_half_size: f64) -> f64 {
        match object {
            Object::Rock => rock_radius,
            Object::Orb(_) => orb_half_size,
            Object::Checkpoint | Object::Finish => CHECKPOINT_WIDTH / 2.0,
            Object::Fiend(fiend) => fiend.half_width(engine),
            Object::FlyingFiend { enemy, .. } => enemy.half_width(),
            Object::Platform { width, height, .. } => f64::from(*width).hypot(f64::from(*height)) / 2.0,
        }
    }

    pub fn render(&self, engine: &mut Engine, world: &World) -> Result<(), String> {
        for (body, object) in &self.objects {
            let (x, y) = world.bodies[*body].position_px();
            if matches!(object, Object::Orb(Orb::Collected) | Object::Checkpoint | Object::Finish) {
                continue;
            }
            let radius = Self::half_width(engine, object, self.rock_radius, self.orb_half_size);
            if x + radius < 0.0 || x - radius > f64::from(GAME_WIDTH) {
                continue;
            }

            match *object {
                Object::Rock => engine.draw_frame(ROCK, &FrameId::Index(0), (x as f32, y as f32), (0.5, 0.5))?,
                Object::Orb(_) => engine.draw_frame(ORB, &FrameId::Index(0), (x as f32, y as f32), (0.5, 0.5))?,
                Object::Fiend(ref fiend) => fiend.render(engine, x, y)?,
                Object::FlyingFiend { ref enemy, .. } => enemy.render(engine, x, y)?,
                Object::Checkpoint | Object::Finish => {}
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
        let player = Player::new(&mut world, 500.0, 500.0);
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
                assert!((a, b) == (player.body, orb) || (a, b) == (orb, player.body));
                overlaps += 1;
                assert_eq!(objects.handle_player_overlap(orb, can_interact, true), PlayerOverlap::Ignore);
                false
            });
            assert!(world.contacts.is_empty());
            assert_eq!(objects.update(&mut world, &player, crate::FIXED_STEP as f32).orbs, expected_pickups);
        }
        assert_eq!(overlaps, 2);
        world.step(crate::FIXED_STEP, &mut |_, _| panic!("collected orb still in the broadphase"));
        assert_eq!(objects.update(&mut world, &player, crate::FIXED_STEP as f32).orbs, 0);
    }

    #[test]
    fn fiend_hit_rewinds_to_checkpoint_and_restores_control() {
        use crate::objects::player::{Controls, Level};

        let mut world = World::with_bounds(-1024.0, 0.0, 2944.0, 1080.0);
        let mut player = Player::new(&mut world, 545.0, 985.0);
        let checkpoint = world.add(Body::kinematic_box((160.0, 540.0), 10.0, 1080.0, 0.0));
        let fiend = Fiend::new(1.0);
        let first = world.add(Body::kinematic_circle((580.0, 990.0), fiend.radius()));
        let second = world.add(Body::kinematic_circle((610.0, 990.0), fiend.radius()));
        let mut objects = LevelObjects {
            objects: vec![
                (checkpoint, Object::Checkpoint),
                (first, Object::Fiend(fiend)),
                (second, Object::Fiend(Fiend::new(1.0))),
            ],
            rock_radius: 228.0,
            orb_half_size: 45.0,
            bob_tick: 0,
        };
        let dt = crate::FIXED_STEP as f32;
        let mut level = Level { progress: 120, checkpoint: 65, mid_tile_x: 0.0 };

        objects.step(&mut world, &player);
        assert!(world.contacts.is_empty(), "fiends must not push the player");
        assert_eq!(objects.update(&mut world, &player, dt).fiend_hits, 1);
        player.stun(&mut world);

        let mut reached = false;
        for _ in 0..60 {
            assert_eq!(objects.update(&mut world, &player, dt).fiend_hits, 0);
            player.update(&mut world, Controls { right: true, ..Default::default() }, &mut level);
            assert!(!player.can_interact());
            if objects.step(&mut world, &player).checkpoint {
                level.checkpoint = level.progress;
                player.reach_checkpoint();
                reached = true;
                break;
            }
        }
        assert!(reached);
        assert!(level.progress < 120 && level.mid_tile_x > 0.0);
        player.update(&mut world, Controls::default(), &mut level);
        assert!(player.can_interact());
        assert_eq!(player.scroll_speed(), 0.0);
    }

}
