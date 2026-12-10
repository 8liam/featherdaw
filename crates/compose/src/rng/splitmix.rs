//! SplitMix64. Hand-written so a dependency update never changes output.

use super::config::{FLOAT_BITS, INCREMENT, MIX_A, MIX_B, SHIFT_A, SHIFT_B, SHIFT_C};

/// A small seeded generator.
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    /// The same seed always yields the same sequence.
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// The next 64 random bits.
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(INCREMENT);
        let mut z = self.0;
        z = (z ^ (z >> SHIFT_A)).wrapping_mul(MIX_A);
        z = (z ^ (z >> SHIFT_B)).wrapping_mul(MIX_B);
        z ^ (z >> SHIFT_C)
    }

    /// A value below `bound`, or 0 when `bound` is 0.
    pub fn below(&mut self, bound: usize) -> usize {
        match bound {
            0 => 0,
            _ => (self.next_u64() % bound as u64) as usize,
        }
    }

    /// A value in 0.0 .. 1.0.
    pub fn unit(&mut self) -> f32 {
        (self.next_u64() >> (u64::BITS - FLOAT_BITS)) as f32 / (1u32 << FLOAT_BITS) as f32
    }

    /// A value in -limit ..= limit.
    pub fn spread(&mut self, limit: i64) -> i64 {
        let limit = limit.max(0);
        self.below(limit as usize * 2 + 1) as i64 - limit
    }

    /// One item of a slice, or `None` when it is empty.
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        items.get(self.below(items.len()))
    }
}
