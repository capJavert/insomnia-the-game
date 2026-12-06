// includes/LevelData.js: scene settings and solid geometry.

pub struct Level {
    /// game.lvlFillColor, drawn behind the background art, whose sky has
    /// transparent holes that rely on it.
    pub fill: u32,
    pub intro: &'static str,
    pub fog: bool,
    /// game.day: the sun is shown instead of the moon.
    pub day: bool,
    pub solids: &'static [Solid],
}

const LEVELS: [Level; crate::LAST_LEVEL as usize] = [
    Level { fill: 0x354a55, intro: "... Beware of the Shadows swallowed by Fog ...", fog: true, day: false, solids: SOLIDS_1 },
    Level { fill: 0x355455, intro: "... A danger that lurks below ...", fog: true, day: false, solids: SOLIDS_2 },
    Level { fill: 0x366077, intro: "... Darkness grasps The Middle of the Night ...", fog: true, day: false, solids: SOLIDS_3 },
    Level { fill: 0x366077, intro: "... Fog still holds her Strings ...", fog: true, day: false, solids: SOLIDS_4 },
    Level { fill: 0x6a95ad, intro: "... New Dawn ...", fog: true, day: true, solids: SOLIDS_5 },
];

pub fn level(id: u32) -> &'static Level {
    &LEVELS[id as usize - 1]
}

#[derive(Clone, Copy)]
pub struct Solid {
    pub x: i32,
    /// Height above the floor, as used in LevelData.js.
    pub y: i32,
    pub kind: SolidKind,
}

#[derive(Clone, Copy)]
pub enum SolidKind {
    Rock,
    Platform { width: i32, height: i32, angle: i32 },
}

const fn rock(x: i32, y: i32) -> Solid {
    Solid { x, y, kind: SolidKind::Rock }
}

const fn platform(x: i32, y: i32, width: i32, height: i32, angle: i32) -> Solid {
    Solid { x, y, kind: SolidKind::Platform { width, height, angle } }
}

// Keep the source order, including the three overlapping rocks in level 1.
const SOLIDS_1: &[Solid] = &[
    rock(2500, -50),
    rock(2700, 100),
    rock(5900, 0),
    rock(6100, -40),
    rock(6100, -40),
    rock(6100, -40),
    rock(8300, 20),
    rock(8700, 120),
    rock(9800, -50),
    rock(10000, -70),
    rock(12800, 0),
    rock(13600, 0),
    rock(14400, 0),
    rock(15700, 100),
    rock(16000, 450),
    rock(16000, 150),
    rock(18000, -100),
    rock(18400, -50),
    rock(18700, -110),
    rock(20500, 100),
    rock(20700, 220),
    rock(26200, -110),
    rock(26500, -60),
    rock(26700, -10),
    rock(27000, 50),
    rock(27300, 110),
    rock(27600, 100),
    rock(27600, 250),
    rock(28000, 110),
    rock(28000, 350),
    rock(29900, 20),
    rock(32500, 20),
    rock(32800, 90),
    // Helpers.linearRockGenerator
    rock(28000, 70),
    rock(28360, 70),
    rock(28720, 70),
    rock(29080, 70),
];

