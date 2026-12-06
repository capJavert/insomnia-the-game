// localStorage replacement. The web build stores, under uniqueKey:
//   uniqueKey           -> highest unlocked level (LevelSelect, Main.gameEnd)
//   uniqueKey + "L" + N -> best progress reached in level N (Main, Stats)
// Here they live in a small text file in SDL's per-user data folder
// (ux0:data/pucko/insomnia/ on Vita).

use std::fs;
use std::path::PathBuf;

use crate::LAST_LEVEL;

const FILE: &str = "save.txt";

pub struct Save {
    path: Option<PathBuf>,
    progress: Option<u32>,
    scores: [Option<i64>; LAST_LEVEL as usize],
}

impl Save {
    pub fn load() -> Self {
        let path = sdl2::filesystem::pref_path("pucko", "insomnia").ok().map(|dir| PathBuf::from(dir).join(FILE));
        let mut save = Self { path, progress: None, scores: [None; LAST_LEVEL as usize] };
        let Some(contents) = save.path.as_ref().and_then(|path| fs::read_to_string(path).ok()) else {
            return save;
        };
        for line in contents.lines() {
            let Some((key, value)) = line.split_once('=') else { continue };
            match key {
                "progress" => save.progress = value.parse().ok(),
                _ => {
                    if let Some(level) = key.strip_prefix('L').and_then(|n| n.parse::<usize>().ok()) {
                        if (1..=LAST_LEVEL as usize).contains(&level) {
                            save.scores[level - 1] = value.parse().ok();
                        }
                    }
                }
            }
        }
        save
    }

    fn write(&self) {
        let Some(path) = &self.path else { return };
        let mut contents = String::new();
        if let Some(progress) = self.progress {
            contents.push_str(&format!("progress={progress}\n"));
        }
        for (i, score) in self.scores.iter().enumerate() {
            if let Some(score) = score {
                contents.push_str(&format!("L{}={score}\n", i + 1));
            }
        }
        // Losing a save write shouldn't crash the game, as with localStorage quota errors.
        let _ = fs::write(path, contents);
    }

    /// Highest unlocked level, or None if never set (LevelSelect then sets 1).
    pub fn progress(&self) -> Option<u32> {
        self.progress
    }

    pub fn set_progress(&mut self, level: u32) {
        self.progress = Some(level);
        self.write();
    }

    pub fn score(&self, level: u32) -> Option<i64> {
        self.scores[level as usize - 1]
    }

    /// Main.gameOver / mainMenu / gameEnd: keep the best progress per level.
    /// Like the web build, an unplayed level records even 0.
    pub fn record_score(&mut self, level: u32, progress: i64) {
        let slot = &mut self.scores[level as usize - 1];
        if slot.is_none_or(|best| best < progress) {
            *slot = Some(progress);
            self.write();
        }
    }
}
