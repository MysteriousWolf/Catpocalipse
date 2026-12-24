//! What a district looks like, as data. Profiles blend across borders; weather stays global.
//! Only the cozy starter region is tuned. New regions are new values here, not new code.
use bevy::prelude::*;
use crate::{mesher::rgb, rng::{Rng, smooth}};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Species { Apple, Birch, Lime }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WallKind { Brick, Render, WhitePaint }

/// Values of `Profile::style`.
pub const COZY: u32 = 0; pub const DOCKS: u32 = 1;
/// Weights need not add up to one.
#[derive(Clone, Debug)]
pub struct Profile {
    /// Which family of things belongs here: `COZY` or `DOCKS`. Cannot be blended; the nearer one counts.
    pub style: u32,
    pub trees: Vec<(Species, f32)>,
    pub walls: Vec<(WallKind, f32)>,
    /// Colours houses pick from.
    pub paint: Vec<Vec3>, pub render: Vec<Vec3>, pub roof: Vec<Vec3>,
    pub brick: Vec3,
    /// Range of age and neglect, 0 new .. 1 falling apart.
    pub wear: (f32, f32),
    pub grass: Vec3,
    /// How far lawns are left to grow, metres.
    pub lawn: f32, pub rough_grass: f32,
    /// Share of house walls with climbing ivy.
    pub ivy: f32,
    pub lamp: Vec3, pub fog_tint: Vec3, pub ground_bounce: Vec3,
    /// Stops added to the exposure, then colour grading.
    pub exposure: f32, pub temperature: f32, pub tint: f32, pub saturation: f32, pub contrast: f32,
}
impl Profile {
    pub fn cozy() -> Self {
        Self {
            style: COZY, trees: vec![(Species::Apple, 0.45), (Species::Birch, 0.3), (Species::Lime, 0.25)], walls: vec![(WallKind::Brick, 0.55), (WallKind::Render, 0.3), (WallKind::WhitePaint, 0.15)],
            paint: vec![rgb(0x2f5d50), rgb(0x8c2f26), rgb(0x2b4a6b), rgb(0xe4ddcb), rgb(0x5b6e3f), rgb(0xc99a3b)], render: vec![rgb(0xe8dcc0), rgb(0xe9d3b4), rgb(0xdfe0d4), rgb(0xe6c7a9)], roof: vec![rgb(0x9a4f35), rgb(0x86452f), rgb(0x6b4a3d), rgb(0x5a5552)],
            brick: Vec3::new(1.0, 0.98, 0.96), wear: (0.15, 0.65), grass: Vec3::new(0.112, 0.143, 0.054), lawn: 0.065, rough_grass: 0.34, ivy: 0.5,
            lamp: Vec3::new(1.0, 0.66, 0.34), fog_tint: Vec3::new(1.0, 0.985, 0.95), ground_bounce: Vec3::new(0.13, 0.14, 0.07), exposure: 0.0, temperature: 0.008, tint: 0.0, saturation: 1.10, contrast: 1.09,
        }
    }
    /// The look for a district's mood.
    pub fn mood(mood: &str) -> Self { if mood == "industrial" { Self::industrial() } else { Self::cozy() } }
    /// The docks: soot-dark brick, grey render, straw for grass, rust, sodium lamps and a cold haze.
    pub fn industrial() -> Self {
        Self {
            style: DOCKS, trees: vec![(Species::Birch, 1.0)], walls: vec![(WallKind::Brick, 0.75), (WallKind::Render, 0.25)],
            paint: vec![rgb(0x3b4a52), rgb(0x5a3a2c), rgb(0x46503f), rgb(0x8a8472), rgb(0x2f3a40), rgb(0x9a6a2c)], render: vec![rgb(0xa8a498), rgb(0x99958a), rgb(0xb2a793), rgb(0x8f938f)], roof: vec![rgb(0x55565a), rgb(0x47494d), rgb(0x5d5149), rgb(0x3f4145)],
            brick: Vec3::new(0.66, 0.58, 0.54), wear: (0.55, 1.0), grass: Vec3::new(0.150, 0.138, 0.062), lawn: 0.10, rough_grass: 0.36, ivy: 0.12,
            lamp: Vec3::new(1.0, 0.52, 0.16), fog_tint: Vec3::new(0.90, 0.95, 1.02), ground_bounce: Vec3::new(0.12, 0.11, 0.095), exposure: 0.15, temperature: -0.012, tint: 0.0, saturation: 0.86, contrast: 1.07,
        }
    }
    fn mix(&self, o: &Self, t: f32) -> Self {
        let l = |a: f32, b: f32| a + (b - a) * t; let mut r = if t < 0.5 { self.clone() } else { o.clone() };
        r.grass = self.grass.lerp(o.grass, t); r.brick = self.brick.lerp(o.brick, t); r.lamp = self.lamp.lerp(o.lamp, t); r.fog_tint = self.fog_tint.lerp(o.fog_tint, t); r.ground_bounce = self.ground_bounce.lerp(o.ground_bounce, t); r.lawn = l(self.lawn, o.lawn); r.rough_grass = l(self.rough_grass, o.rough_grass);
        r.exposure = l(self.exposure, o.exposure); r.temperature = l(self.temperature, o.temperature); r.tint = l(self.tint, o.tint); r.saturation = l(self.saturation, o.saturation); r.contrast = l(self.contrast, o.contrast); r.ivy = l(self.ivy, o.ivy); r.wear = (l(self.wear.0, o.wear.0), l(self.wear.1, o.wear.1));
        // Lists hold choices, not numbers: near a border both sets are on offer, weighted.
        let both = |a: &[(Species, f32)], b: &[(Species, f32)]| a.iter().map(|x| (x.0, x.1 * (1.0 - t))).chain(b.iter().map(|x| (x.0, x.1 * t))).collect(); r.trees = both(&self.trees, &o.trees); r.walls = self.walls.iter().map(|x| (x.0, x.1 * (1.0 - t))).chain(o.walls.iter().map(|x| (x.0, x.1 * t))).collect(); r
    }
}
pub fn pick<T: Copy>(v: &[(T, f32)], r: &mut Rng) -> T { let mut k = r.next() * v.iter().map(|x| x.1).sum::<f32>(); for (x, w) in v { k -= w; if k <= 0.0 { return *x; } } v[0].0 }

