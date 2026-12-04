//! Source Mulberry32 sequence shared by authored world generators.

pub(super) struct SourceRandom(u32);

impl SourceRandom {
    pub(super) const fn new(seed: u32) -> Self {
        Self(seed)
    }

    pub(super) fn next_bits(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut bits = (self.0 ^ (self.0 >> 15)).wrapping_mul(self.0 | 1);
        bits ^= bits.wrapping_add((bits ^ (bits >> 7)).wrapping_mul(bits | 61));
        bits ^ (bits >> 14)
    }

    pub(super) fn range(&mut self, min: f64, max: f64) -> f64 {
        min + (max - min) * f64::from(self.next_bits()) / 4_294_967_296.0
    }
}
