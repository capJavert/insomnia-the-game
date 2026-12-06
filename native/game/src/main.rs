// Insomnia: native port of the Phaser 2 web game in ../src, for desktop and PS Vita.
//
// Desktop: `insomnia [--scene NAME] [--level N] [--input A,B,..] [--shot SECONDS]`.
// --input presses the listed actions (left,right,up,down,confirm,back,interact,quit)
// one per update after loading, for scripted checks.
// --scene starts in menu|levels|controls|stats|credits|main (--level picks the
// level for main) after loading. With --shot the game runs on a fixed 1/60 s
// clock until SECONDS of game time have passed after loading, writes that
// frame to stdout as PNG and exits, for comparing against the web build.

mod engine;
mod level_data;
mod objects;
mod physics;
mod scenes;

use std::time::{Duration, Instant};

use sdl2::event::Event;
use sdl2::image::SaveSurface;
use sdl2::pixels::{Color, PixelFormatEnum};
use sdl2::surface::Surface;

use engine::input::{Action, Input};
use engine::{Engine, Screen};
use scenes::SceneId;

const SCREEN_WIDTH: u32 = 960;
const BACKGROUND_CHANNELS: i32 = 2;
const SCREEN_HEIGHT: u32 = 544;
/// Boot.js game.lastLvlId.
pub const LAST_LEVEL: u32 = 5;

const UPDATES_PER_SECOND: u64 = 60;
const FIXED_STEP: f64 = 1.0 / UPDATES_PER_SECOND as f64;
const NANOS_PER_SECOND: u64 = 1_000_000_000;
const MAX_CATCH_UP: Duration = Duration::from_millis(100);

#[derive(Default)]
struct UpdateClock {
    // Nanoseconds scaled by the update rate so 1/60 s stays exact.
    remainder: u64,
}

