// includes/LevelData.js: scene settings and object placement.

pub struct Level {
    /// game.lvlFillColor, drawn behind the background art, whose sky has
    /// transparent holes that rely on it.
    pub fill: u32,
    pub intro: &'static str,
    pub fog: bool,
    /// game.day: the sun is shown instead of the moon.
    pub day: bool,
    pub objects: &'static [Placement],
}

const LEVELS: [Level; crate::LAST_LEVEL as usize] = [
    Level { fill: 0x354a55, intro: "... Beware of the Shadows swallowed by Fog ...", fog: true, day: false, objects: OBJECTS_1 },
    Level { fill: 0x355455, intro: "... A danger that lurks below ...", fog: true, day: false, objects: OBJECTS_2 },
    Level { fill: 0x366077, intro: "... Darkness grasps The Middle of the Night ...", fog: true, day: false, objects: OBJECTS_3 },
    Level { fill: 0x366077, intro: "... Fog still holds her Strings ...", fog: true, day: false, objects: OBJECTS_4 },
    Level { fill: 0x6a95ad, intro: "... New Dawn ...", fog: true, day: true, objects: OBJECTS_5 },
];

pub fn level(id: u32) -> &'static Level {
    &LEVELS[id as usize - 1]
}

#[derive(Clone, Copy)]
pub struct Placement {
    pub x: i32,
    /// Height above the floor, except for flying fiends (screen Y).
    pub y: i32,
    pub kind: ObjectKind,
}

impl Placement {
    pub fn screen_position(&self) -> (f64, f64) {
        let y = f64::from(self.y);
        // The deployed FlyingFiend constructor uses Y directly; the
        // checked-in web source flips it like a ground object.
        let y = match self.kind {
            ObjectKind::FlyingFiend { .. } => y,
            _ => f64::from(crate::engine::GAME_HEIGHT) - y,
        };
        (f64::from(self.x), y)
    }
}

#[derive(Clone, Copy)]
pub enum ObjectKind {
    Rock,
    Orb,
    Trap,
    Spikes,
    Pond,
    PuzzleBlock,
    BlockCheckpoint,
    TrapCheckpoint,
    Checkpoint,
    Finish,
    Fiend { scale: f32 },
    FlyingFiend { scale: f32 },
    Platform { width: i32, height: i32, angle: i32 },
}

const fn rock(x: i32, y: i32) -> Placement {
    Placement { x, y, kind: ObjectKind::Rock }
}

const fn orb(x: i32, y: i32) -> Placement {
    Placement { x, y, kind: ObjectKind::Orb }
}

const fn spikes(x: i32, y: i32) -> Placement {
    Placement { x, y, kind: ObjectKind::Spikes }
}

const fn trap_checkpoint(x: i32, y: i32) -> Placement {
    Placement { x, y, kind: ObjectKind::TrapCheckpoint }
}

const fn pond(x: i32, y: i32) -> Placement {
    Placement { x, y, kind: ObjectKind::Pond }
}

const fn puzzle_block(x: i32, y: i32) -> Placement {
    Placement { x, y, kind: ObjectKind::PuzzleBlock }
}

const fn block_checkpoint(x: i32, y: i32) -> Placement {
    Placement { x, y, kind: ObjectKind::BlockCheckpoint }
}

const fn trap(x: i32, y: i32) -> Placement {
    Placement { x, y, kind: ObjectKind::Trap }
}

const fn checkpoint(x: i32, y: i32) -> Placement {
    Placement { x, y, kind: ObjectKind::Checkpoint }
}

const fn finish(x: i32, y: i32) -> Placement {
    Placement { x, y, kind: ObjectKind::Finish }
}

const fn fiend(x: i32, y: i32, scale: f32) -> Placement {
    Placement { x, y, kind: ObjectKind::Fiend { scale } }
}

const fn flying_fiend(x: i32, y: i32, scale: f32) -> Placement {
    Placement { x, y, kind: ObjectKind::FlyingFiend { scale } }
}

const fn platform(x: i32, y: i32, width: i32, height: i32, angle: i32) -> Placement {
    Placement { x, y, kind: ObjectKind::Platform { width, height, angle } }
}

