// states/Main.js: the game scene, including the player, solid geometry,
// backgrounds, weather, HUD and level messages.

use sdl2::mixer::Channel;
use sdl2::pixels::Color;
use sdl2::rect::Rect;
use sdl2::render::BlendMode;

use super::{Scene, SceneId};
use crate::engine::input::Action;
use crate::engine::text::TextStyle;
use crate::engine::tween::{Timer, Tween};
use crate::engine::{Engine, GAME_HEIGHT, GAME_WIDTH};
use crate::level_data::{self, Level};
use crate::objects::player::{Controls, Level as Progress, Player};
use crate::objects::flying_fiend::IdleSound;
use crate::objects::level_objects::LevelObjects;
use crate::physics::World;
use crate::objects::weather::Weather;

/// Mixer channels reserved for the two background loops (see main.rs), so
/// sound effects never take them.
pub const RAIN_CHANNEL: Channel = Channel(0);
pub const WIND_CHANNEL: Channel = Channel(1);
const WIND_VOLUME: f32 = 0.2;

const START_HEALTH: u32 = 4;
const ORB_VOLUME: f32 = 0.08;
const FIEND_HIT_VOLUME: f32 = 0.3;
const FLYING_IDLE_VOLUME: f32 = 0.6;
const LOADING_TEXT: &str = "... Loading, please wait ...";
// Main.create: the player spawns at (150, height - 95) and P2 lets her settle.
const PLAYER_START: (f64, f64) = (150.0, GAME_HEIGHT as f64 - 95.0);
// game.world.setBounds(-1024, 0, width + 1024, height) before P2 starts.
const WORLD_LEFT: f64 = -1024.0;
// Phaser steps P2 by a fixed 1/60 s each frame (useElapsedTime = false).
const DROP_VOLUME: f32 = 0.1;
const INTRO_SECONDS: f32 = 4.0;
const INTRO_TEXT_FADE: f32 = 0.5;
const INTRO_BACKGROUND_FADE: f32 = 2.0;
// backgroundBottom.tilePosition.x -= 3 every frame, i.e. 180 px/s at 60 fps.
const GROUND_FOG_SPEED: f32 = -180.0;
const BOTTOM_KEY: &str = "background-bottom";

/// The black full-screen message with centered text: the level intro, which
/// fades out, and the loading message shown when leaving, which fades in.
struct Message {
    text: String,
    text_alpha: Tween,
    background_alpha: Tween,
}

impl Message {
    fn new(text: &str, from: f32, to: f32) -> Self {
        Self {
            text: text.to_owned(),
            text_alpha: Tween::new(from, to, INTRO_TEXT_FADE),
            background_alpha: Tween::new(from, to, INTRO_BACKGROUND_FADE),
        }
    }

    fn update(&mut self, dt: f32) {
        self.text_alpha.update(dt);
        self.background_alpha.update(dt);
    }

    fn render(&self, engine: &mut Engine) -> Result<(), String> {
        let canvas = &mut engine.canvas;
        canvas.set_blend_mode(BlendMode::Blend);
        canvas.set_draw_color(Color::RGBA(0, 0, 0, (self.background_alpha.value() * 255.0).round() as u8));
        canvas.fill_rect(Rect::new(0, 0, GAME_WIDTH, GAME_HEIGHT))?;
        canvas.set_blend_mode(BlendMode::None);
        let center = (GAME_WIDTH as f32 / 2.0, GAME_HEIGHT as f32 / 2.0);
        engine.text.draw(&mut engine.canvas, &self.text, &TextStyle::new(60), center, (0.5, 0.5), self.text_alpha.value())
    }
}

#[derive(Clone, Copy)]
enum Exit {
    Menu,
    Restart,
    Complete,
}

pub struct Main {
    level_id: u32,
    level: &'static Level,
    health: u32,
    orb_count: u32,
    progress: Progress,
    world: World,
    player: Player,
    objects: LevelObjects,
    weather: Weather,
    bottom_tile_x: f32,
    /// clearStartMessage fires after INTRO_SECONDS and starts the fade-out.
    intro_timer: Timer,
    intro: Option<Message>,
    intro_fading: bool,
    /// Fade out before switching scenes after quitting, defeat or completion.
    leaving: Option<(Message, Exit)>,
}

