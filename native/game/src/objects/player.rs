// objects/Player.js: the girl's body, movement, animations and stun recovery.

use std::collections::VecDeque;

use crate::engine::sprite::{frame_names, Animations, FrameId};
use crate::engine::Engine;
use crate::physics::{Body, BodyId, World};

const ATLAS: &str = "girl";
const FPS: f32 = 11.0;
// P2 enables the body with the sprite anchored at its center.
const ANCHOR: (f32, f32) = (0.5, 0.5);
const RADIUS: f64 = 90.0;
// Player.js sets angularDamping 1, which has no effect with fixedRotation.
const MASS: f64 = 1.0;
const SPEED: f64 = 400.0;
const STUN_REWIND_SPEED: f64 = -1200.0;
const JUMP_SPEED: f64 = 980.0;
const FALLING_SPEED: f64 = 250.0;
const BODY_OFFSET: f64 = 10.0;
const FALLING_OFFSET: f64 = -50.0;
/// Moving left below this x scrolls the world back instead.
const LEFT_LIMIT: f64 = 200.0;
/// Moving right stops at game.width / 3 - 98; past it the world scrolls.
const RIGHT_LIMIT: f64 = 1920.0 / 3.0 - 98.0;

/// Cursor keys / touch zones as Player.update reads them (isDown).
#[derive(Clone, Copy, Default)]
pub struct Controls {
    pub left: bool,
    pub right: bool,
    pub up: bool,
}

/// Game state Player.update reads and changes besides its own: game.progress,
/// game.checkpoint and the level background's tilePosition.x.
pub struct Level {
    pub progress: i64,
    pub checkpoint: i64,
    pub mid_tile_x: f64,
}

pub struct Player {
    pub body: BodyId,
    pub drag: Option<BodyId>,
    animations: Animations,
    /// body.offset.y: the sprite is drawn this far below the body.
    offset_y: f64,
    jumping: bool,
    stunned: bool,
    checkpoint_reached: bool,
    pond_boost: bool,
    boost_clock: f64,
    boost_deadlines: VecDeque<f64>,
    damage_bounce: bool,
    damage_taken: bool,
    /// Movement divisor: 0.9 on the ground, 1.1 in the air, 0.4 pond boost.
    modifier: f64,
    /// World scroll speed set while the player pushes past a screen edge.
    speed: f64,
}

impl Player {
    /// Main.create: `new Player(game, 150, height - 95)`.
    pub fn new(world: &mut World, x: f64, y: f64) -> Self {
        let body = world.add(Body::dynamic_circle((x, y), RADIUS, MASS));
        // Phaser shows an atlas sprite's first frame until an animation plays.
        let mut animations = Animations::new(FrameId::Name("girl-falling1".to_owned()));
        animations.add("idle", frame_names("girl-idle", 1, 3), FPS, true);
        animations.add("right", frame_names("girl-right", 1, 3), FPS, true);
        animations.add("left", frame_names("girl-left", 1, 3), FPS, true);
        animations.add("jump", frame_names("girl-jump", 1, 1), FPS, true);
        animations.add("falling", frame_names("girl-falling", 1, 2), FPS, true);
        Self {
            body,
            drag: None,
            animations,
            offset_y: BODY_OFFSET,
            jumping: false,
            stunned: false,
            checkpoint_reached: false,
            pond_boost: false,
            boost_clock: 0.0,
            boost_deadlines: VecDeque::new(),
            damage_bounce: false,
            damage_taken: false,
            modifier: 1.0,
            speed: 0.0,
        }
    }

    /// Player.checkIfCanJump: touching something below, judged from the
    /// contacts of the last physics step.
    pub fn can_jump(&self, world: &World) -> bool {
        world.contacts.iter().any(|c| {
            if c.body_a != self.body && c.body_b != self.body {
                return false;
            }
            // Normal dot p2's up axis, flipped when the normal points out of the player.
            let d = c.normal_a[1];
            (if c.body_a == self.body { -d } else { d }) > 0.5
        })
    }

