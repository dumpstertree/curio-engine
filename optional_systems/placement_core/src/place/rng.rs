use crate::maths::length;

/// A small random number stream. The same keys always give the same numbers, on every machine.
#[derive(Debug, Clone)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(keys: &[u64]) -> Rng {
        let mut state = 0x9e37_79b9_7f4a_7c15u64;
        for key in keys {
            state = mix(state ^ key.wrapping_mul(0xbf58_476d_1ce4_e5b9)).wrapping_add(0x9e37_79b9_7f4a_7c15);
        }
        Rng { state }
    }

    pub fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        mix(self.state)
    }

    /// From 0 up to 1.
    pub fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn range(&mut self, [from, to]: [f32; 2]) -> f32 {
        from + (to - from) * self.unit()
    }

    /// A whole number from `from` to `to`, both included.
    pub fn whole(&mut self, [from, to]: [u32; 2]) -> u32 {
        from + (self.next() % (to.saturating_sub(from) as u64 + 1)) as u32
    }

    /// A length of 1 in any direction.
    pub fn direction(&mut self) -> [f32; 2] {
        loop {
            let p = [self.unit() * 2.0 - 1.0, self.unit() * 2.0 - 1.0];
            let l = length(p[0], p[1]);
            if l > 0.05 && l <= 1.0 {
                return [p[0] / l, p[1] / l];
            }
        }
    }

    /// One of `list` by its weights.
    pub fn pick<'a>(&mut self, list: &'a [(String, f32)]) -> Option<&'a str> {
        let total: f32 = list.iter().map(|x| x.1).sum();
        let mut at = self.unit() * total;
        let mut last = None;
        for (name, weight) in list.iter().filter(|x| x.1 > 0.0) {
            last = Some(name.as_str());
            if at < *weight {
                break;
            }
            at -= weight;
        }
        last
    }
}

fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// FNV-1a, so a name gives the same key in every build.
pub fn hash(text: &str) -> u64 {
    hash_bytes(text.bytes())
}

pub fn hash_bytes(bytes: impl Iterator<Item = u8>) -> u64 {
    bytes.fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

/// Several keys made one.
pub fn join(keys: &[u64]) -> u64 {
    Rng::new(keys).next()
}