impl Main {
    pub fn new(engine: &mut Engine, level_id: u32) -> Result<Self, String> {
        let level = level_data::level(level_id);

        // New sound objects start playing once decoded; the menu paused the old ones.
        Channel::all().halt();
        RAIN_CHANNEL.set_volume(sdl2::mixer::MAX_VOLUME);
        RAIN_CHANNEL.play(engine.assets.sound("background-rain"), -1)?;
        WIND_CHANNEL.set_volume((WIND_VOLUME * sdl2::mixer::MAX_VOLUME as f32).round() as i32);
        WIND_CHANNEL.play(engine.assets.sound("background-wind"), -1)?;

        let mut world = World::with_bounds(WORLD_LEFT, 0.0, GAME_WIDTH as f64 - WORLD_LEFT, GAME_HEIGHT as f64);
        let player = Player::new(&mut world, PLAYER_START.0, PLAYER_START.1);

        let objects = LevelObjects::spawn(engine, &mut world, level.objects)?;

        Ok(Self {
            level_id,
            level,
            health: START_HEALTH,
            orb_count: 0,
            progress: Progress { progress: 0, checkpoint: 0, mid_tile_x: 0.0 },
            world,
            player,
            objects,
            weather: Weather::new(engine, level.fog)?,
            bottom_tile_x: 0.0,
            intro_timer: Timer::new(INTRO_SECONDS),
            intro: Some(Message::new(level.intro, 1.0, 1.0)),
            intro_fading: false,
            leaving: None,
        })
    }

    fn leave(&mut self, exit: Exit) {
        let text = if matches!(exit, Exit::Complete) && self.level_id == crate::LAST_LEVEL {
            "... Wake Up!! ..."
        } else {
            LOADING_TEXT
        };
        self.leaving = Some((Message::new(text, 0.0, 1.0), exit));
    }

    fn destination(&self, engine: &mut Engine, exit: Exit) -> SceneId {
        engine.save.record_score(self.level_id, self.progress.progress);
        match exit {
            Exit::Menu => SceneId::Menu,
            Exit::Restart => SceneId::Main(self.level_id),
            Exit::Complete => {
                let next_level = self.level_id + 1;
                if engine.save.progress().is_none_or(|unlocked| unlocked < next_level) {
                    engine.save.set_progress(next_level);
                }
                if next_level > crate::LAST_LEVEL {
                    Channel::all().halt();
                    SceneId::Credits
                } else {
                    SceneId::Main(next_level)
                }
            }
        }
    }

    fn render_sky(&self, engine: &mut Engine) -> Result<(), String> {
        let fill = self.level.fill;
        engine.canvas.set_draw_color(Color::RGB((fill >> 16) as u8, (fill >> 8) as u8, fill as u8));
        engine.canvas.fill_rect(Rect::new(0, 0, GAME_WIDTH, GAME_HEIGHT))?;

        // DayCycle: static sun on day levels, otherwise the moon; behind the
        // background art. Their rise/set tweens are disabled on web.
        if self.level.day {
            let width = engine.assets.texture("sun").query().width as f32;
            engine.draw_image("sun", (GAME_WIDTH as f32 / 2.0 - width / 2.0, 750.0), (0.0, 0.0), 1.0)
        } else {
            let x = (GAME_WIDTH - GAME_WIDTH / 4) as f32;
            engine.draw_image("moon", (x, 150.0 * self.level_id as f32), (0.0, 0.0), 1.0)
        }
    }

    fn render_hud(&self, engine: &mut Engine) -> Result<(), String> {
        let style = TextStyle::hud(28);
        engine.text.draw(&mut engine.canvas, &format!("Lives: {}", self.health), &style, (200.0, 60.0), (0.5, 0.5), 1.0)?;
        let orbs = format!("Orbs collected: {}", self.orb_count);
        engine.text.draw(&mut engine.canvas, &orbs, &style, ((GAME_WIDTH - 200) as f32, 60.0), (0.5, 0.5), 1.0)
    }
}