    /// Player.update, run before each physics step once the game is ready.
    /// Returns true when the drop sound should play (landing after a jump).
    pub fn update(&mut self, world: &mut World, keys: Controls, level: &mut Level) -> bool {
        let mut landed = false;
        let can_jump = self.can_jump(world);
        if self.pond_boost {
            self.modifier = 0.4;
            // Player.js schedules this on every boosted update. Earlier
            // deadlines can therefore end a later boost, even after landing.
            self.boost_deadlines.push_back(self.boost_clock + 4.0);
        } else if !can_jump {
            self.modifier = 1.1;
        } else {
            self.modifier = 0.9;
            if self.jumping {
                self.jumping = false;
                landed = true;
            }
        }

        if self.stunned {
            if self.checkpoint_reached {
                self.stunned = false;
                self.checkpoint_reached = false;
                self.damage_bounce = false;
            } else {
                self.speed = STUN_REWIND_SPEED;
                level.mid_tile_x += 15.0 / self.modifier;
                level.progress -= 3;
            }
        } else {
            world.bodies[self.body].set_velocity_x_px(0.0);
            self.speed = 0.0;
        }

        let x = world.bodies[self.body].position_px().0;
        if self.damage_bounce && !self.stunned {
            self.stunned = true;
            self.damage_taken = true;
        } else if keys.left && !self.stunned {
            if x > LEFT_LIMIT {
                world.bodies[self.body].set_velocity_x_px(-SPEED / self.modifier);
            } else if level.progress > level.checkpoint {
                self.speed = -SPEED;
                level.mid_tile_x += 4.0 / self.modifier;
                level.progress -= 1;
            }
            if can_jump {
                self.animations.play(if level.progress > 0 || x > LEFT_LIMIT { "left" } else { "idle" });
            }
        } else if keys.right && !self.stunned {
            if RIGHT_LIMIT > x {
                world.bodies[self.body].set_velocity_x_px(SPEED / self.modifier);
            } else {
                self.speed = SPEED;
                level.mid_tile_x -= 4.0 / self.modifier;
                level.progress += 1;
            }
            if can_jump {
                self.animations.play("right");
            }
        } else if can_jump {
            self.animations.play("idle");
        }

        if keys.up && can_jump && !self.stunned {
            self.animations.play("jump");
            self.jumping = true;
            world.bodies[self.body].set_velocity_y_px(-JUMP_SPEED);
        }

        let falling = world.bodies[self.body].velocity_px().1 > FALLING_SPEED;
        if !can_jump && falling {
            if self.jumping {
                self.offset_y = FALLING_OFFSET;
                self.animations.play("falling");
            }
        } else {
            if self.jumping && self.animations.current() == Some("falling") {
                self.animations.stop();
                self.jumping = false;
            }
            self.offset_y = BODY_OFFSET;
        }
        // The movement/jump/falling checks call checkIfCanJump, whose
        // ground-contact side effect clears pondBoost in the web build.
        if can_jump {
            self.pond_boost = false;
        }
        landed
    }

    pub fn queue_damage(&mut self) {
        self.damage_bounce = true;
    }

    pub fn can_take_hit(&self) -> bool {
        !self.damage_bounce && !self.stunned
    }

    pub fn take_damage(&mut self) -> bool {
        std::mem::take(&mut self.damage_taken)
    }

    pub fn advance_timers(&mut self, dt: f32) {
        self.boost_clock += f64::from(dt);
        while self.boost_deadlines.front().is_some_and(|&deadline| deadline <= self.boost_clock) {
            self.boost_deadlines.pop_front();
            self.pond_boost = false;
        }
    }

    /// Player.touchingDown checks the sprite height, rather than contacts.
    pub fn at_floor(&self, world: &World) -> bool {
        self.sprite_position(world).1 > 1000.0
    }

    pub fn pond_boost(&mut self, body: &mut Body) {
        self.animations.play("jump");
        self.jumping = true;
        self.pond_boost = true;
        body.set_velocity_y_px(-1380.0);
    }

    pub fn is_jumping(&self) -> bool {
        self.jumping
    }

    #[cfg(test)]
    pub fn stun(&mut self, _world: &mut World) {
        self.stunned = true;
        self.damage_bounce = true;
    }

    pub fn reach_checkpoint(&mut self) {
        self.checkpoint_reached = self.stunned;
    }

    pub fn idle(&mut self) {
        self.animations.play("idle");
    }

    pub fn can_interact(&self) -> bool {
        !self.stunned
    }

    /// Player.getSpeed: how fast level objects move while the world scrolls.
    pub fn scroll_speed(&self) -> f64 {
        if self.speed != 0.0 { -self.speed / self.modifier } else { 0.0 }
    }

    pub fn animate(&mut self, dt: f32) {
        self.animations.update(dt);
    }

    /// Sprite position: body position plus body.offset (Phaser 2.6.2 postUpdate).
    pub fn sprite_position(&self, world: &World) -> (f64, f64) {
        let (x, y) = world.bodies[self.body].position_px();
        (x, y + self.offset_y)
    }

