//! Small deterministic PRNG. Each decision is keyed by seed and a model path, so the same
//! seed and path always give the same value regardless of traversal order.

/// SplitMix64 stream seeded from a seed and a key.
pub(crate) struct Rng {
    state: u64,
}

impl Rng {
    /// A stream for the decision at `key` under `seed`.
    pub(crate) fn at(seed: u64, key: &str) -> Self {
        Self {
            state: mix(seed ^ fnv1a(key)),
        }
    }

    pub(crate) fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        mix(self.state)
    }

    /// Uniform value in `0..n`; returns 0 when `n` is 0.
    pub(crate) fn below(&mut self, n: u64) -> u64 {
        if n == 0 { 0 } else { self.next_u64() % n }
    }
}

fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn fnv1a(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_key_same_stream() {
        let a: Vec<u64> = (0..4)
            .map(|_| 0)
            .scan(Rng::at(7, "k"), |r, _| Some(r.next_u64()))
            .collect();
        let b: Vec<u64> = (0..4)
            .map(|_| 0)
            .scan(Rng::at(7, "k"), |r, _| Some(r.next_u64()))
            .collect();
        assert_eq!(a, b);
    }

    #[test]
    fn different_seed_or_key_differs() {
        assert_ne!(Rng::at(1, "k").next_u64(), Rng::at(2, "k").next_u64());
        assert_ne!(Rng::at(1, "k").next_u64(), Rng::at(1, "j").next_u64());
    }

    #[test]
    fn below_stays_in_range() {
        let mut r = Rng::at(3, "range");
        assert!((0..1000).all(|_| r.below(5) < 5));
        assert_eq!(r.below(0), 0);
    }
}
