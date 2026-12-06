// Phase 0 spike: proves rendering, audio, text and input work on PS Vita
// before porting the game. Same code runs on desktop with `cargo run`.
//
// Controls: D-pad / arrows move the marker, Cross / Space plays the orb sound,
// L / R (Q / E or 1-5 on desktop) switch level background, Start / Escape quits.
//
// Desktop: `insomnia-spike [LEVEL] [--shot]` starts on LEVEL (1-5); with --shot it
// renders one frame, writes it to stdout as PNG and exits.

use std::time::{Duration, Instant};

use sdl2::controller::{Button, GameController};
use sdl2::event::Event;
use sdl2::image::{LoadTexture, SaveSurface};
use sdl2::keyboard::Keycode;
use sdl2::mixer::{Channel, Chunk, Music};
use sdl2::pixels::{Color, PixelFormatEnum};
use sdl2::surface::Surface;
use sdl2::rect::Rect;
use sdl2::render::{BlendMode, Texture, TextureCreator};
use sdl2::ttf::Font;
use sdl2::video::WindowContext;

// The web game renders at 1920x1080; keep that as the logical resolution and let
// SDL scale it down to the Vita's 960x544 screen.
const GAME_WIDTH: u32 = 1920;
const GAME_HEIGHT: u32 = 1080;
const SCREEN_WIDTH: u32 = 960;
const SCREEN_HEIGHT: u32 = 544;

// Weather.addFog: full-screen #b2ddc8 tweened (linear) from alpha 0 to 0.3 over 6s.
const FOG_COLOR: (u8, u8, u8) = (0xb2, 0xdd, 0xc8);
const FOG_ALPHA: f32 = 0.3;
const FOG_FADE: Duration = Duration::from_secs(6);

const SCROLL_SPEED: i32 = 6;
const MARKER_SPEED: i32 = 12;
const MARKER_SIZE: u32 = 80;

// lvlFillColor and lvlIntroText from src/includes/LevelData.js. The background art
// leaves sky holes transparent and relies on the fill color showing through.
// The third field is game.day: day levels show the sun instead of the moon.
const LEVELS: [(u32, &str, bool); 5] = [
    (0x354a55, "... Beware of the Shadows swallowed by Fog ...", false),
    (0x355455, "... A danger that lurks below ...", false),
    (0x366077, "... Darkness grasps The Middle of the Night ...", false),
    (0x366077, "... Fog still holds her Strings ...", false),
    (0x6a95ad, "... New Dawn ...", true),
];

#[cfg(target_os = "vita")]
const ASSET_ROOT: &str = "app0:/";
#[cfg(not(target_os = "vita"))]
const ASSET_ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../target/spike-assets/");

fn asset(path: &str) -> String {
    format!("{ASSET_ROOT}{path}")
}

fn text_texture<'a>(
    creator: &'a TextureCreator<WindowContext>,
    font: &Font,
    text: &str,
) -> Result<Texture<'a>, String> {
    let surface = font
        .render(text)
        .blended(Color::RGB(255, 255, 255))
        .map_err(|e| e.to_string())?;
    creator
        .create_texture_from_surface(&surface)
        .map_err(|e| e.to_string())
}

fn draw_text(canvas: &mut sdl2::render::WindowCanvas, texture: &Texture, x: i32, y: i32) -> Result<(), String> {
    let query = texture.query();
    canvas.copy(texture, None, Rect::new(x, y, query.width, query.height))
}