/// A district: a rectangle on the ground (min, max) and its profile. `blend` is the width of the soft border.
#[derive(Clone, Debug)]
pub struct Region { pub name: String, pub min: Vec2, pub max: Vec2, pub blend: f32, pub profile: Profile }
/// All districts. The first one is used where none applies.
#[derive(Resource, Clone, Debug)]
pub struct Regions(pub Vec<Region>);
impl Default for Regions { fn default() -> Self { Self(vec![Region { name: "Starter".into(), min: Vec2::splat(-1e4), max: Vec2::splat(1e4), blend: 12.0, profile: Profile::cozy() }]) } }
impl Regions {
    /// One region per block, taking its look from the mood of its district. "cozy" and "industrial" are tuned; the
    /// other moods borrow the cozy one until they get a profile of their own in `Profile::mood`.
    pub fn from_town(t: &catsim::town::Town) -> Self {
        let half = catsim::town::PITCH as f32 * 0.5; Self(t.blocks.iter().map(|b| { let d = &t.districts[b.district]; let c = Vec2::new(b.x as f32, b.z as f32); Region { name: d.name.clone(), min: c - half, max: c + half, blend: 14.0, profile: Profile::mood(&d.mood) } }).collect())
    }
    pub fn at(&self, p: Vec2) -> Profile {
        let mut out = self.0[0].profile.clone(); let mut sum = 0.0;
        for r in &self.0 { let d = (r.min - p).max(p - r.max); let w = 1.0 - smooth(-r.blend * 0.5, r.blend * 0.5, d.max_element()); if w <= 0.001 { continue; } sum += w; out = if sum == w { r.profile.clone() } else { out.mix(&r.profile, w / sum) }; }
        out
    }
}
/// The blended profile where the camera is.
#[derive(Resource, Clone, Debug)]
pub struct Look(pub Profile);
impl Default for Look { fn default() -> Self { Self(Profile::cozy()) } }
