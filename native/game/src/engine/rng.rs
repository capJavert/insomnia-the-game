// game.rnd equivalent: a small xorshift generator. Seeded, so --shot frames
// with random effects (rain) are reproducible.

pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(seed.max(1))
    }

    fn next(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }

    /// Uniform in [min, max).
    pub fn range(&mut self, min: f32, max: f32) -> f32 {
        min + (max - min) * (self.next() as f32 / (u32::MAX as f32 + 1.0))
    }
}
