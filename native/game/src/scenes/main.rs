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
        }
        // ESC / Start works even during the intro, as on web.
        if self.leaving.is_none() && engine.input.pressed(Action::Quit) {
            self.leave(Exit::Menu);
        }

        self.player.advance_timers(dt);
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

        let ready = self.intro_fading && self.leaving.is_none();

        // Main.js updates objects first, using the previous frame's scroll speed.
        self.objects.update_traps(
            &mut self.world, self.player.scroll_speed(), engine.input.held(Action::Interact),
            engine.input.held(Action::Left), engine.input.held(Action::Right),
        );
        self.objects.update_blocks(
            &mut self.world, &self.player, engine.input.held(Action::Interact),
            engine.input.held(Action::Left), engine.input.held(Action::Right),
        );
        let events = self.objects.update_gameplay(&mut self.world, &self.player, dt, ready);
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

        if events.fiend_hits > 0 {
            if let Ok(channel) = Channel::all().play(engine.assets.sound("fiend-hit"), 0) {
                channel.set_volume((FIEND_HIT_VOLUME * sdl2::mixer::MAX_VOLUME as f32).round() as i32);
            }
        }
        // Main.js tests for zero health before Player.update applies the
        // pending hit. Defeat transitions therefore start on the next tick.
        if ready && self.health == 0 {
            self.leave(Exit::Restart);
        }

        // game.ready is set when the intro starts fading; until then update()
        // returns before the player is updated. Physics steps regardless.
        if ready && self.leaving.is_none() {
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
        if self.player.take_damage() {
            self.health = self.health.saturating_sub(1);
        }
        let contacts = self.objects.step_with_interact(&mut self.world, &mut self.player, engine.input.held(Action::Interact));
        for _ in 0..contacts.boosts {
            if let Ok(channel) = Channel::all().play(engine.assets.sound("girl-boost"), 0) {
                channel.set_volume((0.6 * sdl2::mixer::MAX_VOLUME as f32).round() as i32);
            }
        }
        if contacts.checkpoint {
            if self.progress.progress > self.progress.checkpoint || !self.player.can_interact() {
                if let Some(checkpoint) = contacts.hint_checkpoint {
                    self.objects.show_checkpoint_hint(checkpoint, self.player.sprite_position(&self.world).0);
                }
            }
            if self.progress.progress > self.progress.checkpoint {
                self.objects.clear_behind(engine, &mut self.world);
            }
            self.progress.checkpoint = self.progress.progress;
            self.player.reach_checkpoint();
        }
        if contacts.finish && ready && self.leaving.is_none() {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{Screen, input::Input};

    #[test]
    fn exit_fades_keep_physics_and_object_updates_running() -> Result<(), String> {
        // This is the only SDL-backed test; all other regression tests use
        // plain game state. Dummy drivers keep it silent and windowless.
        sdl2::hint::set("SDL_VIDEODRIVER", "dummy");
        sdl2::hint::set("SDL_AUDIODRIVER", "dummy");
        let sdl = sdl2::init()?;
        let video = sdl.video()?;
        let _audio = sdl.audio()?;
        let _image = sdl2::image::init(sdl2::image::InitFlag::PNG)?;
        let _mixer = sdl2::mixer::init(sdl2::mixer::InitFlag::MP3)?;
        sdl2::mixer::open_audio(44_100, sdl2::mixer::DEFAULT_FORMAT, 2, 1024)?;
        sdl2::mixer::allocate_channels(16);
        let window = video.window("fade regression", 960, 544).hidden().build().map_err(|e| e.to_string())?;
        let canvas = window.into_canvas().software().build().map_err(|e| e.to_string())?;
        let input = Input::new(sdl.game_controller()?, Screen::fit((960, 544)));
        let mut engine = Engine::new(canvas, input)?;
        engine.input.inject(Action::Right);
        assert!(engine.input.held(Action::Right));
        assert!(engine.input.pressed(Action::Right));
        engine.input.finish_update();
        assert!(!engine.input.held(Action::Right));
        let down = sdl2::event::Event::KeyDown {
            timestamp: 0, window_id: 0, keycode: Some(sdl2::keyboard::Keycode::Right),
            scancode: None, keymod: sdl2::keyboard::Mod::NOMOD, repeat: false,
        };
        engine.input.handle(&down);
        assert!(engine.input.held(Action::Right));
        engine.input.handle(&sdl2::event::Event::Window {
            timestamp: 0, window_id: 0, win_event: sdl2::event::WindowEvent::FocusLost,
        });
        assert!(!engine.input.held(Action::Right));
        engine.input.handle(&down);
        engine.input.handle(&sdl2::event::Event::ControllerDeviceRemoved { timestamp: 0, which: 123 });
        assert!(!engine.input.held(Action::Right));
        let mut preload = super::super::preload(SceneId::Main(1));
        while preload.update(&mut engine, crate::FIXED_STEP as f32)?.is_none() {}
        for exit in [Exit::Menu, Exit::Restart, Exit::Complete] {
            let mut scene = Main::new(&mut engine, 1)?;
            scene.intro_fading = true;
            scene.progress.progress = 12;
            let dt = crate::FIXED_STEP as f32;
            // Put the player at the scrolling threshold and start right movement.
            scene.world.bodies[scene.player.body].position[0] = crate::physics::pxmi(545.0);
            scene.player.update(&mut scene.world, Controls { right: true, ..Default::default() }, &mut scene.progress);
            scene.world.bodies[scene.player.body].set_velocity_y_px(-100.0);
            let player_y = scene.player.sprite_position(&scene.world).1;
            // Body 5 is the first level object's rock, after four walls and player.
            let rock_x = scene.world.bodies[5].position_px().0;
            let progress = scene.progress.progress;
            scene.leave(exit);
            assert!(scene.update(&mut engine, dt)?.is_none());
            assert!(scene.player.sprite_position(&scene.world).1 < player_y);
            assert!(scene.world.bodies[5].position_px().0 < rock_x);
            assert_eq!(scene.progress.progress, progress, "player controls must stop during exit");
            assert!(scene.bottom_tile_x < 0.0);
            assert!(scene.leaving.as_ref().unwrap().0.background_alpha.value() > 0.0);
        }
        Channel::all().halt();
        drop(engine);
        sdl2::mixer::close_audio();
        Ok(())
    }
}
