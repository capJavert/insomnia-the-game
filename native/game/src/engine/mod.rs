// Thin layer over SDL2 replacing the parts of Phaser 2 the game uses.

pub mod assets;
#[cfg(feature = "dev")]
pub mod debug;
pub mod input;
pub mod rng;
pub mod save;
pub mod sprite;
pub mod text;
pub mod tween;

use sdl2::rect::{FRect, Rect};
use sdl2::render::{TextureCreator, WindowCanvas};
use sdl2::video::WindowContext;

use assets::Assets;
use input::Input;
use save::Save;
use text::Text;

// The web game renders at 1920x1080 (src/index.js); keep that as the logical
// resolution and let SDL scale it to the screen (960x544 on Vita).
pub const GAME_WIDTH: u32 = 1920;
pub const GAME_HEIGHT: u32 = 1080;

/// Boot.js ScaleManager.SHOW_ALL: the game area scaled uniformly and centered.
/// SDL's logical size is set to the screen's own aspect (1920x1088 for the
/// Vita's 960x544), so SDL adds no letterbox of its own and every frame can
/// clear the bars; the game draws in a viewport centered inside it.
#[derive(Clone, Copy)]
pub struct Screen {
    pub width: u32,
    pub height: u32,
}

impl Screen {
    pub fn fit((output_width, output_height): (u32, u32)) -> Self {
        let wider = output_width as u64 * GAME_HEIGHT as u64 > GAME_WIDTH as u64 * output_height as u64;
        if wider {
            Self { width: (GAME_HEIGHT as u64 * output_width as u64 / output_height as u64) as u32, height: GAME_HEIGHT }
        } else {
            Self { width: GAME_WIDTH, height: (GAME_WIDTH as u64 * output_height as u64 / output_width as u64) as u32 }
        }
    }

    pub fn game_area(&self) -> Rect {
        Rect::new(((self.width - GAME_WIDTH) / 2) as i32, ((self.height - GAME_HEIGHT) / 2) as i32, GAME_WIDTH, GAME_HEIGHT)
    }
}

#[cfg(target_os = "vita")]
pub const ASSET_ROOT: &str = "app0:/";
#[cfg(not(target_os = "vita"))]
pub const ASSET_ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../target/game-assets/");

pub fn asset_path(path: &str) -> String {
    format!("{ASSET_ROOT}{path}")
}

pub struct Engine {
    pub canvas: WindowCanvas,
    pub assets: Assets,
    pub input: Input,
    pub text: Text,
    pub save: Save,
    /// Main-menu option last opened during this session.
    pub menu_selection: crate::scenes::SceneId,
}

impl Engine {
    pub fn new(canvas: WindowCanvas, input: Input) -> Result<Self, String> {
        // Leaked so textures can be 'static: they live as long as the process anyway.
        let creator: &'static TextureCreator<WindowContext> = Box::leak(Box::new(canvas.texture_creator()));
        Ok(Self {
            canvas,
            assets: Assets::new(creator),
            input,
            text: Text::new(creator)?,
            save: Save::load(),
            menu_selection: crate::scenes::SceneId::LevelSelect,
        })
    }

    /// Draws a loaded image like a Phaser sprite: anchor (0..1 of its scaled
    /// size) at (x, y), scaled uniformly.
    pub fn draw_image(&mut self, key: &str, (x, y): (f32, f32), (anchor_x, anchor_y): (f32, f32), scale: f32) -> Result<(), String> {
        let texture = self.assets.texture(key);
        let query = texture.query();
        let (width, height) = (query.width as f32 * scale, query.height as f32 * scale);
        self.canvas.copy_f(texture, None, FRect::new(x - width * anchor_x, y - height * anchor_y, width, height))
    }

    /// Draws one spritesheet or atlas frame like a Phaser sprite: anchor
    /// (0..1 of the frame size) at (x, y).
    pub fn draw_frame(&mut self, key: &str, frame: &sprite::FrameId, (x, y): (f32, f32), (anchor_x, anchor_y): (f32, f32)) -> Result<(), String> {
        let src = self.assets.frame(key, frame);
        let (width, height) = (src.width() as f32, src.height() as f32);
        let texture = self.assets.texture(key);
        self.canvas.copy_f(texture, src, FRect::new(x - width * anchor_x, y - height * anchor_y, width, height))
    }

    /// Restricts drawing to the game area. The viewport alone doesn't clip on
    /// every renderer: on Vita, sprites crossing the game area's edge (rain,
    /// scrolling credits) leaked into the letterbox bars.
    pub fn clip_to_game(&mut self) {
        self.canvas.set_clip_rect(Rect::new(0, 0, GAME_WIDTH, GAME_HEIGHT));
    }

    /// Phaser TileSprite: fills `area` with the image repeated horizontally,
    /// shifted by `tile_x` (tilePosition.x).
    pub fn draw_tiled(&mut self, key: &str, area: Rect, tile_x: f32) -> Result<(), String> {
        let texture = self.assets.texture(key);
        let query = texture.query();
        let tile_width = query.width as f32;
        self.canvas.set_clip_rect(area);
        let mut x = area.x() as f32 + tile_x.rem_euclid(tile_width) - tile_width;
        while x < area.right() as f32 {
            self.canvas.copy_f(texture, None, FRect::new(x, area.y() as f32, tile_width, query.height as f32))?;
            x += tile_width;
        }
        self.clip_to_game();
        Ok(())
    }
}
