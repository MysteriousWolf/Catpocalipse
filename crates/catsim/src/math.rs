//! Numbers that come out the same on every machine.

use serde::{Deserialize, Serialize};

pub use std::f64::consts::PI;

pub fn sin(a: f64) -> f64 {
    libm::sin(a)
}
pub fn cos(a: f64) -> f64 {
    libm::cos(a)
}
pub fn atan2(y: f64, x: f64) -> f64 {
    libm::atan2(y, x)
}
pub fn exp(a: f64) -> f64 {
    libm::exp(a)
}
/// Length of a 2D vector. Square root is exact by the IEEE standard, so the built-in one is safe.
pub fn hypot(x: f64, z: f64) -> f64 {
    (x * x + z * z).sqrt()
}
pub fn hypot3(x: f64, y: f64, z: f64) -> f64 {
    (x * x + y * y + z * z).sqrt()
}

pub fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
/// Share of the remaining distance to cover this step when approaching a target at `rate` per second.
pub fn ease(rate: f64, dt: f64) -> f64 {
    1.0 - exp(-rate * dt)
}
/// -1, 0 or 1. Unlike `f64::signum`, zero has no sign.
pub fn sign(v: f64) -> f64 {
    if v > 0.0 {
        1.0
    } else if v < 0.0 {
        -1.0
    } else {
        0.0
    }
}
/// Brings an angle into -π..π.
pub fn wrap_angle(a: f64) -> f64 {
    atan2(sin(a), cos(a))
}
/// Unit vector of a heading: yaw 0 looks along +Z.
pub fn heading(yaw: f64) -> (f64, f64) {
    (sin(yaw), cos(yaw))
}
/// Squared distance on the ground plane.
pub fn dist2(ax: f64, az: f64, bx: f64, bz: f64) -> f64 {
    (ax - bx) * (ax - bx) + (az - bz) * (az - bz)
}
pub fn dist(ax: f64, az: f64, bx: f64, bz: f64) -> f64 {
    dist2(ax, az, bx, bz).sqrt()
}

/// A point on the ground plane.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f64,
    pub z: f64,
}

/// Seeded generator (mulberry32): the town is identical on every machine that shares a seed.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rng {
    state: u32,
}

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self { state: seed }
    }
    /// Next number in 0..1.
    pub fn unit(&mut self) -> f64 {
        self.state = self.state.wrapping_add(0x6d2b_79f5);
        let s = self.state;
        let mut t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
    pub fn range(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.unit()
    }
    /// Whole number from `low` to `high`, both included.
    pub fn int(&mut self, low: i32, high: i32) -> i32 {
        self.range(f64::from(low), f64::from(high) + 1.0).floor() as i32
    }
    pub fn chance(&mut self, probability: f64) -> bool {
        self.unit() < probability
    }
    pub fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[(self.unit() * from.len() as f64) as usize]
    }
    /// 1 or -1.
    pub fn side(&mut self) -> f64 {
        if self.chance(0.5) { 1.0 } else { -1.0 }
    }
}