const SOLIDS_2: &[Solid] = &[
    rock(3200, 100),
    platform(8000, 0, 40, 150, 0),
    platform(8220, 150, 500, 40, 0),
    platform(8440, 0, 40, 150, 0),
    platform(8740, 280, 800, 40, -20),
    platform(9320, 400, 500, 40, 0),
    platform(9320, 230, 500, 40, 0),
    platform(9100, 0, 40, 400, 0),
    platform(9540, 0, 40, 400, 0),
    platform(9950, 400, 800, 40, 0),
    platform(10580, 400, 500, 40, 0),
    platform(10580, 230, 500, 40, 0),
    platform(10360, 0, 40, 400, 0),
    platform(10800, 0, 40, 400, 0),
    platform(11460, 400, 500, 40, 0),
    platform(11460, 230, 500, 40, 0),
    platform(11240, 0, 40, 400, 0),
    platform(11680, 0, 40, 400, 0),
    platform(12340, 400, 500, 40, 0),
    platform(12340, 230, 500, 40, 0),
    platform(12120, 0, 40, 400, 0),
    platform(12560, 0, 40, 400, 0),
    rock(15470, 100),
    rock(15670, 220),
    rock(16000, 100),
    rock(16200, 220),
    rock(16300, 160),
    rock(16400, 100),
    rock(18890, 100),
    rock(19240, 160),
    rock(19340, 220),
    rock(19440, 100),
    platform(30770, 0, 40, 150, 0),
    platform(30990, 150, 500, 40, 0),
    platform(31210, 0, 40, 150, 0),
    rock(34000, 100),
    rock(34200, 220),
    rock(34300, 160),
    rock(34400, 100),
    // Helpers.bitmapPlatformGenerator at x = 4060 (flip = false)
    platform(4060, 0, 40, 150, 0),
    platform(4280, 150, 500, 40, 0),
    platform(4500, 0, 40, 150, 0),
    platform(4800, 280, 800, 40, -20),
    platform(5380, 400, 500, 40, 0),
    platform(5380, 230, 500, 40, 0),
    platform(5160, 0, 40, 400, 0),
    platform(5600, 0, 40, 400, 0),
    platform(5950, 30, 800, 40, 30),
    // Helpers.bitmapPlatformGenerator at x = 23000 (flip = false)
    platform(23000, 0, 40, 150, 0),
    platform(23220, 150, 500, 40, 0),
    platform(23440, 0, 40, 150, 0),
    platform(23740, 280, 800, 40, -20),
    platform(24320, 400, 500, 40, 0),
    platform(24320, 230, 500, 40, 0),
    platform(24100, 0, 40, 400, 0),
    platform(24540, 0, 40, 400, 0),
    platform(24890, 30, 800, 40, 30),
    // Helpers.bitmapPlatformGenerator at x = 26000 (flip = true)
    platform(26000, 30, 800, 40, -30),
    platform(26350, 0, 40, 400, 0),
    platform(26790, 0, 40, 400, 0),
    platform(26570, 230, 500, 40, 0),
    platform(26570, 400, 500, 40, 0),
    platform(27150, 280, 800, 40, 20),
    platform(27450, 0, 40, 150, 0),
    platform(27670, 150, 500, 40, 0),
    platform(27890, 0, 40, 150, 0),
];

const SOLIDS_3: &[Solid] = &[
    rock(1000, 100),
    rock(1200, 160),
    rock(1300, 220),
    rock(1800, 100),
    rock(5000, 500),
    rock(5000, 250),
    rock(5000, 100),
    rock(7000, 100),
    rock(7200, 220),
    rock(7300, 160),
    rock(7400, 100),
    platform(7700, 270, 1000, 40, -10),
    platform(10800, 0, 40, 500, 0),
    platform(11020, 500, 500, 40, 0),
    platform(11240, 0, 40, 500, 0),
    rock(13500, 100),
    rock(13700, 220),
    rock(14800, 160),
    rock(14900, 100),
    platform(14200, 300, 1000, 40, 10),
    rock(15700, 100),
    rock(15900, 220),
    rock(16000, 160),
    rock(16100, 100),
    // Helpers.bitmapPlatformGenerator at x = 7850 (flip = true)
    platform(7850, 30, 800, 40, -30),
    platform(8200, 0, 40, 400, 0),
    platform(8640, 0, 40, 400, 0),
    platform(8420, 230, 500, 40, 0),
    platform(8420, 400, 500, 40, 0),
    platform(9000, 280, 800, 40, 20),
    platform(9300, 0, 40, 150, 0),
    platform(9520, 150, 500, 40, 0),
    platform(9740, 0, 40, 150, 0),
];

const SOLIDS_4: &[Solid] = &[
    platform(470, 0, 40, 80, 5),
    platform(900, 20, 1000, 40, 5),
    platform(2500, 20, 1000, 40, -5),
    platform(2930, 0, 40, 80, -5),
    platform(4470, 20, 1000, 40, -5),
    platform(4900, 0, 40, 80, -5),
    platform(5300, 0, 40, 80, 5),
    platform(5730, 20, 1000, 40, 5),
    platform(9600, 0, 40, 500, 0),
    platform(9820, 500, 500, 40, 0),
    platform(10040, 0, 40, 500, 0),
    // Helpers.bitmapPlatformGenerator at x = 6200 (flip = false)
    platform(6200, 0, 40, 150, 0),
    platform(6420, 150, 500, 40, 0),
    platform(6640, 0, 40, 150, 0),
    platform(6940, 280, 800, 40, -20),
    platform(7520, 400, 500, 40, 0),
    platform(7520, 230, 500, 40, 0),
    platform(7300, 0, 40, 400, 0),
    platform(7740, 0, 40, 400, 0),
    platform(8090, 30, 800, 40, 30),
];

const SOLIDS_5: &[Solid] = &[
    // Helpers.bitmapPlatformGenerator at x = 6200 (flip = false)
    platform(6200, 0, 40, 150, 0),
    platform(6420, 150, 500, 40, 0),
    platform(6640, 0, 40, 150, 0),
    platform(6940, 280, 800, 40, -20),
    platform(7520, 400, 500, 40, 0),
    platform(7520, 230, 500, 40, 0),
    platform(7300, 0, 40, 400, 0),
    platform(7740, 0, 40, 400, 0),
    platform(8090, 30, 800, 40, 30),
];
