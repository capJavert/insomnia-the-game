// Phaser sprite frames and AnimationManager: named animations of atlas or
// spritesheet frames played at a fixed rate.

#[derive(Clone, PartialEq, Debug)]
pub enum FrameId {
    /// Spritesheet frame number.
    Index(u32),
    /// Atlas frame name.
    Name(String),
}

/// Phaser.Animation.generateFrameNames(prefix, start, end): prefix1..prefixN.
pub fn frame_names(prefix: &str, start: u32, end: u32) -> Vec<FrameId> {
    (start..=end).map(|i| FrameId::Name(format!("{prefix}{i}"))).collect()
}

struct Animation {
    name: &'static str,
    frames: Vec<FrameId>,
    /// Seconds per frame (1 / frameRate).
    delay: f32,
    looping: bool,
}

pub struct Animations {
    list: Vec<Animation>,
    current: Option<usize>,
    index: usize,
    until_next: f32,
    playing: bool,
    frame: FrameId,
}

impl Animations {
    pub fn new(initial: FrameId) -> Self {
        Self { list: Vec::new(), current: None, index: 0, until_next: 0.0, playing: false, frame: initial }
    }

    /// animations.add(name, frames, frameRate, loop)
    pub fn add(&mut self, name: &'static str, frames: Vec<FrameId>, fps: f32, looping: bool) {
        self.list.push(Animation { name, frames, delay: 1.0 / fps, looping });
    }

    /// animations.play(name): starts from the first frame, which shows for one
    /// full delay. Playing the animation that is already running does nothing,
    /// as in Phaser, so it can be called every update.
    pub fn play(&mut self, name: &str) {
        let index = self.list.iter().position(|a| a.name == name).unwrap_or_else(|| panic!("no animation {name}"));
        if self.current == Some(index) && self.playing {
            return;
        }
        self.current = Some(index);
        self.index = 0;
        self.until_next = self.list[index].delay;
        self.playing = true;
        self.frame = self.list[index].frames[0].clone();
    }

    /// animations.stop(): keeps the current frame.
    pub fn stop(&mut self) {
        self.playing = false;
    }

    pub fn current(&self) -> Option<&'static str> {
        self.current.map(|i| self.list[i].name)
    }

    pub fn update(&mut self, dt: f32) {
        let (true, Some(current)) = (self.playing, self.current) else { return };
        let animation = &self.list[current];
        self.until_next -= dt;
        // Like Phaser, skip frames if more than one delay has passed.
        while self.until_next <= 0.0 {
            self.until_next += animation.delay;
            if self.index + 1 < animation.frames.len() {
                self.index += 1;
            } else if animation.looping {
                self.index = 0;
            } else {
                self.playing = false;
                break;
            }
        }
        self.frame = animation.frames[self.index].clone();
    }

    pub fn frame(&self) -> &FrameId {
        &self.frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_cycles_every_three_delays_at_60_fps() {
        // Player.js: idle = girl-idle1..3 at 11 fps, looping. Chrome showed
        // a ~273 ms cycle (3 x 90.9 ms).
        let mut animations = Animations::new(FrameId::Name("girl-falling1".to_owned()));
        animations.add("idle", frame_names("girl-idle", 1, 3), 11.0, true);
        animations.play("idle");
        assert_eq!(animations.frame(), &FrameId::Name("girl-idle1".to_owned()));

        let mut changes = Vec::new();
        let mut last = animations.frame().clone();
        for step in 1..=60 {
            animations.update(1.0 / 60.0);
            if animations.frame() != &last {
                last = animations.frame().clone();
                changes.push((step, last.clone()));
            }
        }
        // A frame change lands on the first 60 fps tick at or after each multiple of 1/11 s.
        let steps: Vec<u32> = changes.iter().map(|(s, _)| *s).collect();
        assert_eq!(steps, vec![6, 11, 17, 22, 28, 33, 39, 44, 50, 55]);
        let names: Vec<String> = changes.iter().take(4).map(|(_, f)| format!("{f:?}")).collect();
        assert_eq!(names, ["Name(\"girl-idle2\")", "Name(\"girl-idle3\")", "Name(\"girl-idle1\")", "Name(\"girl-idle2\")"]);
    }

    #[test]
    fn play_same_animation_does_not_restart() {
        let mut animations = Animations::new(FrameId::Index(0));
        animations.add("idle", vec![FrameId::Index(0), FrameId::Index(1)], 10.0, true);
        animations.play("idle");
        animations.update(0.15);
        animations.play("idle");
        assert_eq!(animations.frame(), &FrameId::Index(1));
    }

    #[test]
    fn non_looping_stops_on_last_frame() {
        let mut animations = Animations::new(FrameId::Index(0));
        animations.add("once", vec![FrameId::Index(0), FrameId::Index(1)], 10.0, false);
        animations.play("once");
        animations.update(1.0);
        assert_eq!(animations.frame(), &FrameId::Index(1));
        assert_eq!(animations.current(), Some("once"));
    }
}
