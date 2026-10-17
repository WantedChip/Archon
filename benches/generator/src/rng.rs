//! Deterministic pseudo-random number generator for reproducible code generation.
//!
//! Uses SplitMix64 algorithm to guarantee byte-for-byte identical streams across
//! all architectures, OS platforms, and compiler releases.

/// Deterministic PRNG using SplitMix64.
#[derive(Debug, Clone)]
pub struct DeterministicRng {
    state: u64,
}

impl DeterministicRng {
    /// Constructs a new PRNG instance seeded with a 64-bit integer.
    pub fn new(seed: u64) -> Self {
        let mut rng = Self { state: seed };
        if rng.state == 0 {
            rng.state = 0x853c49e6748fea9b;
        }
        rng
    }

    /// Generates the next pseudo-random 64-bit unsigned integer.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }

    /// Generates a `usize` in the range `[min, max)`. If `min >= max`, returns `min`.
    pub fn next_range(&mut self, min: usize, max: usize) -> usize {
        if min >= max {
            return min;
        }
        let span = (max - min) as u64;
        min + (self.next_u64() % span) as usize
    }

    /// Chooses an element from a non-empty slice deterministically.
    pub fn choose<'a, T>(&mut self, slice: &'a [T]) -> Option<&'a T> {
        if slice.is_empty() {
            None
        } else {
            let idx = self.next_range(0, slice.len());
            Some(&slice[idx])
        }
    }

    /// Generates a boolean flag with `numerator / denominator` probability.
    pub fn gen_bool(&mut self, numerator: usize, denominator: usize) -> bool {
        if denominator == 0 {
            return false;
        }
        self.next_range(0, denominator) < numerator
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_deterministic_output() {
        let mut rng1 = DeterministicRng::new(42);
        let mut rng2 = DeterministicRng::new(42);

        for _ in 0..100 {
            assert_eq!(rng1.next_u64(), rng2.next_u64());
            assert_eq!(rng1.next_range(5, 50), rng2.next_range(5, 50));
        }
    }

    #[test]
    fn test_range_bounds() {
        let mut rng = DeterministicRng::new(12345);
        for _ in 0..1000 {
            let val = rng.next_range(10, 20);
            assert!((10..20).contains(&val));
        }
    }
}