impl UpdateClock {
    fn steps_due(&mut self, elapsed: Duration) -> u64 {
        // Discard time past the catch-up budget after a long stall.
        let elapsed = elapsed.min(MAX_CATCH_UP).as_nanos() as u64;
        let scaled = self.remainder + elapsed * UPDATES_PER_SECOND;
        self.remainder = scaled % NANOS_PER_SECOND;
        scaled / NANOS_PER_SECOND
    }
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |flag: &str| args.iter().position(|arg| arg == flag).and_then(|i| args.get(i + 1));
    let shot_at = args.iter().any(|arg| arg == "--shot").then(|| value("--shot").and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0));
    let level = value("--level").and_then(|s| s.parse::<u32>().ok()).filter(|n| (1..=LAST_LEVEL).contains(n)).unwrap_or(1);
    let mut script = value("--input")
        .map(|list| list.split(',').map(|name| Action::parse(name).ok_or_else(|| format!("unknown action: {name}"))).collect())
        .transpose()?
        .unwrap_or_else(Vec::new)
        .into_iter();
    let first = match value("--scene") {
        Some(name) => SceneId::parse(name, level).ok_or_else(|| format!("unknown scene: {name}"))?,
        None => SceneId::Menu,
    };

    // Phaser's canvas smooths scaled images; SDL defaults to nearest neighbour.
    sdl2::hint::set("SDL_RENDER_SCALE_QUALITY", "1");
    // Screenshot runs are silent: audio still loads and plays, into a null device.
    if shot_at.is_some() {
        sdl2::hint::set("SDL_AUDIODRIVER", "dummy");
    }

    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    let _audio = sdl.audio()?;
    let controllers = sdl.game_controller()?;

    let window = video
        .window("Insomnia", SCREEN_WIDTH, SCREEN_HEIGHT)
        .position_centered()
        .build()
        .map_err(|e| e.to_string())?;
    let mut canvas = window.into_canvas().accelerated().present_vsync().build().map_err(|e| e.to_string())?;
    let screen = Screen::fit(canvas.output_size()?);
    canvas.set_logical_size(screen.width, screen.height).map_err(|e| e.to_string())?;

    let _image = sdl2::image::init(sdl2::image::InitFlag::PNG)?;
    sdl2::mixer::open_audio(44_100, sdl2::mixer::DEFAULT_FORMAT, 2, 1024)?;
    let _mixer = sdl2::mixer::init(sdl2::mixer::InitFlag::MP3)?;
    sdl2::mixer::allocate_channels(16);
    // Channels 0 and 1 hold the level's background loops (scenes::main).
    sdl2::mixer::reserve_channels(BACKGROUND_CHANNELS);

    let mut engine = Engine::new(canvas, Input::new(controllers, screen))?;
    let mut events = sdl.event_pump()?;
    let mut scene = scenes::preload(first);
    let mut scene_name = String::from("Preload");
    #[cfg(feature = "dev")]
    let mut overlay = engine::debug::DebugOverlay::default();
    let mut loading = true;
    let mut game_time = 0.0;
    let mut last_frame = Instant::now();
    let mut clock = UpdateClock::default();

    loop {
        let now = Instant::now();
        let elapsed = now.duration_since(last_frame);
        last_frame = now;
        let steps = if shot_at.is_some() { 1 } else { clock.steps_due(elapsed) };

        for event in events.poll_iter() {
            if let Event::Quit { .. } = event {
                return Ok(());
            }
            engine.input.handle(&event);
        }
        let update_start = Instant::now();
        for _ in 0..steps {
            if !loading {
                if let Some(action) = script.next() {
                    engine.input.inject(action);
                }
            }

            #[cfg(feature = "dev")]
            if engine.input.pressed(Action::Debug) {
                overlay.visible = !overlay.visible;
            }

            if let Some(next) = scene.update(&mut engine, FIXED_STEP as f32)? {
                scene = scenes::create(next, &mut engine)?;
                scene_name = format!("{next:?}");
                loading = false;
            }
            // Keep presses and taps through renders without an update.
            // A catch-up frame consumes them only on its first update.
            engine.input.finish_update();

            // Screenshot time starts at the transition out of Preload.
            if shot_at.is_some() && !loading {
                game_time += FIXED_STEP as f32;
            }
        }
        let update_time = update_start.elapsed();

        // Clear the whole screen, letterbox included, then draw the game in
        // its centered 1920x1080 area.
        engine.canvas.set_viewport(None);
        engine.canvas.set_clip_rect(None);
        engine.canvas.set_draw_color(Color::BLACK);
        engine.canvas.clear();
        engine.canvas.set_viewport(screen.game_area());
        engine.clip_to_game();
        let render_start = Instant::now();
        scene.render(&mut engine)?;
        let render_time = render_start.elapsed();
        #[cfg(feature = "dev")]
        {
            let frame_time = if shot_at.is_some() { FIXED_STEP as f32 } else { elapsed.as_secs_f32() };
            overlay.record(&mut engine, frame_time, update_time, render_time, &scene_name)?;
            overlay.render(&mut engine)?;
        }
        #[cfg(not(feature = "dev"))]
        let _ = (update_time, render_time, &scene_name);
        if let Some(at) = shot_at {
            if game_time >= at {
                return write_shot(&mut engine);
            }
            continue;
        }
        engine.canvas.present();
    }
}

fn write_shot(engine: &mut Engine) -> Result<(), String> {
    // Read back before present: the backbuffer is undefined afterwards on some renderers.
    engine.canvas.set_viewport(None);
    let format = PixelFormatEnum::ABGR8888;
    let (width, height) = engine.canvas.output_size()?;
    let mut pixels = engine.canvas.read_pixels(None, format)?;
    let surface = Surface::from_data(&mut pixels, width, height, width * 4, format)?;
    surface.save("/dev/stdout")
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stall_only_catches_up_to_the_budget() {
        let mut clock = UpdateClock::default();
        assert_eq!(clock.steps_due(Duration::from_secs(2)), 6);
        assert_eq!(clock.steps_due(Duration::from_millis(10)), 0);
        assert_eq!(clock.steps_due(Duration::from_millis(7)), 1);
    }
}
