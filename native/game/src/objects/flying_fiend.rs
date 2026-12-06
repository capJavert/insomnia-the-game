// FlyingFiend.js: hover, dive past the player, and fade after a hit.

use sdl2::rect::FRect;

use crate::engine::sprite::{Animations, FrameId, frame_names};
use crate::engine::{Engine, GAME_HEIGHT, GAME_WIDTH};
use crate::physics::Body;

pub const ATLAS: &str = "flying-shadow";
const HOVER_SPEED: f64 = 50.0;
const DIVE_SPEED: f64 = 570.0;
const DIVE_RANGE: f64 = 500.0;
const FADE_SECONDS: f32 = 0.5;

#[derive(Clone, Copy)]
pub struct FrameSizes {
    pub idle: (u32, u32),
    pub dive: (u32, u32),
}

impl FrameSizes {
    pub fn from_engine(engine: &Engine) -> Self {
        let idle = engine.assets.frame(ATLAS, &FrameId::Name("flying-shadow-idle1".to_owned()));
        let dive = engine.assets.frame(ATLAS, &FrameId::Name("flying-shadow-left-atk1".to_owned()));
        Self { idle: (idle.width(), idle.height()), dive: (dive.width(), dive.height()) }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IdleSound {
    Play,
    Stop,
}

#[derive(Clone, Copy)]
enum Direction {
    Left,
    Right,
}

enum Fade {
    Active,
    HitQueued,
    Fading(f32),
    Gone,
}

#[derive(Default)]
pub struct FlightEvents {
    pub sound: Option<IdleSound>,
    pub hit: bool,
    pub vanished: bool,
}

pub struct FlyingFiend {
    scale: f64,
    sizes: FrameSizes,
    poses: Animations,
    direction: Option<Direction>,
    hover_tick: u64,
    idle_started: bool,
    fade: Fade,
}

impl FlyingFiend {
    pub fn new(scale: f32, sizes: FrameSizes) -> Self {
        let mut poses = Animations::new(FrameId::Name("flying-shadow-idle1".to_owned()));
        poses.add("idle", frame_names("flying-shadow-idle", 1, 3), 9.0, true);
        poses.add("left-atk", frame_names("flying-shadow-left-atk", 1, 1), 11.0, true);
        poses.add("right-atk", frame_names("flying-shadow-right-atk", 1, 1), 11.0, true);
        Self { scale: f64::from(scale), sizes, poses, direction: None, hover_tick: 0, idle_started: false, fade: Fade::Active }
    }

    pub fn radius(&self) -> f64 {
        100.0 * self.scale
    }

    pub fn queue_attack(&mut self) -> bool {
        if matches!(self.fade, Fade::Active) {
            self.fade = Fade::HitQueued;
            true
        } else {
            false
        }
    }

    pub fn gone(&self) -> bool {
        matches!(self.fade, Fade::Gone)
    }

    fn dimensions(&self) -> (f64, f64) {
        let (w, h) = match self.poses.current() {
            Some("left-atk" | "right-atk") => self.sizes.dive,
            _ => self.sizes.idle,
        };
        (f64::from(w) * self.scale, f64::from(h) * self.scale)
    }

    pub fn half_width(&self) -> f64 {
        self.dimensions().0 / 2.0
    }

    pub fn update(&mut self, dt: f32, body: &mut Body, player_x: f64, scroll_speed: f64) -> FlightEvents {
        let mut events = FlightEvents::default();
        let (x, y) = body.position_px();
        let right_edge = x + self.half_width();
        match self.fade {
            Fade::HitQueued => {
                self.fade = Fade::Fading(0.0);
                events.hit = true;
            }
            Fade::Active if right_edge < 0.0 => {
                self.fade = Fade::Fading(0.0);
                events.sound = Some(IdleSound::Stop);
            }
            Fade::Fading(elapsed) if elapsed + dt >= FADE_SECONDS => {
                self.fade = Fade::Gone;
                events.sound = self.idle_started.then_some(IdleSound::Stop);
                self.idle_started = false;
                events.vanished = true;
                return events;
            }
            Fade::Fading(elapsed) => self.fade = Fade::Fading(elapsed + dt),
            Fade::Active => {}
            Fade::Gone => return events,
        }

        let second = crate::UPDATES_PER_SECOND;
        if self.direction.is_none() && self.hover_tick % second == 0 {
            let speed = if self.hover_tick == 0 { -HOVER_SPEED } else { HOVER_SPEED };
            body.set_velocity_y_px(speed);
            if matches!(self.fade, Fade::Active) && right_edge > 0.0 && right_edge <= f64::from(GAME_WIDTH) {
                events.sound = Some(IdleSound::Play);
            }
        }
        self.hover_tick = (self.hover_tick + 1) % (2 * second);

        if self.direction.is_none() || scroll_speed != 0.0 {
            body.set_velocity_x_px(scroll_speed);
        }
        if y > f64::from(GAME_HEIGHT) - self.dimensions().1 {
            body.set_velocity_y_px(0.0);
            let escape = if matches!(self.direction, Some(Direction::Left)) { -1.0 } else { 1.0 };
            body.set_velocity_x_px(escape * DIVE_SPEED * 2.5);
            events.sound = Some(IdleSound::Stop);
        } else {
            let distance = x - player_x;
            let in_range = distance < 0.0 || (0.0 < distance && distance < DIVE_RANGE);
            if self.direction.is_none() && in_range {
                let left = distance > 0.0;
                self.direction = Some(if left { Direction::Left } else { Direction::Right });
                self.poses.play(if left { "left-atk" } else { "right-atk" });
                // The web starts either dive moving left. The chosen direction
                // takes effect when the fiend reaches its low-flight threshold.
                body.set_velocity_x_px(-DIVE_SPEED);
                body.set_velocity_y_px(DIVE_SPEED);
                events.sound = Some(IdleSound::Stop);
            } else if !in_range {
                self.poses.play("idle");
            }
        }
        self.poses.update(dt);
        match events.sound {
            Some(IdleSound::Play) => self.idle_started = true,
            Some(IdleSound::Stop) if self.idle_started => self.idle_started = false,
            Some(IdleSound::Stop) => events.sound = None,
            None => {}
        }
        events
    }

    pub fn render(&self, engine: &mut Engine, x: f64, y: f64) -> Result<(), String> {
        let alpha = match self.fade {
            Fade::Fading(elapsed) => (255.0 * (1.0 - elapsed / FADE_SECONDS)).round() as u8,
            Fade::Gone => return Ok(()),
            _ => u8::MAX,
        };
        let src = engine.assets.frame(ATLAS, self.poses.frame());
        let (w, h) = self.dimensions();
        let dst = FRect::new((x - w / 2.0) as f32, (y - h / 2.0) as f32, w as f32, h as f32);
        engine.assets.set_alpha(ATLAS, alpha);
        let result = engine.canvas.copy_f(engine.assets.texture(ATLAS), src, dst);
        engine.assets.set_alpha(ATLAS, u8::MAX);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::World;

    #[test]
    fn level_one_flyers_spawn_above_the_floor_and_hover() {
        use crate::level_data::{ObjectKind, level};

        let mut world = World::with_bounds(-1024.0, 0.0, 2944.0, 1080.0);
        let sizes = FrameSizes { idle: (368, 295), dive: (338, 249) };
        let mut flyers = level(1).objects.iter().filter_map(|placement| {
            let ObjectKind::FlyingFiend { scale } = placement.kind else { return None };
            let mut enemy = FlyingFiend::new(scale, sizes);
            let id = world.add(Body::kinematic_circle(placement.screen_position(), enemy.radius()));
            enemy.update(crate::FIXED_STEP as f32, &mut world.bodies[id], 150.0, 0.0);
            Some(id)
        }).collect::<Vec<_>>().into_iter();

        for (x, y) in [(21300.0, 100.0), (25000.0, 100.0), (26000.0, 200.0), (33200.0, 150.0)] {
            let body = &world.bodies[flyers.next().unwrap()];
            let position = body.position_px();
            assert!((position.0 - x).abs() < 0.001 && (position.1 - y).abs() < 0.001);
            assert_eq!(body.velocity_px(), (0.0, -50.0));
        }
        assert!(flyers.next().is_none());
    }

    #[test]
    fn hover_dive_and_escape_match_the_web_object() {
        let sizes = FrameSizes { idle: (368, 295), dive: (338, 249) };
        let mut enemy = FlyingFiend::new(0.5, sizes);
        let mut world = World::with_bounds(-1024.0, 0.0, 2944.0, 1080.0);
        let id = world.add(Body::kinematic_circle((1000.0, 650.0), enemy.radius()));
        let dt = crate::FIXED_STEP as f32;
        // Samples from FlyingFiend.js with the sprite position synchronized
        // after each 1/60 s body step and the one-second bob timer enabled.
        let reference = [
            (19, (1000.0, 633.33333), (0.0, -50.0)),
            (61, (1000.0, 601.66667), (0.0, 50.0)),
            (62, (990.5, 611.16667), (-570.0, 570.0)),
            (68, (941.9, 668.16667), (-444.0, 570.0)),
            (88, (793.9, 858.16667), (-444.0, 570.0)),
            (114, (356.25, 962.66667), (-1425.0, 0.0)),
        ];
        for tick in 0..115 {
            let player_x = if tick < 62 { 300.0 } else { 600.0 };
            let scroll = if (65..69).contains(&tick) { -444.0 } else { 0.0 };
            let flight = enemy.update(dt, &mut world.bodies[id], player_x, scroll);
            if tick == 0 {
                assert_eq!(flight.sound, Some(IdleSound::Play));
            } else if tick == 62 {
                assert_eq!(flight.sound, Some(IdleSound::Stop));
            }
            world.step(crate::FIXED_STEP, &mut |_, _| true);
            if let Some((_, (expected_x, expected_y), (expected_vx, expected_vy))) =
                reference.iter().find(|row| row.0 == tick)
            {
                let (x, y) = world.bodies[id].position_px();
                let (vx, vy) = world.bodies[id].velocity_px();
                assert!((x - expected_x).abs() < 0.001 && (y - expected_y).abs() < 0.001, "step {tick}: ({x}, {y})");
                assert!((vx - expected_vx).abs() < 0.001 && (vy - expected_vy).abs() < 0.001, "step {tick}: ({vx}, {vy})");
            }
        }

        assert!(enemy.queue_attack());
        assert!(!enemy.queue_attack());
        assert!(enemy.update(dt, &mut world.bodies[id], 600.0, 0.0).hit);
        for _ in 0..crate::UPDATES_PER_SECOND / 2 {
            assert!(!enemy.queue_attack());
            assert!(!enemy.update(dt, &mut world.bodies[id], 600.0, 0.0).hit);
        }
        assert!(enemy.gone());
    }
}
