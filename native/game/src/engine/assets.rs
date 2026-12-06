// Phaser's loader cache: textures, spritesheets, atlases, sounds and physics
// shapes, keyed like the web build's Preload.js.

use std::collections::HashMap;

use sdl2::image::LoadTexture;
use sdl2::mixer::Chunk;
use sdl2::pixels::{Color, PixelFormatEnum};
use sdl2::rect::Rect;
use sdl2::render::{Texture, TextureCreator};
use sdl2::surface::Surface;
use sdl2::video::WindowContext;

use super::asset_path;
use super::sprite::FrameId;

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
    // Spritesheet frame size; atlas frames by name. Physics JSON paths are
    // parsed when used.
    sheets: HashMap<&'static str, (u32, u32)>,
    atlases: HashMap<&'static str, HashMap<String, Rect>>,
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
                self.atlases.insert(key, parse_atlas(data)?);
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

    pub fn set_alpha(&mut self, key: &str, alpha: u8) {
        self.textures.get_mut(key).unwrap_or_else(|| panic!("texture not loaded: {key}")).set_alpha_mod(alpha);
    }

    /// Source rectangle of a frame: by index in a spritesheet (row-major, as
    /// Phaser numbers them) or by name in an atlas.
    pub fn frame(&self, key: &str, frame: &FrameId) -> Rect {
        match frame {
            FrameId::Name(name) => *self.atlases[key].get(name).unwrap_or_else(|| panic!("no frame {name} in {key}")),
            FrameId::Index(index) => {
                let (width, height) = self.sheets[key];
                let columns = self.texture(key).query().width / width;
                Rect::new(((index % columns) * width) as i32, ((index / columns) * height) as i32, width, height)
            }
        }
    }

    pub fn load_polygons(&self, key: &str, object: &str) -> Result<Vec<Vec<[f64; 2]>>, String> {
        let path = self.physics.get(key).ok_or_else(|| format!("physics asset not loaded: {key}"))?;
        let text = std::fs::read_to_string(asset_path(path)).map_err(|e| format!("{path}: {e}"))?;
        let json: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("{path}: {e}"))?;
        let fixtures = json[object].as_array().filter(|fixtures| !fixtures.is_empty())
            .ok_or_else(|| format!("{path}: no fixtures for {object}"))?;
        fixtures.iter().map(|fixture| {
            let invalid = || format!("{path}: invalid polygon for {object}");
            let coordinates = fixture["shape"].as_array().ok_or_else(invalid)?;
            if coordinates.len() < 6 || coordinates.len() % 2 != 0 {
                return Err(invalid());
            }
            coordinates.chunks_exact(2).map(|xy| {
                Ok([xy[0].as_f64().ok_or_else(invalid)?, xy[1].as_f64().ok_or_else(invalid)?])
            }).collect()
        }).collect()
    }

    pub fn sound(&self, key: &str) -> &Chunk {
        self.sounds.get(key).unwrap_or_else(|| panic!("sound not loaded: {key}"))
    }
}

/// TexturePacker "JSON hash" atlas, as Phaser's load.atlas reads it. None of
/// the game's atlases use trimmed or rotated frames, so only `frame` matters.
fn parse_atlas(path: &str) -> Result<HashMap<String, Rect>, String> {
    let text = std::fs::read_to_string(asset_path(path)).map_err(|e| format!("{path}: {e}"))?;
    let json: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("{path}: {e}"))?;
    let frames = json["frames"].as_object().ok_or_else(|| format!("{path}: no frames object"))?;
    frames
        .iter()
        .map(|(name, entry)| {
            if entry["trimmed"].as_bool() == Some(true) || entry["rotated"].as_bool() == Some(true) {
                return Err(format!("{path}: frame {name} is trimmed or rotated, which isn't supported"));
            }
            let rect = &entry["frame"];
            let field = |k: &str| rect[k].as_u64().ok_or_else(|| format!("{path}: frame {name} missing {k}"));
            Ok((name.clone(), Rect::new(field("x")? as i32, field("y")? as i32, field("w")? as u32, field("h")? as u32)))
        })
        .collect()
}
