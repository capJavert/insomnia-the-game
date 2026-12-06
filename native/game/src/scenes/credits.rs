// states/Credits.js: credits roll up over 20 s under a black band with a Back
// button, then return to the menu.

use sdl2::pixels::Color;
use sdl2::rect::Rect;

use super::ui::{Button, Buttons};
use super::{Scene, SceneId};
use crate::engine::input::Action;
use crate::engine::text::TextStyle;
use crate::engine::tween::Tween;
use crate::engine::{Engine, GAME_HEIGHT, GAME_WIDTH};

const CREDITS: &str = "\n\nCREDITS\n\n\
Game designed and developed by Ante Barić\n\
Powered by Phaser Engine\n\
\nSPECIAL THANKS\n\n\
Fabijan Barić, head of testing\n\
Mladen Konecki, mentor\n\
Linda Rae (Brush set)\n\
Leshy Labs LLC (SpriteSheet Tool)\n\
\nBETA testers\n\n\
agadmator\n\
andreaperkovic001\n\
anja.995\n\
arneo.marinvincetic\n\
atomas\n\
bruno.colan2\n\
bumblebrouge\n\
dakimakaki\n\
damir.drempetic\n\
deajakovl\n\
denis.dulovic\n\
doroteja.buden\n\
fabijan.baric1\n\
faenryr\n\
filip.rapaic\n\
filipp.aleksic\n\
goran.vincic1995\n\
ivan.penga\n\
ivansusec\n\
jaymomyaj\n\
junglelord2103\n\
karlo.mioc1\n\
kgrlic\n\
lamburea\n\
lana.jelusic\n\
magdicvalentin2\n\
majnam\n\
marijo\n\
mario_tudan\n\
martinovic.antonio\n\
milutin.mario\n\
mladen.konecki\n\
moonshadow565\n\
mvlaovic\n\
paskal.suto\n\
phototracer\n\
sttevann\n\
teo.kantoci\n\
valthefierce\n\
\n\n dedicated to V.K.";

const ROLL_SECONDS: f32 = 20.0;
const BAND_HEIGHT: u32 = 200;

pub struct Credits {
    roll: Tween,
    back: Buttons,
}

impl Credits {
    pub fn new(engine: &mut Engine) -> Result<Self, String> {
        let (_, height) = engine.text.measure(CREDITS, &TextStyle::new(48))?;
        let back = Button::new(engine, "Back", GAME_WIDTH as f32 / 2.0, 100.0, Some(SceneId::Menu))?;
        Ok(Self { roll: Tween::new(GAME_HEIGHT as f32, -height, ROLL_SECONDS), back: Buttons::new(vec![back]) })
    }
}

impl Scene for Credits {
    fn update(&mut self, engine: &mut Engine, dt: f32) -> Result<Option<SceneId>, String> {
        self.roll.update(dt);
        if self.roll.done() || engine.input.pressed(Action::Back) {
            return Ok(Some(SceneId::Menu));
        }
        Ok(self.back.update(engine))
    }

    fn render(&mut self, engine: &mut Engine) -> Result<(), String> {
        let x = GAME_WIDTH as f32 / 2.0;
        engine.text.draw(&mut engine.canvas, CREDITS, &TextStyle::new(48), (x, self.roll.value()), (0.5, 0.0), 1.0)?;
        engine.canvas.set_draw_color(Color::BLACK);
        engine.canvas.fill_rect(Rect::new(0, 0, GAME_WIDTH, BAND_HEIGHT))?;
        self.back.render(engine)
    }
}
