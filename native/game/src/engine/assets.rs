// Phaser's loader cache: textures, spritesheets, atlases, sounds and physics
// shapes, keyed like the web build's Preload.js.

use std::collections::HashMap;

use sdl2::image::LoadTexture;
use sdl2::mixer::Chunk;
use sdl2::pixels::{Color, PixelFormatEnum};
use sdl2::surface::Surface;
use sdl2::render::{Texture, TextureCreator};
use sdl2::video::WindowContext;

use super::asset_path;

pub enum AssetSpec {
    Image { key: &'static str, path: &'static str },
    Spritesheet { key: &'static str, path: &'static str, frame_width: u32, frame_height: u32 },
    Atlas { key: &'static str, image: &'static str, data: &'static str },
    Audio { key: &'static str, path: &'static str },
    Physics { key: &'static str, path: &'static str },
}

pub struct Assets {
    creator: &'static TextureCreator<WindowContext>,
    textures: HashMap<&'static str, Texture<'static>>,
    // Spritesheet frame size; atlas and physics JSON paths are parsed when used.
    sheets: HashMap<&'static str, (u32, u32)>,
    atlases: HashMap<&'static str, &'static str>,
    physics: HashMap<&'static str, &'static str>,
    sounds: HashMap<&'static str, Chunk>,
}

impl Assets {
    pub fn new(creator: &'static TextureCreator<WindowContext>) -> Self {
        Self {
            creator,
            textures: HashMap::new(),
            sheets: HashMap::new(),
            atlases: HashMap::new(),
            physics: HashMap::new(),
            sounds: HashMap::new(),
        }
    }

    pub fn load(&mut self, spec: &AssetSpec) -> Result<(), String> {
        match *spec {
            AssetSpec::Image { key, path } => {
                self.textures.insert(key, self.creator.load_texture(asset_path(path))?);
            }
            AssetSpec::Spritesheet { key, path, frame_width, frame_height } => {
                self.textures.insert(key, self.creator.load_texture(asset_path(path))?);
                self.sheets.insert(key, (frame_width, frame_height));
            }
            AssetSpec::Atlas { key, image, data } => {
                self.textures.insert(key, self.creator.load_texture(asset_path(image))?);
                self.atlases.insert(key, data);
            }
            AssetSpec::Audio { key, path } => {
                self.sounds.insert(key, Chunk::from_file(asset_path(path))?);
            }
            AssetSpec::Physics { key, path } => {
                self.physics.insert(key, path);
            }
        }
        Ok(())
    }

    /// A flat-colored texture, like the game.add.bitmapData fills on web.
    pub fn insert_solid(&mut self, key: &'static str, width: u32, height: u32, color: Color) -> Result<(), String> {
        let mut surface = Surface::new(width, height, PixelFormatEnum::RGBA32)?;
        surface.fill_rect(None, color)?;
        let texture = self.creator.create_texture_from_surface(&surface).map_err(|e| e.to_string())?;
        self.textures.insert(key, texture);
        Ok(())
    }

    pub fn texture(&self, key: &str) -> &Texture<'static> {
        self.textures.get(key).unwrap_or_else(|| panic!("texture not loaded: {key}"))
    }

    pub fn sound(&self, key: &str) -> &Chunk {
        self.sounds.get(key).unwrap_or_else(|| panic!("sound not loaded: {key}"))
    }
}
