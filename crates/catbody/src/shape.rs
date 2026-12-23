//! One baked adult, many cats: bone lengths and thickness follow age and build at run time.
use crate::anatomy::*;
use glam::{Mat3A, Vec3, Vec3A};

/// Proportions of one cat. Overall size is separate (`CatRig::scale`); `Shape::size` suggests one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// 0 a kitten of about four weeks, 0.5 a half-grown cat, 1 an adult.
    pub age: f32,
    /// -1 lean, 0 average, 1 heavy.
    pub build: f32,
}
impl Default for Shape { fn default() -> Self { Shape { age: 1.0, build: 0.0 } } }
impl Shape {
    pub fn kitten(age: f32) -> Self { Shape { age, build: 0.0 } }
    /// Body scale that goes with the age: a four-week kitten is about two fifths of an adult's length.
    pub fn size(&self) -> f32 { let a = self.age.clamp(0.0, 1.0); 0.40 + 0.60 * (1.0 - (1.0 - a).powf(1.5)) }
}
impl Shape {
    /// Eyeball radius relative to the adult's, on top of the larger skull.
    pub fn eye_scale(&self) -> f32 { 1.0 + 0.26 * (1.0 - self.age.clamp(0.0, 1.0)) }
    /// Blend offset for a rest-pose point of the head: a kitten has larger eyes and a shorter muzzle.
    /// Apply it to skin and teeth before skinning, once per change of age or in the vertex shader.
    /// It leaves everything behind the face alone, and an adult entirely.
    pub fn morph(&self, p: Vec3) -> Vec3 {
        let k = 1.0 - self.age.clamp(0.0, 1.0); if k <= 0.0 { return p; }
        let (l, r) = (eye_centre(1.0), eye_centre(-1.0));
        if p.distance((l + r) * 0.5) > EYE_R * 9.0 { return p; }
        let mut q = p;
        for e in [l, r] { let d = p - e; let w = (-(d.length() / (EYE_R * 1.9)).powi(4)).exp(); q += d * (self.eye_scale() - 1.0) * w; }
        // Ahead of the eyes the face is pressed back.
        let z = p.z - l.z - EYE_R * 0.8; let w = (1.0 - ((p - (l + r) * 0.5).length() / (EYE_R * 9.0)).powi(4)).max(0.0);
        if z > 0.0 { q.z -= z * 0.26 * k * w; }
        q
    }
}
fn mix(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }

/// The rest pose of one cat after its proportions are applied.
#[derive(Clone, Debug)]
pub struct Rest {
    pub head: Vec<Vec3>,
    /// Joint relative to the parent's joint.
    pub off: Vec<Vec3>,
    pub dir: Vec<Vec3>,
    pub len: Vec<f32>,
    /// Stretch of the baked skin around each bone.
    pub warp: Vec<Mat3A>,
    /// Leg length relative to the adult.
    pub leg: f32,
    /// Height of hips and withers (T4) when both pairs of legs stand on the ground.
    pub stand: [f32; 2],
    /// How round the belly is, metres of extra pouch.
    pub belly: f32,
}
impl Rest {
    pub fn new(s: Shape) -> Rest {
        let k = 1.0 - s.age.clamp(0.0, 1.0); // kitten-ness
        let b = s.build.clamp(-1.0, 1.0);
        let fat = b.max(0.0); let thin = (-b).max(0.0);
        let girth = 1.0 + fat * 0.26 - thin * 0.09;
        // (length, thickness) relative to the adult.
        let factor = |i: usize| -> (f32, f32) {
            match i {
                SACRUM => (mix(1.0, 0.98, k), mix(1.0, 0.98, k) * (1.0 + fat * 0.08)),
                _ if LUMBAR.contains(&i) => (mix(1.0, 0.80, k), mix(1.0, 1.08, k) * girth),
                _ if THORAX.contains(&i) => (mix(1.0, 0.84, k), mix(1.0, 1.0, k) * (1.0 + fat * 0.16 - thin * 0.06)),
                _ if NECK.contains(&i) => (mix(1.0, 0.80, k), mix(1.0, 1.06, k) * (1.0 + fat * 0.16 - thin * 0.05)),
                SKULL => { let f = mix(1.0, 1.58, k); (f, f) }
                MANDIBLE => { let f = mix(1.0, 1.50, k); (f, f) }
                30 | 31 => { let f = mix(1.0, 1.05, k); (f, f) }
                // A kitten's tail is a short cone: thick at the root, thin at the tip.
                _ if TAIL.contains(&i) => { let u = (i - TAIL.start) as f32 / 19.0; (mix(1.0, 0.70, k), mix(1.0, 1.02 - 0.45 * u, k)) }
                POUCH | 71 | 72 => (1.0, girth),
                _ => {
                    let j = (i - LIMB0[0]) % 9;
                    let l = [0.84, 0.68, 0.66, 0.72, 1.08, 0.70, 0.68, 0.72, 1.08][j];
                    let t = [0.95, 0.92, 1.02, 1.12, 1.14, 0.90, 0.98, 1.10, 1.14][j];
                    (mix(1.0, l, k), mix(1.0, t, k) * (1.0 + fat * 0.05 - thin * 0.05))
                }
            }
        };
        Rest::build(&BONES, factor, k * 0.011 + fat * 0.022)
    }
    /// The rest pose of any species: `factor` gives length and thickness of each bone.
    pub(crate) fn build(bones: &[Bone], factor: impl Fn(usize) -> (f32, f32), belly: f32) -> Rest {
        let n = BONE_COUNT;
        let mut r = Rest { head: vec![Vec3::ZERO; n], off: vec![Vec3::ZERO; n], dir: vec![Vec3::Z; n], len: vec![0.0; n], warp: vec![Mat3A::IDENTITY; n], leg: 1.0, stand: [0.0; 2], belly };
        for (i, b) in bones.iter().enumerate() {
            let v = b.tail - b.head; let d = v.normalize();
            let (l, g) = factor(i);
            let da = Vec3A::from(d);
            r.warp[i] = Mat3A::from_diagonal(Vec3::splat(g)) + Mat3A::from_cols(da * da.x, da * da.y, da * da.z) * (l - g);
            r.dir[i] = d; r.len[i] = v.length() * l;
            if let Some(p) = b.parent { r.off[i] = r.warp[p] * (b.head - bones[p].head); r.head[i] = r.head[p] + r.off[i]; } else { r.head[i] = b.head; }
        }
        // Stand it on its hind paws; the animator levels the forehand.
        let down = PAW_H - r.head[LIMB0[0] + 8].y;
        for h in &mut r.head { h.y += down; }
        let adult = bones[LIMB0[0] + 5].head.y - PAW_H;
        r.stand = [r.head[SACRUM].y, r.head[CHEST].y - (r.head[LIMB0[0] + 4].y - PAW_H)];
        r.leg = (r.head[LIMB0[0] + 5].y - PAW_H) / adult;
        r
    }
}
