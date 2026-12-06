// Level objects scroll together and share the player broadphase callback.

use std::sync::Arc;

use sdl2::mixer::{self, Channel};
use sdl2::pixels::Color;
use sdl2::rect::FRect;

use crate::engine::sprite::FrameId;
use crate::engine::text::TextStyle;
use crate::engine::{Engine, GAME_HEIGHT, GAME_WIDTH};
use crate::level_data::{ObjectKind, Placement};
use crate::physics::{Body, BodyId, ConvexFixtures, World};

use super::fiend::{self, Fiend};
use super::flying_fiend::{FlyingFiend, FrameSizes, IdleSound};
use super::player::Player;
use super::puzzle_block::{self, PuzzleBlock};
use super::pond::{self, Pond};
use super::trap::{self, Trap};

const SPIKES: &str = "spikes";
const SPIKE_WIDTH: f64 = 391.0;
const SPIKE_HEIGHT: f64 = 244.0;
#[cfg(not(target_os = "vita"))]
const TRAP_HINT: &str = "Hold <A> and Move";
#[cfg(target_os = "vita")]
const TRAP_HINT: &str = "Hold <Square> and Move";

#[cfg(not(target_os = "vita"))]
const BLOCK_HINT: &str = "Hold <A> to Move blocks";
#[cfg(target_os = "vita")]
const BLOCK_HINT: &str = "Hold <Square> to Move blocks";

struct CheckpointHint {
    text: &'static str,
    remaining: f32,
    position: (f32, f32),
}

const ROCK: &str = "rock";
const PLATFORM: &str = "platform-fill";
const ORB: &str = "orb";
const CHECKPOINT_WIDTH: f64 = 10.0;
const ORB_RADIUS: f64 = 20.0;
const ORB_BOB_SPEED: f64 = 10.0;
const ORB_HALF_CYCLE: u64 = crate::UPDATES_PER_SECOND / 2;

enum Object {
    Rock,
    Pond(Pond),
    Trap(Trap),
    PuzzleBlock(PuzzleBlock),
    Platform { width: i32, height: i32, angle: i32 },
    Orb(Orb),
    Checkpoint,
    HintCheckpoint(CheckpointHint),
    Spikes { pending: bool },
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
    Boost,
    Block,
}