// Keep the source order, including the three overlapping rocks in level 1.
const OBJECTS_1: &[Placement] = &[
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
    checkpoint(12300, 0),
    rock(12800, 0),
    orb(12800, 320),
    spikes(13200, 0),
    rock(13600, 0),
    orb(13600, 320),
    spikes(14000, 0),
    rock(14400, 0),
    orb(14400, 320),
    checkpoint(15200, 0),
    rock(15700, 100),
    rock(16000, 450),
    rock(16000, 150),
    fiend(16500, -40, 0.8),
    rock(18000, -100),
    rock(18400, -50),
    orb(18400, 350),
    rock(18700, -110),
    checkpoint(20000, 0),
    rock(20500, 100),
    rock(20700, 220),
    flying_fiend(21300, 100, 0.4),
    checkpoint(23500, 0),
    flying_fiend(25000, 100, 0.4),
    flying_fiend(26000, 200, 0.4),
    rock(26200, -110),
    rock(26500, -60),
    rock(26700, -10),
    rock(27000, 50),
    rock(27300, 110),
    rock(27600, 100),
    rock(27600, 250),
    rock(28000, 110),
    rock(28000, 350),
    orb(28500, 800),
    rock(29900, 20),
    checkpoint(32000, 0),
    rock(32500, 20),
    rock(32800, 90),
    flying_fiend(33200, 150, 0.7),
    trap_checkpoint(34700, 0),
    trap(34700, 0),
    fiend(37000, -50, 0.8),
    checkpoint(38000, 0),
    orb(960, 70),
    orb(1320, 70),
    orb(1680, 70),
    orb(2040, 70),
    orb(3160, 70),
    orb(3520, 70),
    orb(3880, 70),
    orb(6560, 70),
    orb(6920, 70),
    orb(7280, 70),
    orb(7640, 70),
    orb(10300, 70),
    orb(10660, 70),
    orb(11020, 70),
    orb(11380, 70),
    orb(11740, 70),
    orb(12100, 70),
    orb(21400, 70),
    orb(21760, 70),
    orb(22120, 70),
    orb(22480, 70),
    orb(22840, 70),
    orb(23200, 70),
    orb(23560, 70),
    orb(23920, 70),
    orb(24280, 70),
    orb(24640, 70),
    // Helpers.linearRockGenerator
    rock(28000, 70),
    rock(28360, 70),
    rock(28720, 70),
    rock(29080, 70),
    finish(38000, 0),
];

const OBJECTS_2: &[Placement] = &[
    rock(3200, 100),
    checkpoint(7760, 0),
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
    spikes(11020, 0),
    orb(11020, 700),
    platform(11460, 400, 500, 40, 0),
    platform(11460, 230, 500, 40, 0),
    platform(11240, 0, 40, 400, 0),
    platform(11680, 0, 40, 400, 0),
    spikes(11900, 0),
    orb(11900, 700),
    platform(12340, 400, 500, 40, 0),
    platform(12340, 230, 500, 40, 0),
    platform(12120, 0, 40, 400, 0),
    platform(12560, 0, 40, 400, 0),
    checkpoint(13400, 0),
    pond(14000, 0),
    spikes(14300, 0),
    spikes(14690, 0),
    spikes(15080, 0),
    rock(15470, 100),
    rock(15670, 220),
    rock(16000, 100),
    rock(16200, 220),
    rock(16300, 160),
    rock(16400, 100),
    spikes(16700, 0),
    spikes(17090, 0),
    pond(17200, 0),
    spikes(17480, 0),
    spikes(17870, 0),
    spikes(18260, 0),
    spikes(18650, 0),
    rock(18890, 100),
    rock(19240, 160),
    rock(19340, 220),
    rock(19440, 100),
    checkpoint(22800, 0),
    checkpoint(28500, 0),
    pond(29300, 0),
    spikes(29600, 0),
    spikes(29990, 0),
    spikes(30380, 0),
    flying_fiend(30190, 200, 0.4),
    spikes(30770, 0),
    platform(30770, 0, 40, 150, 0),
    platform(30990, 150, 500, 40, 0),
    platform(31210, 0, 40, 150, 0),
    pond(31430, 0),
    spikes(31730, 0),
    spikes(32120, 0),
    spikes(32510, 0),
    checkpoint(33500, 0),
    rock(34000, 100),
    rock(34200, 220),
    orb(34200, 520),
    rock(34300, 160),
    rock(34400, 100),
    orb(1000, 70),
    orb(1360, 70),
    orb(1720, 70),
    orb(2080, 70),
    orb(2440, 70),
    orb(2800, 70),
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
    orb(19900, 70),
    orb(20260, 70),
    orb(20620, 70),
    orb(20980, 70),
    orb(21340, 70),
    orb(21700, 70),
    orb(22060, 70),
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
    finish(35400, 0),
];

