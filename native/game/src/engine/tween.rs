// Phaser.Tween equivalent for a single value. The web build only uses linear
// easing (Easing.Linear.None, Easing.Default and null all resolve to it).

pub struct Tween {
    from: f32,
    to: f32,
    duration: f32,
    elapsed: f32,
}

impl Tween {
    /// `duration` in seconds.
    pub fn new(from: f32, to: f32, duration: f32) -> Self {
        Self { from, to, duration, elapsed: 0.0 }
    }

    pub fn update(&mut self, dt: f32) {
        self.elapsed = (self.elapsed + dt).min(self.duration);
    }

    pub fn value(&self) -> f32 {
        if self.duration <= 0.0 {
            return self.to;
        }
        self.from + (self.to - self.from) * (self.elapsed / self.duration)
    }

    pub fn done(&self) -> bool {
        self.elapsed >= self.duration
    }
}

/// Phaser game.time.events.add: fires once after `delay` seconds.
pub struct Timer {
    remaining: f32,
    fired: bool,
}

impl Timer {
    pub fn new(delay: f32) -> Self {
        Self { remaining: delay, fired: false }
    }

    /// Returns true on the update the timer elapses, once.
    pub fn update(&mut self, dt: f32) -> bool {
        if self.fired {
            return false;
        }
        self.remaining -= dt;
        if self.remaining <= 0.0 {
            self.fired = true;
            return true;
        }
        false
    }
}
