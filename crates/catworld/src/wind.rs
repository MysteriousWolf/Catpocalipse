//! One wind for everything: trees, grass, rain and (through [`Wind::at`]) fur.
use bevy::prelude::*;

/// The shared wind field. `wind_at` in shaders/common.wesl gives the same numbers on the GPU.
#[derive(Resource, Clone, Copy, Debug)]
pub struct Wind {
    /// Where the wind blows to, on the ground plane (x, z). Unit length.
    pub dir: Vec2,
    /// Metres per second well above the ground.
    pub speed: f32,
    /// 0 steady, 1 strong gusts.
    pub gust: f32,
    /// Seconds, advanced by the plugin.
    pub time: f32,
}
impl Default for Wind { fn default() -> Self { Self { dir: Vec2::new(0.8, 0.6), speed: 2.5, gust: 0.7, time: 0.0 } } }
impl Wind {
    pub fn uniform(&self) -> Vec4 { Vec4::new(self.dir.x, self.dir.y, self.speed, self.gust) }
    /// Wind velocity in m/s at a world position.
    pub fn at(&self, p: Vec3) -> Vec3 {
        let (d, t, w) = (self.dir, self.time, self.gust); let q = p.xz(); let n = Vec2::new(-d.y, d.x); let (along, across) = (q.dot(d), q.dot(n));
        let g = 0.5 + 0.30 * (along * 0.22 - t * 0.9 + 1.7 * (across * 0.13 + t * 0.21).sin()).sin() + 0.20 * (along * 0.61 - t * 2.1 + across * 0.27).sin();
        let side = 0.35 * (along * 0.4 - t * 1.6 + across * 0.5).sin() + 0.15 * (t * 3.7 + along * 1.3).sin(); let h = (0.45 + p.y * 0.12).clamp(0.45, 1.0);
        let v = (d * (1.0 + (g * 1.7 - 1.0) * w) + n * side * w * 0.6) * self.speed * h; Vec3::new(v.x, 0.0, v.y)
    }
}
