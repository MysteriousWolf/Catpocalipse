//! Small seeded generator (PCG-XSH-RR 32). Integer only, so the same seed
//! composes the same music on every platform.

#[derive(Clone, Copy, Debug)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        let mut r = Rng { state: seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x853C_49E6_748F_EA9B };
        r.next();
        r.next();
        r
    }

    pub fn next(&mut self) -> u32 {
        let old = self.state;
        self.state = old.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let x = (((old >> 18) ^ old) >> 27) as u32;
        x.rotate_right((old >> 59) as u32)
    }

    /// 0.0 .. 1.0
    pub fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 / (1u32 << 24) as f32
    }

    /// -1.0 .. 1.0
    pub fn bi(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }

    pub fn below(&mut self, n: usize) -> usize {
        ((self.next() as u64 * n as u64) >> 32) as usize
    }

    pub fn chance(&mut self, p: f32) -> bool {
        self.unit() < p
    }

    pub fn pick<T: Copy>(&mut self, xs: &[T]) -> T {
        xs[self.below(xs.len())]
    }

    /// Index chosen in proportion to its weight.
    pub fn weighted(&mut self, w: &[u16]) -> usize {
        let total: u32 = w.iter().map(|&x| x as u32).sum();
        let mut r = self.below(total.max(1) as usize) as u32;
        for (i, &x) in w.iter().enumerate() {
            if r < x as u32 {
                return i;
            }
            r -= x as u32;
        }
        0
    }
}