    pub fn render(&self, engine: &mut Engine, world: &World, opacity: u8) -> Result<(), String> {
        if self.stunned {
            return Ok(());
        }
        let (x, y) = self.sprite_position(world);
        engine.assets.set_alpha(ATLAS, opacity);
        let result = engine.draw_frame(ATLAS, self.animations.frame(), (x as f32, y as f32), ANCHOR);
        engine.assets.set_alpha(ATLAS, u8::MAX);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f64 = 1.0 / 60.0;
    const TRACES: &str = include_str!("../../tests/fixtures/web_player_traces.txt");

    struct Row {
        x: f64,
        y: f64,
        vx: f64,
        vy: f64,
        ground: bool,
        anim: char,
        offset: f64,
    }

    fn web_traces() -> Vec<(String, Vec<Row>)> {
        let mut out: Vec<(String, Vec<Row>)> = Vec::new();
        for line in TRACES.lines() {
            if let Some(name) = line.strip_prefix('#') {
                if !name.is_empty() && !name.starts_with(' ') {
                    out.push((name.to_owned(), Vec::new()));
                }
                continue;
            }
            let f: Vec<&str> = line.split(' ').collect();
            let n = |i: usize| f[i].parse::<f64>().unwrap();
            out.last_mut().unwrap().1.push(Row {
                x: n(0),
                y: n(1),
                vx: n(2),
                vy: n(3),
                ground: f[4] == "1",
                anim: f[5].chars().next().unwrap(),
                offset: n(6),
            });
        }
        out
    }

    /// Replays the scenarios recorded in the fixture header, in order.
    fn simulate() -> Vec<(String, Vec<Row>)> {
        let mut world = World::with_bounds(-1024.0, 0.0, 1920.0 + 1024.0, 1080.0);
        let mut player = Player::new(&mut world, 150.0, 1080.0 - 95.0);
        let mut level = Level { progress: 0, checkpoint: 0, mid_tile_x: 0.0 };
        let mut out = Vec::new();

        let record = |player: &Player, world: &World| {
            let body = &world.bodies[player.body];
            let ((x, y), (vx, vy)) = (body.position_px(), body.velocity_px());
            // Before any play() Phaser's currentAnim is the last one added ("falling").
            let anim = player.animations.current().unwrap_or("falling").chars().next().unwrap();
            Row { x, y, vx, vy, ground: player.can_jump(world), anim, offset: player.offset_y }
        };
        let mut run = |name: &str, steps: usize, ready: bool, keys: &dyn Fn(usize) -> Controls, out: &mut Vec<(String, Vec<Row>)>| {
            let mut rows = Vec::new();
            for i in 0..steps {
                if ready {
                    player.update(&mut world, keys(i), &mut level);
                }
                world.step(STEP, &mut |_, _| true);
                rows.push(record(&player, &world));
            }
            if !name.is_empty() {
                out.push((name.to_owned(), rows));
            }
        };
        let none = |_: usize| Controls::default();
        run("settle", 40, false, &none, &mut out);
        // Waiting for the intro (game.ready) and the first rest gap.
        run("", 200, false, &none, &mut out);
        run("", 30, true, &none, &mut out);
        run("walkRight", 60, true, &|i| Controls { right: i < 40, ..Default::default() }, &mut out);
        run("", 30, true, &none, &mut out);
        run("walkLeft", 60, true, &|i| Controls { left: i < 40, ..Default::default() }, &mut out);
        run("", 30, true, &none, &mut out);
        run("jump", 100, true, &|i| Controls { up: i < 1, ..Default::default() }, &mut out);
        run("", 30, true, &none, &mut out);
        run("jumpRight", 100, true, &|i| Controls { right: i < 80, up: i < 1, ..Default::default() }, &mut out);
        out
    }

    #[test]
    fn walking_jumping_and_scrolling_match_at_different_render_rates() {
        use std::time::Duration;

        let simulate = |fps: u64| {
            let mut clock = crate::UpdateClock::default();
            let mut world = World::with_bounds(-1024.0, 0.0, 2944.0, 1080.0);
            let mut player = Player::new(&mut world, 150.0, 985.0);
            let mut level = Level { progress: 0, checkpoint: 0, mid_tile_x: 0.0 };
            let platform = world.add(crate::physics::Body::kinematic_box((1120.0, 1040.0), 180.0, 40.0, 0.0));
            let mut motion = Vec::new();
            let mut previous_frame = 0;
            for frame in 1..=4 * fps {
                let frame_time = frame * crate::NANOS_PER_SECOND / fps;
                let steps = clock.steps_due(Duration::from_nanos(frame_time - previous_frame));
                previous_frame = frame_time;
                for _ in 0..steps {
                    let step = motion.len();
                    world.bodies[platform].set_velocity_x_px(player.scroll_speed());
                    let keys = Controls {
                        right: step >= 20,
                        up: step == 92,
                        ..Default::default()
                    };
                    player.update(&mut world, keys, &mut level);
                    world.step(crate::FIXED_STEP, &mut |_, _| true);
                    motion.push((
                        world.bodies[player.body].position_px(),
                        world.bodies[platform].position_px(),
                    ));
                }
            }
            motion
        };

        let baseline = simulate(60);
        assert_eq!(baseline.len(), 240);
        assert!(baseline.iter().any(|&(player, _)| player.1 < 850.0));
        let (_, (platform_x, _)) = baseline.last().unwrap();
        assert!(*platform_x < 1120.0);
        for fps in [30, 40, 120] {
            assert_eq!(simulate(fps), baseline, "{fps} FPS");
        }
    }

    #[test]
    fn matches_web_build_traces() {
        // The web values are rounded to 0.001; allow a little more for p2
        // storing vectors as float32.
        const POSITION: f64 = 0.005;
        const VELOCITY: f64 = 0.01;
        let ours = simulate();
        let web = web_traces();
        assert_eq!(ours.iter().map(|s| s.0.as_str()).collect::<Vec<_>>(), web.iter().map(|s| s.0.as_str()).collect::<Vec<_>>());
        let (mut worst_position, mut worst_velocity) = (0.0f64, 0.0f64);
        for ((name, ours), (_, web)) in ours.iter().zip(&web) {
            assert_eq!(ours.len(), web.len(), "{name}: step count");
            for (i, (o, w)) in ours.iter().zip(web).enumerate() {
                worst_position = worst_position.max((o.x - w.x).abs()).max((o.y - w.y).abs());
                worst_velocity = worst_velocity.max((o.vx - w.vx).abs()).max((o.vy - w.vy).abs());
                let at = format!("{name} step {i}: ours ({:.3}, {:.3}) v ({:.3}, {:.3}) web ({}, {}) v ({}, {})", o.x, o.y, o.vx, o.vy, w.x, w.y, w.vx, w.vy);
                assert!((o.x - w.x).abs() <= POSITION && (o.y - w.y).abs() <= POSITION, "position: {at}");
                assert!((o.vx - w.vx).abs() <= VELOCITY && (o.vy - w.vy).abs() <= VELOCITY, "velocity: {at}");
                assert_eq!(o.ground, w.ground, "ground: {at}");
                assert_eq!(o.anim, w.anim, "animation: {at}");
                assert_eq!(o.offset, w.offset, "offset: {at}");
            }
        }
        eprintln!("largest difference from web: position {worst_position:.4} px, velocity {worst_velocity:.4} px/s");
    }
    #[test]
    fn boost_timeout_and_older_deadlines_match_web_timers() {
        let mut world = World::with_bounds(-1024.0, 0.0, 2944.0, 1080.0);
        let mut player = Player::new(&mut world, 400.0, 700.0);
        let mut level = Level { progress: 0, checkpoint: 0, mid_tile_x: 0.0 };
        let keys = Controls { right: true, ..Default::default() };
        player.pond_boost(&mut world.bodies[player.body]);
        player.update(&mut world, keys, &mut level);
        player.advance_timers(3.0);
        assert!(player.pond_boost);
        player.update(&mut world, keys, &mut level);
        assert_eq!(world.bodies[player.body].velocity_px().0, 1000.0);
        player.advance_timers(1.0);
        assert!(!player.pond_boost);
        player.update(&mut world, keys, &mut level);
        assert!((world.bodies[player.body].velocity_px().0 - 400.0 / 1.1).abs() < 0.001);

        // A timer scheduled on the third second still fires at second seven,
        // even if the player starts a fresh boost shortly before that.
        player.advance_timers(2.0);
        player.pond_boost(&mut world.bodies[player.body]);
        player.update(&mut world, keys, &mut level);
        player.advance_timers(1.0);
        assert!(!player.pond_boost);
    }

    #[test]
    fn stun_retains_motion_and_rewinds_until_checkpoint_even_below_zero() {
        let mut world = World::with_bounds(-1024.0, 0.0, 2944.0, 1080.0);
        let mut player = Player::new(&mut world, 545.0, 700.0);
        let mut level = Level { progress: 1, checkpoint: 0, mid_tile_x: 0.0 };
        let right = Controls { right: true, ..Default::default() };
        player.update(&mut world, right, &mut level);
        let previous_speed = player.scroll_speed();
        level.progress = 1;
        world.bodies[player.body].set_velocity_x_px(-25.0);
        player.stun(&mut world);
        assert_eq!(world.bodies[player.body].velocity_px().0, -25.0);
        assert_eq!(player.scroll_speed(), previous_speed);
        player.update(&mut world, right, &mut level);
        assert_eq!(level.progress, -2);
        assert_eq!(world.bodies[player.body].velocity_px().0, -25.0);
        assert!(!player.can_interact());
        player.update(&mut world, right, &mut level);
        assert_eq!(level.progress, -5);
        assert!(!player.can_interact());
        player.reach_checkpoint();
        player.update(&mut world, Controls::default(), &mut level);
        assert!(player.can_interact());
        assert!(player.scroll_speed() > 0.0);
        player.update(&mut world, Controls::default(), &mut level);
        assert_eq!(player.scroll_speed(), 0.0);
        assert_eq!(world.bodies[player.body].velocity_px().0, 0.0);
    }

}
