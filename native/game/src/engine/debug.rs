// Performance overlay for dev builds (feature "dev"), toggled with Triangle on
// Vita and F3 on desktop. Shows fps, real frame time (average and worst), and
// how long our own update and render code takes per frame.

use std::time::Duration;

use sdl2::pixels::Color;
use sdl2::rect::Rect;
use sdl2::render::{BlendMode, Texture};

use super::text::TextStyle;
use super::{Engine, GAME_HEIGHT};

const REFRESH_SECONDS: f32 = 0.5;
const MARGIN: i32 = 16;
const PADDING: i32 = 8;

#[derive(Default)]
struct Window {
    frames: u32,
    elapsed: f32,
    frame_max: f32,
    update: Duration,
    render: Duration,
}

#[derive(Default)]
pub struct DebugOverlay {
    pub visible: bool,
    window: Window,
    label: Option<Texture<'static>>,
}

impl DebugOverlay {
    /// Records one frame: `frame` is the real time since the previous frame,
    /// `update` and `render` the time spent in the scene's code.
    pub fn record(&mut self, engine: &mut Engine, frame: f32, update: Duration, render: Duration, scene: &str) -> Result<(), String> {
        let window = &mut self.window;
        window.frames += 1;
        window.elapsed += frame;
        window.frame_max = window.frame_max.max(frame);
        window.update += update;
        window.render += render;
        if window.elapsed < REFRESH_SECONDS {
            return Ok(());
        }

        let frames = window.frames as f32;
        let ms = |d: Duration| d.as_secs_f32() * 1000.0 / frames;
        let text = format!(
            "{:.1} fps | frame {:.1} ms (max {:.1}) | update {:.2} ms | render {:.2} ms | {scene}",
            frames / window.elapsed,
            window.elapsed * 1000.0 / frames,
            window.frame_max * 1000.0,
            ms(window.update),
            ms(window.render),
        );
        // Rendered outside the text cache: the label changes twice a second.
        self.label = Some(engine.text.render(&text, &TextStyle::hud(28))?);
        self.window = Window::default();
        Ok(())
    }

    pub fn render(&self, engine: &mut Engine) -> Result<(), String> {
        let (true, Some(label)) = (self.visible, &self.label) else { return Ok(()) };
        let query = label.query();
        let y = GAME_HEIGHT as i32 - MARGIN - query.height as i32;
        let canvas = &mut engine.canvas;
        canvas.set_blend_mode(BlendMode::Blend);
        canvas.set_draw_color(Color::RGBA(0, 0, 0, 160));
        canvas.fill_rect(Rect::new(MARGIN - PADDING, y - PADDING, query.width + 2 * PADDING as u32, query.height + 2 * PADDING as u32))?;
        canvas.set_blend_mode(BlendMode::None);
        canvas.copy(label, None, Rect::new(MARGIN, y, query.width, query.height))
    }
}
