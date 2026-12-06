// localStorage replacement. The web build stores, under uniqueKey:
//   uniqueKey           -> highest unlocked level (LevelSelect, Main.gameEnd)
//   uniqueKey + "L" + N -> best progress reached in level N (Main, Stats)
// Here they live in a small text file in SDL's per-user data folder
// (ux0:data/pucko/insomnia/ on Vita).

use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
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
        if let Err(error) = atomic_write(path, contents.as_bytes()) {
            eprintln!("Could not save game progress: {error}");
        }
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


fn atomic_write(path: &Path, contents: &[u8]) -> io::Result<()> {
    static NEXT_FILE: AtomicU64 = AtomicU64::new(0);
    let id = NEXT_FILE.fetch_add(1, Ordering::Relaxed);
    let temporary = path.with_extension(format!("{}.{}.tmp", std::process::id(), id));
    let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&temporary)?;
    let result = (|| {
        file.write_all(contents)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}


#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failed_save_publication_keeps_previous_data() {
        let root = std::env::temp_dir().join(format!("insomnia-save-test-{}-{}",
            std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir(&root).unwrap();
        let path = root.join("save.txt");
        atomic_write(&path, b"progress=2").unwrap();
        atomic_write(&path, b"progress=3").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"progress=3");
        let blocked = root.join("blocked");
        fs::create_dir(&blocked).unwrap();
        fs::write(blocked.join("existing"), b"keep").unwrap();
        assert!(atomic_write(&blocked, b"replacement").is_err());
        assert_eq!(fs::read(blocked.join("existing")).unwrap(), b"keep");
        assert_eq!(fs::read(&path).unwrap(), b"progress=3");
        assert_eq!(fs::read_dir(&root).unwrap().count(), 2);
        fs::remove_dir_all(root).unwrap();
    }
}
