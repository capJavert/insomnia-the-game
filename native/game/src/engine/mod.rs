// Thin layer over SDL2 replacing the parts of Phaser 2 the game uses.

pub mod assets;
pub mod input;
pub mod save;
pub mod text;
pub mod tween;

use sdl2::rect::FRect;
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
}