#[derive(Default)]
pub struct ObjectEvents {
    pub orbs: u32,
    pub fiend_hits: u32,
    pub spike_hits: u32,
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
    pub hint_checkpoint: Option<BodyId>,
    pub finish: bool,
    pub boosts: u32,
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
                ObjectKind::Pond => (
                    Body::kinematic_box((x, y - pond::HEIGHT / 2.0), pond::WIDTH, pond::HEIGHT, 0.0),
                    Object::Pond(Pond::new(y as f32, item.x as u32)),
                ),
                ObjectKind::Spikes => (
                    Body::kinematic_box((x, y), SPIKE_WIDTH, SPIKE_HEIGHT * 0.8, 0.0),
                    Object::Spikes { pending: false },
                ),
                ObjectKind::PuzzleBlock => (
                    Body::kinematic_box((x, y - puzzle_block::HEIGHT / 2.0), puzzle_block::WIDTH, puzzle_block::HEIGHT, 0.0),
                    Object::PuzzleBlock(PuzzleBlock::default()),
                ),
                ObjectKind::Trap => (
                    Trap::body(x, f64::from(item.y)),
                    Object::Trap(Trap::default()),
                ),
                ObjectKind::Orb => (
                    Body::kinematic_circle((x, y - orb_half_size), ORB_RADIUS),
                    Object::Orb(Orb::Visible),
                ),
                ObjectKind::Checkpoint | ObjectKind::TrapCheckpoint | ObjectKind::BlockCheckpoint | ObjectKind::Finish => {
                    let height = f64::from(GAME_HEIGHT);
                    let body = Body::kinematic_box((x, y - height / 2.0), CHECKPOINT_WIDTH, height, 0.0);
                    let object = match item.kind {
                        ObjectKind::Finish => Object::Finish,
                        ObjectKind::TrapCheckpoint | ObjectKind::BlockCheckpoint => Object::HintCheckpoint(CheckpointHint { text: if matches!(item.kind, ObjectKind::BlockCheckpoint) { BLOCK_HINT } else { TRAP_HINT }, remaining: 0.0, position: (0.0, (y - 300.0) as f32) }),
                        _ => Object::Checkpoint,
                    };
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
    #[cfg(test)]
    pub fn update(&mut self, world: &mut World, player: &Player, dt: f32) -> ObjectEvents {
        self.update_gameplay(world, player, dt, true)
    }

    pub fn update_gameplay(&mut self, world: &mut World, player: &Player, dt: f32, ready: bool) -> ObjectEvents {
        let bob_speed = if self.bob_tick < ORB_HALF_CYCLE { -ORB_BOB_SPEED } else { ORB_BOB_SPEED };
        self.bob_tick = (self.bob_tick + 1) % (2 * ORB_HALF_CYCLE);
        let mut events = ObjectEvents::default();
        let scroll_speed = player.scroll_speed();
        let player_x = player.sprite_position(world).0;
        for (body, object) in &mut self.objects {
            match object {
                Object::Pond(pond) => pond.update(dt, world.bodies[*body].position_px().0 as f32, scroll_speed as f32, ready),
                Object::Spikes { pending } => {
                    events.spike_hits += u32::from(*pending);
                    *pending = false;
                }
                Object::HintCheckpoint(hint) => hint.remaining = (hint.remaining - dt).max(0.0),
                Object::Orb(Orb::Visible) => world.bodies[*body].set_velocity_y_px(bob_speed),
                Object::Orb(state @ Orb::PendingCollection) => {
                    world.deactivate_kinematic(*body);
                    *state = Orb::Collected;
                    events.orbs += 1;
                    continue;
                }
                Object::Orb(Orb::Collected) => continue,
                Object::Trap(_) | Object::PuzzleBlock(_) => continue,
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

    pub fn update_traps(&mut self, world: &mut World, scroll_speed: f64, interact: bool, left: bool, right: bool) {
        for (body, object) in &mut self.objects {
            if let Object::Trap(trap) = object {
                trap.update(&mut world.bodies[*body], scroll_speed, interact, left, right);
            }
        }
    }

    pub fn update_blocks(&mut self, world: &mut World, player: &Player, interact: bool, left: bool, right: bool) {
        let at_floor = player.at_floor(world);
        for (body, object) in &mut self.objects {
            if let Object::PuzzleBlock(block) = object {
                block.update(&mut world.bodies[*body], player.scroll_speed(), at_floor, interact, left, right);
            }
        }
    }

    fn allows_object_contact(&mut self, a: BodyId, b: BodyId) -> bool {
        if self.trap_hits_fiend(a, b) { return false; }
        let block = |id| self.objects.binary_search_by_key(&id, |(id, _)| *id).ok()
            .is_some_and(|index| matches!(self.objects[index].1, Object::PuzzleBlock(_)));
        if block(a) && block(b) { return false; }
        for id in [a, b] {
            if let Ok(index) = self.objects.binary_search_by_key(&id, |(id, _)| *id) {
                if matches!(self.objects[index].1, Object::Pond(_) | Object::Orb(_) | Object::Checkpoint | Object::HintCheckpoint(_) | Object::Spikes { .. } | Object::Fiend(_) | Object::FlyingFiend { .. }) {
                    return false;
                }
            }
        }
        true
    }

    fn trap_hits_fiend(&mut self, a: BodyId, b: BodyId) -> bool {
        let find = |id| self.objects.binary_search_by_key(&id, |(id, _)| *id).ok();
        let (Some(a), Some(b)) = (find(a), find(b)) else { return false };
        let fiend = match (&self.objects[a].1, &self.objects[b].1) {
            (Object::Trap(_), Object::Fiend(_)) => b,
            (Object::Fiend(_), Object::Trap(_)) => a,
            _ => return false,
        };
        if let Object::Fiend(fiend) = &mut self.objects[fiend].1 {
            fiend.trap_hit();
        }
        true
    }

    /// Main.handleContact receives sprite pairs on AABB overlap.
    fn handle_player_overlap(&mut self, other: BodyId, can_interact: bool, can_take_hit: bool, interact: bool) -> PlayerOverlap {
        let Ok(index) = self.objects.binary_search_by_key(&other, |(id, _)| *id) else {
            return if can_interact { PlayerOverlap::Solid } else { PlayerOverlap::Ignore };
        };
        let object = &mut self.objects[index].1;
        if matches!(object, Object::Checkpoint | Object::HintCheckpoint(_)) {
            return PlayerOverlap::Checkpoint;
        }
        if !can_interact {
            return PlayerOverlap::Ignore;
        }
        match object {
            Object::PuzzleBlock(_) => PlayerOverlap::Block,
            Object::Pond(_) => PlayerOverlap::Boost,
            Object::Spikes { pending } => {
                if can_take_hit {
                    *pending = true;
                    PlayerOverlap::Hit
                } else {
                    PlayerOverlap::Ignore
                }
            }
            Object::Trap(trap) => {
                trap.overlap(interact);
                PlayerOverlap::Ignore
            }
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

    #[cfg(test)]
    pub fn step(&mut self, world: &mut World, player: &mut Player) -> PlayerContacts {
        self.step_with_interact(world, player, false)
    }

    pub fn step_with_interact(&mut self, world: &mut World, player: &mut Player, interact: bool) -> PlayerContacts {
        let mut contacts = PlayerContacts::default();
        let mut hit = false;
        // Trap destruction is queued in the broadphase; disable the hand's
        // shape after stepping so subsequent frames cannot damage the player.
        let player_y = player.sprite_position(world).1;
        let at_floor = player.at_floor(world);
        world.step_with_effects(crate::FIXED_STEP, &mut |a, b, bodies| {
            let other = if a == player.body { b } else if b == player.body { a } else { return self.allows_object_contact(a, b) };
            match self.handle_player_overlap(other, player.can_interact(), !hit && player.can_take_hit(), interact) {
                PlayerOverlap::Block => {
                    let index = self.objects.binary_search_by_key(&other, |(id, _)| *id).unwrap();
                    if let Object::PuzzleBlock(block) = &mut self.objects[index].1 {
                        if interact {
                            if player.drag.is_none() {
                                block.following = true;
                                player.drag = Some(other);
                            }
                        } else {
                            player.drag = None;
                            block.following = false;
                        }
                    }
                    return !at_floor;
                }
                PlayerOverlap::Solid => return true,
                PlayerOverlap::Ignore => {}
                PlayerOverlap::Checkpoint => {
                    contacts.checkpoint = true;
                    if let Ok(index) = self.objects.binary_search_by_key(&other, |(id, _)| *id) {
                        if matches!(self.objects[index].1, Object::HintCheckpoint(_)) {
                            contacts.hint_checkpoint = Some(other);
                        }
                    }
                }
                PlayerOverlap::Finish => {
                    contacts.finish = true;
                    return true;
                }
                PlayerOverlap::Hit => {
                    hit = true;
                    player.queue_damage();
                }
                PlayerOverlap::Boost => {
                    if player_y > f64::from(GAME_HEIGHT) - 300.0 {
                        player.pond_boost(&mut bodies[player.body]);
                        contacts.boosts += 1;
                    }
                }
            }
            false
        });
        for (body, object) in &self.objects {
            if matches!(object, Object::Fiend(fiend) if fiend.trapped()) {
                world.deactivate_kinematic(*body);
            }
        }
        contacts
    }

    pub fn show_checkpoint_hint(&mut self, checkpoint: BodyId, player_x: f64) {
        if let Ok(index) = self.objects.binary_search_by_key(&checkpoint, |(id, _)| *id) {
            if let Object::HintCheckpoint(hint) = &mut self.objects[index].1 {
                hint.position.0 = player_x as f32;
                hint.remaining = 5.0;
            }
        }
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
            Object::Pond(_) => pond::WIDTH / 2.0,
            Object::Spikes { .. } => SPIKE_WIDTH / 2.0,
            Object::Trap(_) => trap::WIDTH / 2.0,
            Object::PuzzleBlock(_) => puzzle_block::WIDTH / 2.0,
            Object::Orb(_) => orb_half_size,
            Object::Checkpoint | Object::HintCheckpoint(_) | Object::Finish => CHECKPOINT_WIDTH / 2.0,
            Object::Fiend(fiend) => fiend.half_width(engine),
            Object::FlyingFiend { enemy, .. } => enemy.half_width(),
            Object::Platform { width, height, .. } => f64::from(*width).hypot(f64::from(*height)) / 2.0,
        }
    }

    pub fn render(&self, engine: &mut Engine, world: &World) -> Result<(), String> {
        for (body, object) in &self.objects {
            let (x, y) = world.bodies[*body].position_px();
            if let Object::HintCheckpoint(hint) = object {
                if hint.remaining > 0.0 {
                    engine.text.draw(&mut engine.canvas, hint.text, &TextStyle::hud(28), hint.position, (0.5, 0.5), 1.0)?;
                }
                continue;
            }
            if matches!(object, Object::Orb(Orb::Collected) | Object::Checkpoint | Object::Finish) {
                continue;
            }
            let radius = Self::half_width(engine, object, self.rock_radius, self.orb_half_size);
            if x + radius < 0.0 || x - radius > f64::from(GAME_WIDTH) {
                continue;
            }

            match *object {
                Object::Pond(ref pond) => pond.render(engine, x, y)?,
                Object::PuzzleBlock(_) => engine.draw_frame(puzzle_block::TEXTURE, &FrameId::Index(0), (x as f32, y as f32), (0.5, 0.5))?,
                Object::Trap(_) => {
                    let src = engine.assets.frame(trap::TEXTURE, &FrameId::Index(0));
                    let dst = FRect::new((x - trap::WIDTH / 2.0) as f32, (y - trap::HEIGHT / 2.0) as f32, trap::WIDTH as f32, trap::HEIGHT as f32);
                    engine.canvas.copy_ex_f(engine.assets.texture(trap::TEXTURE), src, dst,
                        world.bodies[*body].angle.to_degrees(), None, false, false)?;
                }
                Object::Spikes { .. } => engine.draw_frame(SPIKES, &FrameId::Index(0), (x as f32, y as f32), (0.5, 0.5))?,
                Object::Rock => engine.draw_frame(ROCK, &FrameId::Index(0), (x as f32, y as f32), (0.5, 0.5))?,
                Object::Orb(_) => engine.draw_frame(ORB, &FrameId::Index(0), (x as f32, y as f32), (0.5, 0.5))?,
                Object::Fiend(ref fiend) => fiend.render(engine, x, y)?,
                Object::FlyingFiend { ref enemy, .. } => enemy.render(engine, x, y)?,
                Object::Checkpoint | Object::HintCheckpoint(_) | Object::Finish => {}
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
        for (_, object) in &self.objects {
            if let Object::Pond(pond) = object {
                pond.render_particles(engine)?;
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
                assert_eq!(objects.handle_player_overlap(orb, can_interact, true, false), PlayerOverlap::Ignore);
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

        objects.step(&mut world, &mut player);
        assert!(world.contacts.is_empty(), "fiends must not push the player");
        assert_eq!(objects.update(&mut world, &player, dt).fiend_hits, 1);
        player.stun(&mut world);

        let mut reached = false;
        for _ in 0..60 {
            assert_eq!(objects.update(&mut world, &player, dt).fiend_hits, 0);
            player.update(&mut world, Controls { right: true, ..Default::default() }, &mut level);
            assert!(!player.can_interact());
            if objects.step(&mut world, &mut player).checkpoint {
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
        // resetStunned revives the player, retaining the previous rewind speed
        // until the following update takes the ordinary movement branch.
        assert!(player.scroll_speed() > 0.0);
        player.update(&mut world, Controls::default(), &mut level);
        assert_eq!(player.scroll_speed(), 0.0);
    }

    #[test]
    fn moving_trap_disables_ground_fiend_without_hurting_player() {
        let mut world = World::with_bounds(-1024.0, 0.0, 2944.0, 1080.0);
        let mut player = Player::new(&mut world, 300.0, 990.0);
        let trap = world.add(Trap::body(400.0, 0.0));
        let fiend = Fiend::new(0.8);
        let hand = world.add(Body::kinematic_circle((680.0, 953.5), fiend.radius()));
        let mut objects = LevelObjects {
            objects: vec![(trap, Object::Trap(Trap::default())), (hand, Object::Fiend(fiend))],
            rock_radius: 228.0,
            orb_half_size: 45.0,
            bob_tick: 0,
        };
        for _ in 0..90 {
            objects.update_traps(&mut world, 0.0, true, false, true);
            let events = objects.update(&mut world, &player, crate::FIXED_STEP as f32);
            assert_eq!(events.fiend_hits, 0);
            objects.step_with_interact(&mut world, &mut player, true);
        }
        assert!(matches!(&objects.objects[1].1, Object::Fiend(fiend) if fiend.trapped()));
        let events = objects.update(&mut world, &player, crate::FIXED_STEP as f32);
        assert_eq!(events.fiend_hits, 0);
    }

    #[test]
    fn spikes_damage_once_then_allow_stunned_recovery() {
        let mut world = World::with_bounds(-1024.0, 0.0, 2944.0, 1080.0);
        let mut player = Player::new(&mut world, 500.0, 990.0);
        let spikes = world.add(Body::kinematic_box((650.0, 1080.0), SPIKE_WIDTH, SPIKE_HEIGHT * 0.8, 0.0));
        let mut objects = LevelObjects {
            objects: vec![(spikes, Object::Spikes { pending: false })],
            rock_radius: 228.0, orb_half_size: 45.0, bob_tick: 0,
        };
        objects.step(&mut world, &mut player);
        assert!(world.contacts.iter().all(|c| c.body_a != spikes && c.body_b != spikes));
        let events = objects.update(&mut world, &player, crate::FIXED_STEP as f32);
        assert_eq!(events.spike_hits, 1);
        assert_eq!(events.fiend_hits, 0);
        player.stun(&mut world);
        objects.step(&mut world, &mut player);
        assert_eq!(objects.update(&mut world, &player, crate::FIXED_STEP as f32).spike_hits, 0);
    }

    #[test]
    fn trap_hint_is_visible_for_five_seconds_at_player_position() {
        let mut world = World::with_bounds(-1024.0, 0.0, 2944.0, 1080.0);
        let mut player = Player::new(&mut world, 500.0, 990.0);
        let checkpoint = world.add(Body::kinematic_box((500.0, 540.0), CHECKPOINT_WIDTH, 1080.0, 0.0));
        let mut objects = LevelObjects {
            objects: vec![(checkpoint, Object::HintCheckpoint(CheckpointHint { text: TRAP_HINT, remaining: 0.0, position: (0.0, 780.0) }))],
            rock_radius: 228.0, orb_half_size: 45.0, bob_tick: 0,
        };
        assert_eq!(objects.step(&mut world, &mut player).hint_checkpoint, Some(checkpoint));
        objects.show_checkpoint_hint(checkpoint, 500.0);
        let dt = crate::FIXED_STEP as f32;
        for _ in 0..299 { objects.update(&mut world, &player, dt); }
        assert!(matches!(&objects.objects[0].1, Object::HintCheckpoint(hint) if hint.remaining > 0.0 && hint.position == (500.0, 780.0)));
        for _ in 0..2 { objects.update(&mut world, &player, dt); }
        assert!(matches!(&objects.objects[0].1, Object::HintCheckpoint(hint) if hint.remaining == 0.0));
    }

    #[test]
    fn pond_boost_applies_before_physics_and_ends_on_landing() {
        use crate::objects::player::{Controls, Level};
        let mut world = World::with_bounds(-1024.0, 0.0, 2944.0, 1080.0);
        let mut player = Player::new(&mut world, 400.0, 990.0);
        let pond = world.add(Body::kinematic_box((500.0, 880.0), pond::WIDTH, pond::HEIGHT, 0.0));
        let mut objects = LevelObjects {
            objects: vec![(pond, Object::Pond(Pond::new(1080.0, 1)))],
            rock_radius: 228.0, orb_half_size: 45.0, bob_tick: 0,
        };
        let mut level = Level { progress: 0, checkpoint: 0, mid_tile_x: 0.0 };
        let contacts = objects.step(&mut world, &mut player);
        assert_eq!(contacts.boosts, 1);
        // Callback sets -1380 after damping, then gravity adds 30 px/s.
        assert!((world.bodies[player.body].velocity_px().1 + 1350.0).abs() < 0.001);
        assert!(world.contacts.iter().all(|c| c.body_a != pond && c.body_b != pond));

        // Above y=780, another overlap must not relaunch the player.
        world.bodies[player.body].position[1] = crate::physics::pxmi(700.0);
        assert_eq!(objects.step(&mut world, &mut player).boosts, 0);
        player.update(&mut world, Controls { right: true, ..Default::default() }, &mut level);
        assert!((world.bodies[player.body].velocity_px().0 - 1000.0).abs() < 0.001);

        world.deactivate_kinematic(pond);
        for _ in 0..180 {
            player.update(&mut world, Controls::default(), &mut level);
            objects.step(&mut world, &mut player);
        }
        player.update(&mut world, Controls { right: true, ..Default::default() }, &mut level);
        assert!((world.bodies[player.body].velocity_px().0 - 400.0 / 0.9).abs() < 0.001);
    }

    #[test]
    fn block_can_be_dragged_at_floor_and_stood_on_when_airborne() {
        use crate::objects::player::{Controls, Level};
        let mut world = World::with_bounds(-1024.0, 0.0, 2944.0, 1080.0);
        let mut player = Player::new(&mut world, 500.0, 990.0);
        for _ in 0..40 { world.step(crate::FIXED_STEP, &mut |_, _| true); }
        let block = world.add(Body::kinematic_box((650.0, 1180.0), puzzle_block::WIDTH, puzzle_block::HEIGHT, 0.0));
        let mut objects = LevelObjects {
            objects: vec![(block, Object::PuzzleBlock(PuzzleBlock::default()))],
            rock_radius: 228.0, orb_half_size: 45.0, bob_tick: 0,
        };
        objects.step_with_interact(&mut world, &mut player, true);
        assert_eq!(player.drag, Some(block));
        assert!(world.contacts.iter().all(|c| c.body_a != block && c.body_b != block));

        let mut level = Level { progress: 0, checkpoint: 0, mid_tile_x: 0.0 };
        for _ in 0..12 {
            objects.update_blocks(&mut world, &player, true, false, true);
            player.update(&mut world, Controls { right: true, ..Default::default() }, &mut level);
            objects.step_with_interact(&mut world, &mut player, true);
        }
        assert!((world.bodies[block].position_px().0 - 730.0).abs() < 0.001);
        objects.update_blocks(&mut world, &player, false, false, false);
        objects.step_with_interact(&mut world, &mut player, false);
        assert_eq!(player.drag, None);
        assert_eq!(world.bodies[block].velocity_px().0, 0.0);

        // Fall onto the top of the same block. It is solid above floor level.
        world.bodies[player.body].position = [crate::physics::pxmi(730.0), crate::physics::pxmi(600.0)];
        world.bodies[player.body].velocity = [0.0; 2];
        for _ in 0..120 {
            player.update(&mut world, Controls::default(), &mut level);
            objects.step(&mut world, &mut player);
        }
        assert!((world.bodies[player.body].position_px().1 - 790.1).abs() < 0.02);
        assert!(player.can_jump(&world));
        assert!(!player.at_floor(&world));
    }

    #[test]
    fn recovered_player_can_be_hit_during_fiend_animation_cooldown() {
        use crate::objects::player::{Controls, Level};
        let mut world = World::with_bounds(-1024.0, 0.0, 2944.0, 1080.0);
        let mut player = Player::new(&mut world, 500.0, 990.0);
        let fiend = Fiend::new(0.8);
        let id = world.add(Body::kinematic_circle((600.0, 953.5), fiend.radius()));
        let mut objects = LevelObjects {
            objects: vec![(id, Object::Fiend(fiend))],
            rock_radius: 228.0, orb_half_size: 45.0, bob_tick: 0,
        };
        let mut level = Level { progress: 10, checkpoint: 5, mid_tile_x: 0.0 };
        let dt = crate::FIXED_STEP as f32;
        objects.step(&mut world, &mut player);
        assert_eq!(objects.update(&mut world, &player, dt).fiend_hits, 1);
        player.update(&mut world, Controls::default(), &mut level);
        assert!(player.take_damage());
        assert!(!player.take_damage());
        player.reach_checkpoint();
        player.update(&mut world, Controls::default(), &mut level);
        assert!(player.can_interact());
        objects.step(&mut world, &mut player);
        // A second hit costs a life, but doesn't restart the sound/attack pose.
        assert_eq!(objects.update(&mut world, &player, dt).fiend_hits, 0);
        player.update(&mut world, Controls::default(), &mut level);
        assert!(player.take_damage());
        assert!(!player.can_interact());
    }

}
