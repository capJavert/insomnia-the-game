// Insomnia: native port of the Phaser 2 web game in ../src, for desktop and PS Vita.
//
// Desktop: `insomnia [--scene NAME] [--level N] [--input A,B,..] [--shot SECONDS]`.
// --input presses the listed actions (left,right,up,down,confirm,back,interact,quit)
// one per frame after loading, for scripted checks.
// --scene starts in menu|levels|controls|stats|credits|main (--level picks the
// level for main) after loading. With --shot the game runs on a fixed 1/60 s
// clock until SECONDS of game time have passed after loading, writes that
// frame to stdout as PNG and exits, for comparing against the web build.

mod engine;
mod scenes;

use std::time::Instant;

use sdl2::event::Event;
use sdl2::image::SaveSurface;
use sdl2::pixels::{Color, PixelFormatEnum};
use sdl2::surface::Surface;

use engine::input::{Action, Input};
use engine::{Engine, GAME_HEIGHT, GAME_WIDTH};
use scenes::SceneId;

const SCREEN_WIDTH: u32 = 960;
const SCREEN_HEIGHT: u32 = 544;
/// Boot.js game.lastLvlId.
pub const LAST_LEVEL: u32 = 5;

const FIXED_DT: f32 = 1.0 / 60.0;
// Clamp long frames (window drag, breakpoints) so tweens don't jump.
const MAX_DT: f32 = 0.1;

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
    // Boot.js: ScaleManager.SHOW_ALL, i.e. letterboxed uniform scaling.
    canvas.set_logical_size(GAME_WIDTH, GAME_HEIGHT).map_err(|e| e.to_string())?;

    let _image = sdl2::image::init(sdl2::image::InitFlag::PNG)?;
    sdl2::mixer::open_audio(44_100, sdl2::mixer::DEFAULT_FORMAT, 2, 1024)?;
    let _mixer = sdl2::mixer::init(sdl2::mixer::InitFlag::MP3)?;
    sdl2::mixer::allocate_channels(16);

    let mut engine = Engine::new(canvas, Input::new(controllers))?;
    let mut events = sdl.event_pump()?;
    let mut scene = scenes::preload(first);
    let mut loading = true;
    let mut game_time = 0.0;
    let mut last_frame = Instant::now();

    loop {
        let dt = match shot_at {
            Some(_) => FIXED_DT,
            None => last_frame.elapsed().as_secs_f32().min(MAX_DT),
        };
        last_frame = Instant::now();

        engine.input.begin_frame();
        for event in events.poll_iter() {
            if let Event::Quit { .. } = event {
                return Ok(());
            }
            engine.input.handle(&event);
        }
        if !loading {
            if let Some(action) = script.next() {
                engine.input.inject(action);
            }
        }

        if let Some(next) = scene.update(&mut engine, dt)? {
            scene = scenes::create(next, &mut engine)?;
            loading = false;
        }

        engine.canvas.set_draw_color(Color::BLACK);
        engine.canvas.clear();
        scene.render(&mut engine)?;
        // Screenshot time counts from the first scene after loading, so shots
        // don't depend on how fast assets load.
        if !loading {
            game_time += dt;
        }

        if let Some(at) = shot_at {
            if game_time >= at {
                return write_shot(&engine);
            }
            continue;
        }
        engine.canvas.present();
    }
}

fn write_shot(engine: &Engine) -> Result<(), String> {
    // Read back before present: the backbuffer is undefined afterwards on some renderers.
    let format = PixelFormatEnum::ABGR8888;
    let (width, height) = engine.canvas.output_size()?;
    let mut pixels = engine.canvas.read_pixels(None, format)?;
    let surface = Surface::from_data(&mut pixels, width, height, width * 4, format)?;
    surface.save("/dev/stdout")
}
