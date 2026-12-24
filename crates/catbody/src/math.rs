//! Small numeric helpers shared by the animator.
use glam::{Quat, Vec3};
pub fn sat(v: f32) -> f32 { v.clamp(0.0, 1.0) }
pub fn mix(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
pub fn smooth(t: f32) -> f32 { let t = sat(t); t * t * (3.0 - 2.0 * t) }
/// 0 at both ends, 1 in the middle.
pub fn bell(t: f32) -> f32 { (std::f32::consts::PI * sat(t)).sin() }
pub fn damp(a: f32, b: f32, k: f32, dt: f32) -> f32 { b + (a - b) * (-k * dt).exp() }
pub fn wrap(a: f32) -> f32 { a.sin().atan2(a.cos()) }
/// Shortest signed distance on a circle of length 1.
pub fn wrap1(a: f32) -> f32 { a - a.round() }
pub fn rx(a: f32) -> Quat { Quat::from_rotation_x(a) }
pub fn ry(a: f32) -> Quat { Quat::from_rotation_y(a) }
pub fn rz(a: f32) -> Quat { Quat::from_rotation_z(a) }
pub fn turn(from: Vec3, to: Vec3) -> Quat { Quat::from_rotation_arc(from.normalize_or(Vec3::Z), to.normalize_or(Vec3::Z)) }

/// Damped spring towards a moving goal, solved implicitly so that no step size can blow it up.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spring { pub x: f32, pub v: f32 }
impl Spring {
    /// `f` in Hz, `z` damping ratio (1 = no overshoot), `push` an extra acceleration.
    pub fn step(&mut self, goal: f32, f: f32, z: f32, push: f32, dt: f32) -> f32 {
        let w = f * std::f32::consts::TAU;
        self.v = (self.v + dt * (w * w * (goal - self.x) + push)) / (1.0 + 2.0 * z * w * dt + w * w * dt * dt);
        self.x += self.v * dt; self.x
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Spring3 { pub x: Vec3, pub v: Vec3 }
impl Spring3 {
    pub fn step(&mut self, goal: Vec3, f: f32, z: f32, push: Vec3, dt: f32) -> Vec3 {
        let w = f * std::f32::consts::TAU;
        self.v = (self.v + dt * (w * w * (goal - self.x) + push)) / (1.0 + 2.0 * z * w * dt + w * w * dt * dt);
        self.x += self.v * dt; self.x
    }
}
#[derive(Clone, Debug)]
pub struct Rng(pub u32);
impl Rng { pub fn f(&mut self) -> f32 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 17; self.0 ^= self.0 << 5; (self.0 >> 8) as f32 / 16777216.0 } }
