// includes/LevelData.js: per-level settings. The level objects (rocks, orbs,
// fiends, ...) come with phase 3.

pub struct Level {
    /// game.lvlFillColor, drawn behind the background art, whose sky has
    /// transparent holes that rely on it.
    pub fill: u32,
    pub intro: &'static str,
    pub fog: bool,
    /// game.day: the sun is shown instead of the moon.
    pub day: bool,
}

const LEVELS: [Level; crate::LAST_LEVEL as usize] = [
    Level { fill: 0x354a55, intro: "... Beware of the Shadows swallowed by Fog ...", fog: true, day: false },
    Level { fill: 0x355455, intro: "... A danger that lurks below ...", fog: true, day: false },
    Level { fill: 0x366077, intro: "... Darkness grasps The Middle of the Night ...", fog: true, day: false },
    Level { fill: 0x366077, intro: "... Fog still holds her Strings ...", fog: true, day: false },
    Level { fill: 0x6a95ad, intro: "... New Dawn ...", fog: true, day: true },
];

pub fn level(id: u32) -> &'static Level {
    &LEVELS[id as usize - 1]
}
