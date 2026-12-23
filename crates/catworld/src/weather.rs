//! Weather is one global state. Set the targets; wetness and puddles follow in their own time.
use bevy::prelude::*;
use crate::{material::*, wind::Wind};

#[derive(Resource, Clone, Copy, Debug)]
pub struct Weather {
    /// Rain falling now, 0..1. 0.3 is drizzle, 1 a downpour.
    pub rain: f32,
    /// Cloud cover 0..1. The sun is gone above about 0.9.
    pub cloud: f32,
    /// Ground fog 0..1.
    pub fog: f32,
    /// Dust and moisture in the air 0..1; softens distance and warms sunsets.
    pub haze: f32,
    /// How wet surfaces are, 0..1. Follows the rain; dries in minutes, faster in sun and wind.
    pub wet: f32,
    /// How full puddles are, 0..1. Slower than `wet` both ways.
    pub puddles: f32,
}
impl Default for Weather { fn default() -> Self { Self { rain: 0.0, cloud: 0.3, fog: 0.0, haze: 0.15, wet: 0.0, puddles: 0.0 } } }
impl Weather {
    /// Weather that has been going on for a while: `rain` 0..1 sets clouds, wetness and puddles to match.
    pub fn settled(rain: f32) -> Self { let r = rain.clamp(0.0, 1.0); if r <= 0.0 { Self::default() } else { Self { rain: r, cloud: 0.72 + 0.28 * r, fog: 0.05 * r, haze: 0.3, wet: (0.55 + r).min(1.0), puddles: (0.35 + 0.65 * r).min(1.0) } } }
    fn step(&mut self, dt: f32, sun: f32, wind: f32) {
        let up = (0.25 + self.rain).min(1.0); if self.rain > 0.01 { self.wet += (up - self.wet).max(0.0) * dt / 14.0; self.puddles += (up - self.puddles).max(0.0) * dt * self.rain / 70.0; }
        else { let k = 0.35 + 0.9 * sun + 0.08 * wind; self.wet -= dt * k / 110.0; self.puddles -= dt * k / 420.0; } self.wet = self.wet.clamp(0.0, 1.0); self.puddles = self.puddles.clamp(0.0, 1.0);
    }
}
/// Cats (and anything else) that push plants aside: feet position and body radius. Fill it every frame; 16 nearest the camera count.
#[derive(Resource, Clone, Debug, Default)]
pub struct Walkers(pub Vec<(Vec3, f32)>);
/// Rings on the pond. Call `add` when a paw or a drop touches the water; old ones fade by themselves.
#[derive(Resource, Clone, Debug, Default)]
pub struct Ripples(Vec<(Vec2, f32, f32)>);
impl Ripples { pub fn add(&mut self, at: Vec2, strength: f32) { if self.0.len() >= MAX_RIPPLES { self.0.remove(0); } self.0.push((at, 0.0, strength)); } }

#[derive(Component)] pub struct Rain;
pub fn setup(mut c: Commands, mut me: ResMut<Assets<Mesh>>, mut ma: ResMut<Assets<RainMaterial>>, ground: Res<crate::Shared>, q: Res<crate::Quality>) {
    let (drops, crowns) = [(1200, 160), (3200, 420), (6500, 800)][q.0.min(2) as usize]; let mut b = crate::mesher::Builder::new(); let mut r = crate::rng::Rng::new(5);
    for i in 0..drops + crowns { let s = b.pos.len() as u32; let p = Vec3::new(r.next(), r.next(), r.next()); let k = if i < drops { 0.0 } else { 1.0 }; let t = Vec4::new(r.next(), r.next(), k, r.next()); for (u, v) in [(-1.0, 0.0), (1.0, 0.0), (1.0, 1.0), (-1.0, 1.0)] { b.vertex(crate::mesher::V { p, n: Vec3::Y, uv: Vec2::new(u, v) }, Vec2::ZERO, t); } b.idx.extend([s, s + 1, s + 2, s, s + 2, s + 3]); }
    c.spawn((Rain, Mesh3d(me.add(b.build())), MeshMaterial3d(ma.add(RainMaterial { world: default(), map: ground.map.clone() })), bevy::camera::visibility::NoFrustumCulling, bevy::light::NotShadowCaster, Visibility::Hidden, Transform::default()));
}
#[allow(clippy::too_many_arguments)]
pub fn update(time: Res<Time>, mut w: ResMut<Weather>, mut wind: ResMut<Wind>, day: Res<crate::sky::DayLight>, walk: Res<Walkers>, mut rip: ResMut<Ripples>, mut st: ResMut<WorldState>, q: Res<crate::Quality>, g: Res<crate::Shared>, cam: Query<&GlobalTransform, With<crate::WorldCamera>>, mut vis: Query<&mut Visibility, With<Rain>>) {
    let dt = time.delta_secs(); wind.time += dt; let sun = (day.key.y / 60_000.0).min(1.0); let sp = wind.speed; w.step(dt, sun, sp);
    let u = &mut st.0; u.wind = wind.uniform(); u.weather = Vec4::new(w.rain, w.wet, w.puddles, w.cloud); u.time = Vec4::new(wind.time, q.0 as f32, crate::ground::WATER_Y, if g.pond.is_some() { 0.48 } else { 0.0 }); u.map = Vec4::new(g.min.x, g.min.y, 1.0 / g.size, g.size); u.water = g.pond.unwrap_or_default();
    let eye = cam.iter().next().map(|t| t.translation()).unwrap_or_default(); let mut near = walk.0.clone(); near.sort_by(|a, b| a.0.distance_squared(eye).total_cmp(&b.0.distance_squared(eye))); u.cats = [Vec4::ZERO; MAX_CATS]; for (o, (p, r)) in u.cats.iter_mut().zip(near) { *o = p.extend(r); }
    for r in &mut rip.0 { r.1 += dt; } rip.0.retain(|r| r.1 < 4.0); u.ripples = [Vec4::ZERO; MAX_RIPPLES]; for (o, r) in u.ripples.iter_mut().zip(&rip.0) { *o = Vec4::new(r.0.x, r.0.y, r.1, r.2); }
    for mut v in &mut vis { v.set_if_neq(if w.rain > 0.01 { Visibility::Visible } else { Visibility::Hidden }); }
}