impl Scene for Main {
    fn update(&mut self, engine: &mut Engine, dt: f32) -> Result<Option<SceneId>, String> {
        if let Some((leaving, exit)) = &mut self.leaving {
            leaving.update(dt);
            if leaving.background_alpha.done() {
                let exit = *exit;
                return Ok(Some(self.destination(engine, exit)));
            }
            return Ok(None);
        }
        // ESC / Start works even during the intro, as on web.
        if engine.input.pressed(Action::Quit) {
            self.leave(Exit::Menu);
            return Ok(None);
        }

        self.bottom_tile_x += GROUND_FOG_SPEED * dt;
        self.weather.update(dt);

        if self.intro_timer.update(dt) {
            self.intro = Some(Message::new(self.level.intro, 1.0, 0.0));
            self.intro_fading = true;
        }
        if let Some(intro) = &mut self.intro {
            intro.update(dt);
            if self.intro_fading && intro.background_alpha.done() {
                self.intro = None;
            }
        }

        // Main.js updates objects first, using the previous frame's scroll speed.
        self.objects.update_traps(
            &mut self.world, self.player.scroll_speed(), engine.input.held(Action::Interact),
            engine.input.held(Action::Left), engine.input.held(Action::Right),
        );
        let events = self.objects.update_gameplay(&mut self.world, &self.player, dt, self.intro_fading);
        for (channel, sound) in events.flying_audio {
            match sound {
                IdleSound::Play => {
                    channel.set_volume((FLYING_IDLE_VOLUME * sdl2::mixer::MAX_VOLUME as f32).round() as i32);
                    let _ = channel.play(engine.assets.sound("flying-shadow-idle"), 0);
                }
                IdleSound::Stop => channel.halt(),
            }
        }
        let collected = events.orbs;
        if collected > 0 {
            self.orb_count += collected;
            self.health = (self.health + collected).min(START_HEALTH);
            for _ in 0..collected {
                if let Ok(channel) = Channel::all().play(engine.assets.sound("orb-collect"), 0) {
                    channel.set_volume((ORB_VOLUME * sdl2::mixer::MAX_VOLUME as f32).round() as i32);
                }
            }
        }

        let damaged = events.fiend_hits > 0 || events.spike_hits > 0;
        if damaged {
            if events.fiend_hits > 0 {
                if let Ok(channel) = Channel::all().play(engine.assets.sound("fiend-hit"), 0) {
                    channel.set_volume((FIEND_HIT_VOLUME * sdl2::mixer::MAX_VOLUME as f32).round() as i32);
                }
            }
            self.health = self.health.saturating_sub(1);
            self.player.stun(&mut self.world);
            if self.health == 0 {
                self.leave(Exit::Restart);
                return Ok(None);
            }
        }

        // game.ready is set when the intro starts fading; until then update()
        // returns before the player is updated. Physics steps regardless.
        if self.intro_fading && !damaged {
            let input = &engine.input;
            let keys = Controls {
                left: input.held(Action::Left),
                right: input.held(Action::Right),
                up: input.held(Action::Up) || input.held(Action::Confirm),
            };
            if self.player.update(&mut self.world, keys, &mut self.progress) {
                if let Ok(channel) = Channel::all().play(engine.assets.sound("girl-drop"), 0) {
                    channel.set_volume((DROP_VOLUME * sdl2::mixer::MAX_VOLUME as f32).round() as i32);
                }
            }
        }
        let contacts = self.objects.step_with_interact(&mut self.world, &mut self.player, engine.input.held(Action::Interact));
        for _ in 0..contacts.boosts {
            if let Ok(channel) = Channel::all().play(engine.assets.sound("girl-boost"), 0) {
                channel.set_volume((0.6 * sdl2::mixer::MAX_VOLUME as f32).round() as i32);
            }
        }
        if contacts.checkpoint {
            if self.progress.progress > self.progress.checkpoint || !self.player.can_interact() {
                if let Some(checkpoint) = contacts.trap_hint {
                    self.objects.show_trap_hint(checkpoint, self.player.sprite_position(&self.world).0);
                }
            }
            if self.progress.progress > self.progress.checkpoint {
                self.objects.clear_behind(engine, &mut self.world);
            }
            self.progress.checkpoint = self.progress.progress;
            self.player.reach_checkpoint();
        }
        if contacts.finish && self.intro_fading {
            self.player.idle();
            self.leave(Exit::Complete);
        }
        self.player.animate(dt);
        Ok(None)
    }

    fn render(&mut self, engine: &mut Engine) -> Result<(), String> {
        self.render_sky(engine)?;

        let mid_key = format!("background-mid-lvl{}", self.level_id);
        let mid_height = engine.assets.texture(&mid_key).query().height;
        engine.draw_tiled(&mid_key, Rect::new(0, (GAME_HEIGHT - mid_height) as i32, GAME_WIDTH, mid_height), self.progress.mid_tile_x as f32)?;
        let opacity = (self.health * u32::from(u8::MAX) / START_HEALTH) as u8;
        self.player.render(engine, &self.world, opacity)?;
        let bottom_height = engine.assets.texture(BOTTOM_KEY).query().height;
        engine.draw_tiled(BOTTOM_KEY, Rect::new(0, (GAME_HEIGHT - bottom_height) as i32, GAME_WIDTH, bottom_height), self.bottom_tile_x)?;
        self.objects.render(engine, &self.world)?;
        self.weather.render_rain(engine)?;
        self.weather.render_fog(engine)?;
        self.render_hud(engine)?;

        if let Some(intro) = &self.intro {
            intro.render(engine)?;
        }
        if let Some((leaving, _)) = &self.leaving {
            leaving.render(engine)?;
        }
        Ok(())
    }
}