fn main() -> Result<(), String> {
    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    let _audio = sdl.audio()?;
    let controllers = sdl.game_controller()?;

    // Keep the first controller open, otherwise SDL sends no controller events.
    // On Vita the built-in buttons show up as controller 0.
    let _controller: Option<GameController> = (0..controllers.num_joysticks()?)
        .filter(|&id| controllers.is_game_controller(id))
        .find_map(|id| controllers.open(id).ok());

    let window = video
        .window("Insomnia Spike", SCREEN_WIDTH, SCREEN_HEIGHT)
        .position_centered()
        .build()
        .map_err(|e| e.to_string())?;
    let mut canvas = window
        .into_canvas()
        .accelerated()
        .present_vsync()
        .build()
        .map_err(|e| e.to_string())?;
    canvas
        .set_logical_size(GAME_WIDTH, GAME_HEIGHT)
        .map_err(|e| e.to_string())?;
    let renderer_name = canvas.info().name;

    let creator = canvas.texture_creator();
    let _image = sdl2::image::init(sdl2::image::InitFlag::PNG)?;
    let ttf = sdl2::ttf::init().map_err(|e| e.to_string())?;
    let title_font = ttf.load_font(asset("fonts/IMFePIrm28P.ttf"), 60)?;
    let stats_font = ttf.load_font(asset("fonts/IMFePIrm28P.ttf"), 36)?;
    let mut stats = text_texture(&creator, &stats_font, "measuring...")?;
    let moon = creator.load_texture(asset("moon.png"))?;
    let moon_size = moon.query();
    let sun = creator.load_texture(asset("sun.png"))?;
    let sun_size = sun.query();

    // Only the current level's background stays loaded, like the web game.
    let load_level = |level: usize| -> Result<(Texture, Texture, Duration), String> {
        let started = Instant::now();
        let background = creator.load_texture(asset(&format!("backgrounds/background-mid-lvl{}.png", level + 1)))?;
        let title = text_texture(&creator, &title_font, LEVELS[level].1)?;
        Ok((background, title, started.elapsed()))
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let shot = args.iter().any(|arg| arg == "--shot");
    // Screenshots show the fog at its final alpha, like the web after the fade.
    let mut fog_start = if shot { Instant::now() - FOG_FADE } else { Instant::now() };
    let mut level = args
        .iter()
        .find_map(|arg| arg.parse::<usize>().ok())
        .filter(|n| (1..=LEVELS.len()).contains(n))
        .map_or(0, |n| n - 1);
    let (mut background, mut title, mut load_time) = load_level(level)?;

    sdl2::mixer::open_audio(44_100, sdl2::mixer::DEFAULT_FORMAT, 2, 1024)?;
    let _mixer = sdl2::mixer::init(sdl2::mixer::InitFlag::MP3)?;
    sdl2::mixer::allocate_channels(8);
    let rain = Music::from_file(asset("sounds/background-rain.mp3"))?;
    let orb = Chunk::from_file(asset("sounds/orb-collect.mp3"))?;
    rain.play(-1)?;

    let mut events = sdl.event_pump()?;
    let mut scroll = 0;
    let mut marker = (GAME_WIDTH as i32 / 2, GAME_HEIGHT as i32 / 2);
    let mut frames = 0u32;
    let mut work = Duration::ZERO;
    let mut window_start = Instant::now();

    'running: loop {
        let frame_start = Instant::now();
        let previous_level = level;

        for event in events.poll_iter() {
            match event {
                Event::Quit { .. }
                | Event::KeyDown { keycode: Some(Keycode::Escape), .. }
                | Event::ControllerButtonDown { button: Button::Start, .. } => break 'running,
                Event::KeyDown { keycode: Some(Keycode::Space), repeat: false, .. }
                | Event::ControllerButtonDown { button: Button::A, .. } => {
                    Channel::all().play(&orb, 0)?;
                }
                Event::KeyDown { keycode: Some(key), repeat: false, .. } => {
                    let next = match key {
                        Keycode::Q => Some((level + LEVELS.len() - 1) % LEVELS.len()),
                        Keycode::E => Some((level + 1) % LEVELS.len()),
                        Keycode::Num1 => Some(0),
                        Keycode::Num2 => Some(1),
                        Keycode::Num3 => Some(2),
                        Keycode::Num4 => Some(3),
                        Keycode::Num5 => Some(4),
                        _ => None,
                    };
                    if let Some(next) = next {
                        level = next;
                        (background, title, load_time) = load_level(level)?;
                    }
                }
                Event::ControllerButtonDown { button: Button::LeftShoulder, .. } => {
                    level = (level + LEVELS.len() - 1) % LEVELS.len();
                    (background, title, load_time) = load_level(level)?;
                }
                Event::ControllerButtonDown { button: Button::RightShoulder, .. } => {
                    level = (level + 1) % LEVELS.len();
                    (background, title, load_time) = load_level(level)?;
                }
                _ => {}
            }
        }
        // Main.create re-runs addFog on every level start.
        if level != previous_level {
            fog_start = Instant::now();
        }
        let background_size = background.query();

        let keys = events.keyboard_state();
        let pressed = |key, button| {
            keys.is_scancode_pressed(key)
                || _controller.as_ref().is_some_and(|c| c.button(button))
        };
        use sdl2::keyboard::Scancode;
        if pressed(Scancode::Left, Button::DPadLeft) { marker.0 -= MARKER_SPEED; }
        if pressed(Scancode::Right, Button::DPadRight) { marker.0 += MARKER_SPEED; }
        if pressed(Scancode::Up, Button::DPadUp) { marker.1 -= MARKER_SPEED; }
        if pressed(Scancode::Down, Button::DPadDown) { marker.1 += MARKER_SPEED; }
        marker.0 = marker.0.clamp(0, (GAME_WIDTH - MARKER_SIZE) as i32);
        marker.1 = marker.1.clamp(0, (GAME_HEIGHT - MARKER_SIZE) as i32);

        // Same tiling the web game's tileSprite does: two copies side by side.
        scroll = (scroll + SCROLL_SPEED) % background_size.width as i32;
        let background_y = (GAME_HEIGHT - background_size.height) as i32;

        let fill = LEVELS[level].0;
        canvas.set_draw_color(Color::RGB((fill >> 16) as u8, (fill >> 8) as u8, fill as u8));
        canvas.clear();

        // Main.create: sun at (width/2 - 276/2, 750) on day levels, otherwise moon at
        // (width - width/4, 150 * lvlId); both behind the background. DayCycle's
        // sunset/moonrise tweens are disabled, so neither moves.
        if LEVELS[level].2 {
            let sun_x = (GAME_WIDTH / 2 - sun_size.width / 2) as i32;
            canvas.copy(&sun, None, Rect::new(sun_x, 750, sun_size.width, sun_size.height))?;
        } else {
            let moon_x = (GAME_WIDTH - GAME_WIDTH / 4) as i32;
            let moon_y = 150 * (level as i32 + 1);
            canvas.copy(&moon, None, Rect::new(moon_x, moon_y, moon_size.width, moon_size.height))?;
        }

        for i in 0..2 {
            let x = -scroll + i * background_size.width as i32;
            canvas.copy(
                &background,
                None,
                Rect::new(x, background_y, background_size.width, background_size.height),
            )?;
        }
        canvas.set_draw_color(Color::RGB(0xb2, 0xdd, 0xc8));
        canvas.fill_rect(Rect::new(marker.0, marker.1, MARKER_SIZE, MARKER_SIZE))?;

        // Fog sits above the world and objects, below rain and HUD text.
        let fade = (fog_start.elapsed().as_secs_f32() / FOG_FADE.as_secs_f32()).min(1.0);
        canvas.set_blend_mode(BlendMode::Blend);
        canvas.set_draw_color(Color::RGBA(FOG_COLOR.0, FOG_COLOR.1, FOG_COLOR.2, (FOG_ALPHA * fade * 255.0).round() as u8));
        canvas.fill_rect(Rect::new(0, 0, GAME_WIDTH, GAME_HEIGHT))?;
        canvas.set_blend_mode(BlendMode::None);

        draw_text(&mut canvas, &title, 120, 120)?;
        draw_text(&mut canvas, &stats, 120, 220)?;

        // Read back before present: the backbuffer is undefined afterwards on some renderers.
        if shot {
            let format = PixelFormatEnum::ABGR8888;
            let (width, height) = canvas.output_size()?;
            let mut pixels = canvas.read_pixels(None, format)?;
            let surface = Surface::from_data(&mut pixels, width, height, width * 4, format)?;
            surface.save("/dev/stdout")?;
            break 'running;
        }

        work += frame_start.elapsed();
        canvas.present();
        frames += 1;

        // Refresh stats once a second: fps is capped by vsync, work time shows headroom.
        let elapsed = window_start.elapsed();
        if elapsed >= Duration::from_secs(1) {
            let fps = frames as f64 / elapsed.as_secs_f64();
            let work_ms = work.as_secs_f64() * 1000.0 / frames as f64;
            stats = text_texture(
                &creator,
                &stats_font,
                &format!(
                    "level {} | {fps:.1} fps | {work_ms:.2} ms work/frame | load {} ms | renderer: {renderer_name}",
                    level + 1,
                    load_time.as_millis()
                ),
            )?;
            frames = 0;
            work = Duration::ZERO;
            window_start = Instant::now();
        }
    }

    Ok(())
}