const OBJECTS_3: &[Placement] = &[
    rock(1000, 100),
    rock(1200, 160),
    rock(1300, 220),
    rock(1800, 100),
    block_checkpoint(2100, 0),
    puzzle_block(3000, -400),
    puzzle_block(3500, -200),
    puzzle_block(4000, -300),
    rock(5000, 500),
    rock(5000, 250),
    rock(5000, 100),
    fiend(5500, -30, 0.8),
    checkpoint(6500, 0),
    rock(7000, 100),
    rock(7200, 220),
    orb(7200, 520),
    rock(7300, 160),
    rock(7400, 100),
    platform(7700, 270, 1000, 40, -10),
    checkpoint(10000, 0),
    pond(10300, 0),
    platform(10800, 0, 40, 500, 0),
    platform(11020, 500, 500, 40, 0),
    platform(11240, 0, 40, 500, 0),
    trap(11020, 700),
    fiend(12020, -40, 1.0),
    flying_fiend(12520, 300, 0.5),
    checkpoint(13000, 0),
    rock(13500, 100),
    rock(13700, 220),
    orb(13700, 520),
    rock(14800, 160),
    rock(14900, 100),
    platform(14200, 300, 1000, 40, 10),
    fiend(14100, -70, 0.6),
    fiend(14300, -70, 0.6),
    rock(15700, 100),
    rock(15900, 220),
    orb(15900, 520),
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
    finish(17100, 0),
];

const OBJECTS_4: &[Placement] = &[
    platform(470, 0, 40, 80, 5),
    platform(900, 20, 1000, 40, 5),
    platform(2500, 20, 1000, 40, -5),
    platform(2930, 0, 40, 80, -5),
    checkpoint(3500, 0),
    platform(4470, 20, 1000, 40, -5),
    platform(4900, 0, 40, 80, -5),
    orb(5100, 420),
    spikes(5100, -60),
    platform(5300, 0, 40, 80, 5),
    platform(5730, 20, 1000, 40, 5),
    checkpoint(3500, 0),
    block_checkpoint(8000, 0),
    puzzle_block(9000, -200),
    puzzle_block(8600, -300),
    platform(9600, 0, 40, 500, 0),
    platform(9820, 500, 500, 40, 0),
    platform(10040, 0, 40, 500, 0),
    orb(9830, 620),
    checkpoint(10200, 0),
    flying_fiend(11200, 200, 0.4),
    block_checkpoint(12000, 0),
    puzzle_block(12700, -400),
    puzzle_block(12300, -200),
    spikes(14000, 0),
    spikes(14150, 0),
    flying_fiend(14000, 300, 0.5),
    orb(500, 90),
    orb(860, 90),
    orb(1220, 90),
    orb(1580, 90),
    orb(1940, 90),
    orb(2300, 90),
    orb(2660, 90),
    orb(3020, 90),
    orb(3380, 90),
    orb(3740, 90),
    orb(5300, 90),
    orb(5660, 90),
    orb(6020, 90),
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
    orb(11000, 90),
    orb(11360, 90),
    orb(11720, 90),
    orb(12080, 90),
    orb(12440, 90),
    finish(15500, 0),
];

const OBJECTS_5: &[Placement] = &[
    checkpoint(4000, 0),
    flying_fiend(5000, 300, 0.6),
    checkpoint(10200, 0),
    pond(10700, 0),
    fiend(11100, -50, 0.7),
    fiend(11400, -50, 0.7),
    fiend(11700, -50, 0.7),
    spikes(12100, 0),
    pond(12150, 0),
    spikes(12200, 0),
    fiend(12600, -50, 0.7),
    fiend(12900, -50, 0.7),
    fiend(13200, -50, 0.7),
    spikes(13600, 0),
    pond(13650, 0),
    spikes(13700, 0),
    fiend(14000, -50, 0.7),
    fiend(14300, -50, 0.7),
    fiend(14600, -50, 0.7),
    spikes(14950, 0),
    pond(14950, 0),
    checkpoint(16000, 0),
    orb(500, 90),
    orb(860, 90),
    orb(1220, 90),
    orb(1580, 90),
    orb(1940, 90),
    orb(2300, 90),
    orb(2660, 90),
    orb(3020, 90),
    orb(3380, 90),
    orb(3740, 90),
    orb(5300, 90),
    orb(5660, 90),
    orb(6020, 90),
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
    orb(8700, 90),
    orb(9060, 90),
    orb(9420, 90),
    orb(9780, 90),
    orb(10140, 90),
    orb(16000, 90),
    orb(16360, 90),
    orb(16720, 90),
    orb(17080, 90),
    orb(17440, 90),
    finish(17777, 0),
];
