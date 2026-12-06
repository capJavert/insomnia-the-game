// Phaser.Text equivalent: renders strings with SDL_ttf and caches the result,
// since most labels are static. Layout follows Phaser 2's canvas text so
// positions match the web build: each line is a box of the font's measured
// ascent + descent, with the baseline at the ascent, lines centered.

use std::collections::HashMap;

use sdl2::pixels::Color;
use sdl2::rect::FRect;
use sdl2::render::{Texture, TextureCreator, WindowCanvas};
use sdl2::ttf::{Font, Sdl2TtfContext};
use sdl2::video::WindowContext;

use super::asset_path;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Face {
    /// 'IM Fell DW Pica', which the web build loads from Google Fonts; bundled.
    Fell,
    /// The in-game HUD uses Arial, which can't be redistributed; Liberation
    /// Sans has the same metrics.
    Hud,
}

impl Face {
    fn path(self) -> &'static str {
        match self {
            Face::Fell => "fonts/IMFePIrm28P.ttf",
            Face::Hud => "fonts/LiberationSans-Regular.ttf",
        }
    }
}

/// Phaser.Text.fontPropertiesCache values measured in Chrome for the fonts the
/// game uses: (ascent, descent). Others fall back to the font's own metrics.
fn phaser_metrics(face: Face, size: u16) -> Option<(i32, i32)> {
    match (face, size) {
        (Face::Fell, 48) => Some((44, 21)),
        (Face::Fell, 60) => Some((55, 24)),
        (Face::Hud, 28) => Some((26, 12)),
        _ => None,
    }
}

pub struct TextStyle {
    pub face: Face,
    pub size: u16,
    pub color: Color,
    // MenuButton hover uses fontWeight 'bold'. IM Fell has no bold face, so
    // Chrome thickens the strokes without changing letter spacing. SDL_ttf's
    // bold style widens every glyph instead, so we draw the text twice,
    // BOLD_OFFSET apart, which matches Chrome's ink width.
    pub bold: bool,
}

const BOLD_OFFSET: f32 = 2.0;

impl TextStyle {
    pub fn new(size: u16) -> Self {
        Self { face: Face::Fell, size, color: Color::WHITE, bold: false }
    }

    pub fn hud(size: u16) -> Self {
        Self { face: Face::Hud, ..Self::new(size) }
    }
}

pub struct Text {
    creator: &'static TextureCreator<WindowContext>,
    ttf: &'static Sdl2TtfContext,
    fonts: HashMap<(Face, u16), Font<'static, 'static>>,
    cache: HashMap<(String, Face, u16, u32), Texture<'static>>,
}

impl Text {
    pub fn new(creator: &'static TextureCreator<WindowContext>) -> Result<Self, String> {
        let ttf: &'static Sdl2TtfContext = Box::leak(Box::new(sdl2::ttf::init().map_err(|e| e.to_string())?));
        Ok(Self { creator, ttf, fonts: HashMap::new(), cache: HashMap::new() })
    }

    /// Drops cached renders; called on scene change so changing labels don't pile up.
    pub fn clear(&mut self) {
        self.cache.clear();
    }

    fn font(&mut self, style: &TextStyle) -> Result<&Font<'static, 'static>, String> {
        let key = (style.face, style.size);
        if !self.fonts.contains_key(&key) {
            let font = self.ttf.load_font(asset_path(style.face.path()), style.size)?;
            self.fonts.insert(key, font);
        }
        Ok(&self.fonts[&key])
    }

    /// (line height, offset from line top to where the SDL render's top goes).
    fn line_metrics(&mut self, style: &TextStyle) -> Result<(i32, i32), String> {
        let font = self.font(style)?;
        Ok(match phaser_metrics(style.face, style.size) {
            // SDL_ttf renders put the baseline at the font's ascent.
            Some((ascent, descent)) => (ascent + descent, ascent - font.ascent()),
            None => (font.height(), 0),
        })
    }

    fn line(&mut self, line: &str, style: &TextStyle) -> Result<Option<&mut Texture<'static>>, String> {
        // SDL_ttf can't render an empty string; empty lines only take up space.
        if line.is_empty() {
            return Ok(None);
        }
        let key = (line.to_owned(), style.face, style.size, u32::from_be_bytes([style.color.r, style.color.g, style.color.b, 0]));
        if !self.cache.contains_key(&key) {
            let surface = self.font(style)?.render(line).blended(style.color).map_err(|e| e.to_string())?;
            let texture = self.creator.create_texture_from_surface(&surface).map_err(|e| e.to_string())?;
            self.cache.insert(key.clone(), texture);
        }
        Ok(self.cache.get_mut(&key))
    }

    fn line_width(&mut self, line: &str, style: &TextStyle) -> Result<f32, String> {
        Ok(self.line(line, style)?.map_or(0.0, |texture| texture.query().width as f32))
    }

    /// Renders one line into a new texture, bypassing the cache; for labels
    /// that change often (the dev overlay).
    #[cfg_attr(not(feature = "dev"), allow(dead_code))]
    pub fn render(&mut self, line: &str, style: &TextStyle) -> Result<Texture<'static>, String> {
        let surface = self.font(style)?.render(line).blended(style.color).map_err(|e| e.to_string())?;
        self.creator.create_texture_from_surface(&surface).map_err(|e| e.to_string())
    }

    /// Size of the text box in game pixels, as Phaser's text.width / text.height.
    pub fn measure(&mut self, text: &str, style: &TextStyle) -> Result<(f32, f32), String> {
        let (line_height, _) = self.line_metrics(style)?;
        let mut width: f32 = 0.0;
        for line in text.split('\n') {
            width = width.max(self.line_width(line, style)?);
        }
        Ok((width, (line_height * text.split('\n').count() as i32) as f32))
    }

    /// Draws `text` with its anchor point (0..1 of the box, like Phaser's anchor) at (x, y).
    pub fn draw(
        &mut self,
        canvas: &mut WindowCanvas,
        text: &str,
        style: &TextStyle,
        (x, y): (f32, f32),
        (anchor_x, anchor_y): (f32, f32),
        alpha: f32,
    ) -> Result<(), String> {
        let (width, height) = self.measure(text, style)?;
        let (line_height, render_offset) = self.line_metrics(style)?;
        let left = x - width * anchor_x;
        let top = y - height * anchor_y;
        let alpha = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;

        for (i, line) in text.split('\n').enumerate() {
            let line_top = top + (i as i32 * line_height + render_offset) as f32;
            // Skip lines outside the screen, e.g. most of the scrolling credits.
            if line_top > super::GAME_HEIGHT as f32 || line_top + (line_height as f32) < 0.0 {
                continue;
            }
            let Some(texture) = self.line(line, style)? else { continue };
            let query = texture.query();
            texture.set_alpha_mod(alpha);
            let line_left = left + (width - query.width as f32) / 2.0;
            let strikes: &[f32] = if style.bold { &[-BOLD_OFFSET / 2.0, BOLD_OFFSET / 2.0] } else { &[0.0] };
            for strike in strikes {
                canvas.copy_f(texture, None, FRect::new(line_left + strike, line_top, query.width as f32, query.height as f32))?;
            }
        }
        Ok(())
    }
}
