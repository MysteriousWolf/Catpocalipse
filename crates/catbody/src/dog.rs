//! The dog: its own skeleton, muscles, proportions and signals, on the same bone numbers as the cat.
//!
//! Lengths are "body metres" like the cat's: the withers of a medium dog stand at 0.285 here and
//! at half a metre in the world, through `DogShape::size` and `CatRig::scale`.
use crate::anatomy::*;
use crate::math::turn;
use crate::muscles::{MUSCLES, Muscle};
use crate::plan::{Face, Habits, Kind, Plan};
use crate::shape::Rest;
use glam::{Vec3, vec3};

/// The dog's jaw is modelled open by this angle.
pub const JAW_OPEN: f32 = 0.20;
pub const EYE_R: f32 = 0.0070;
/// The two loose bones that are flanks in the cat are the dog's upper lips.
pub const LIPS: [usize; 2] = FLANKS;

fn at(o: Vec3, x: f32, y: f32, z: f32) -> Vec3 { o + vec3(x, y, z) / 1000.0 }
/// Head-local millimetres to body space, from the joint of skull and neck.
pub fn head_mm(x: f32, y: f32, z: f32) -> Vec3 { at(crate::plan::DOG.bones[SKULL].head, x, y, z) }

fn bones() -> Vec<Bone> {
    let v = |y, z| vec3(0.0, y, z);
    lay(&Joints {
        // Level, stiff back; the neck leaves it steeply and is long and strong.
        spine: &[v(0.252, -0.105), v(0.2560, -0.05), v(0.2550, 0.0), v(0.2500, 0.045), v(0.2435, 0.085), v(0.2420, 0.110), v(0.257, 0.132), v(0.278, 0.149), v(0.298, 0.163), v(0.308, 0.170)],
        tail: &[v(0.243, -0.143), v(0.236, -0.180), v(0.216, -0.235), v(0.190, -0.285), v(0.164, -0.328)],
        // Upright limbs: long blade, elbow at the level of the breastbone, short straight pasterns.
        fore: [vec3(0.0200, 0.270, 0.068), vec3(0.040, 0.201, 0.121), vec3(0.040, 0.139, 0.070), vec3(0.036, 0.050, 0.079), vec3(0.036, 0.010, 0.092), vec3(0.036, 0.006, 0.115)],
        hind: [vec3(0.030, 0.226, -0.128), vec3(0.044, 0.146, -0.081), vec3(0.037, 0.074, -0.154), vec3(0.036, 0.010, -0.146), vec3(0.036, 0.006, -0.123)],
        head: &at, skull: [0.0, 8.0, 106.0], jaw: [[0.0, -6.0, 22.0], [0.0, -22.0, 90.0]],
        // Modelled standing out sideways, half way between pricked and hanging.
        ear: [[21.0, 25.0, 13.0], [54.0, 40.0, 9.0]],
        pouch: [v(0.172, -0.055), v(0.155, -0.055)], soft: [vec3(0.010, 0.312, 0.248), vec3(0.012, 0.304, 0.252)], soft_on: SKULL, soft_name: "lip",
    })
}
/// The same muscles arise and insert at the same places on homologous bones; only their bulk and
/// the shape of the bones differ. Attachments on the trunk are given for the dog itself.
fn muscles(b: &[Bone]) -> Vec<Muscle> {
    let carry = |i: usize, p: Vec3| {
        let (c, d) = (&BONES[i], &b[i]); let (vc, vd) = (c.tail - c.head, d.tail - d.head);
        let t = (p - c.head).dot(vc) / vc.length_squared();
        d.head + vd * t + turn(vc, vd) * (p - c.head - vc * t)
    };
    MUSCLES.iter().map(|m| {
        let s = if m.name.ends_with('L') { 1.0 } else { -1.0 }; let v = |x: f32, y: f32, z: f32| Some(vec3(s * x, y, z));
        let kind = &m.name[..m.name.len() - 2];
        // Origin on the trunk where there is one, and bulk relative to the cat's.
        let (trunk, bulk) = match kind {
            "pectoralis" => (v(0.009, 0.160, 0.088), 1.05), "latissimus dorsi" => (v(0.021, 0.243, -0.005), 1.0),
            "trapezius" => (v(0.010, 0.262, 0.125), 1.05), "brachiocephalicus" => (v(0.018, 0.292, 0.162), 1.05),
            "gluteus medius" => (v(0.0185, 0.2550, -0.104), 0.95), "biceps femoris" => (v(0.020, 0.2300, -0.151), 0.98),
            "semitendinosus" => (v(0.0165, 0.2270, -0.156), 0.98), "semimembranosus" => (v(0.0125, 0.2200, -0.146), 0.95),
            "sartorius" => (v(0.021, 0.2480, -0.094), 0.95),
            "triceps longus" => (None, 1.08), "gastrocnemius" => (None, 0.88), "tibialis cranialis" => (None, 0.85),
            "carpal extensors" | "carpal flexors" => (None, 0.86), _ => (None, 1.0),
        };
        let (o, i) = (trunk.unwrap_or_else(|| carry(m.origin.0, m.origin.1)), carry(m.insertion.0, m.insertion.1));
        Muscle { origin: (m.origin.0, o), insertion: (m.insertion.0, i), r: m.r * bulk, rest_len: o.distance(i), ..m.clone() }
    }).collect()
}
pub(crate) fn plan() -> Plan {
    let bones = bones(); let o = bones[SKULL].head; let muscles = muscles(&bones);
    Plan {
        kind: Kind::Dog, bones, muscles,
        face: Face { eye: [1.0, -1.0].map(|s| at(o, s * 16.8, 17.0, 49.5)), eye_axis: [1.0, -1.0].map(|s: f32| vec3(s * 0.50, 0.10, 1.0).normalize()), eye_r: EYE_R, jaw_open: JAW_OPEN, lip: vec3(0.0, -0.0085, 0.0880), mouth: vec3(0.004, -0.026, 0.104) },
        habits: Habits { flex: 0.5, bend: 0.62, fore_z: -0.030, hind_z: -0.020, lie: [0.112, 0.112], sleep: [0.110, 0.108], sit: 0.095, stride: 0.93, neck: 0.10, sphinx: true, curl_up: 0.0 },
    }
}

/// Proportions of one dog. All of them can be mixed; the named dogs are starting points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DogShape {
    /// 0 a small puppy, 0.5 half grown, 1 an adult.
    pub age: f32,
    /// -1 lean, 0 average, 1 heavy and muscular.
    pub build: f32,
    /// Length of the legs: -1 short, 0 average, 1 tall.
    pub leg: f32,
    /// Length of the muzzle: -1 short, 1 long.
    pub muzzle: f32,
    /// Width of the head, 0 average, 1 broad and blocky, -1 narrow. From there to -2 only the muzzle gets finer, and
    /// the skull behind it wide again: the wedge of a fox.
    pub skull: f32,
    /// Carriage of the ears at rest: 0 hanging, 0.5 half raised, 1 pricked, 1.2 bolt upright.
    pub ears: f32,
    /// Size of the ears: -1 small, 1 large, 2 a fox's.
    pub ear_size: f32,
    /// Length of the tail: 0.25 a bob, 1 reaches the hock.
    pub tail: f32,
    /// 0 carried in a gentle sabre curve, 1 curled over the back, -1 low and straight out behind like a fox's brush.
    pub curl: f32,
    /// Height at the withers relative to a medium dog of half a metre.
    pub height: f32,
}
impl Default for DogShape { fn default() -> Self { DogShape::mongrel() } }
impl DogShape {
    /// Knee-high, wiry, all attention.
    pub fn terrier() -> Self { DogShape { age: 1.0, build: 0.10, leg: -0.75, muzzle: -0.10, skull: -0.1, ears: 0.62, ear_size: -0.30, tail: 0.48, curl: 0.62, height: 0.62 } }
    /// The street dog: medium in everything, with a tail over its back.
    pub fn mongrel() -> Self { DogShape { age: 1.0, build: -0.10, leg: 0.10, muzzle: 0.15, skull: 0.0, ears: 0.92, ear_size: 0.10, tail: 1.0, curl: 0.75, height: 1.0 } }
    /// The one behind the fence.
    pub fn guard() -> Self { DogShape { age: 1.0, build: 0.75, leg: 0.05, muzzle: -0.35, skull: 0.9, ears: 0.05, ear_size: 0.0, tail: 0.95, curl: 0.05, height: 1.30 } }
    /// Not a dog: a red fox, on the dog's skeleton, which differs from its own only in proportions. Light, on long thin
    /// legs, with a fine wedge of a head and big ears. Animate it like a dog; `Act::Meow` is its short bark, and
    /// the scene `mousing` in `demo::dogs` shows the pounce. The skin has no colours: bib, stockings and tail tip belong to the coat, which finds
    /// them by the bones `radius`/`carpus`/`manus`/`tarsus`/`pes` (black), throat to breastbone (white) and the last fifth of
    /// the tail (white). Slit pupils, like a cat's.
    pub fn fox() -> Self { DogShape { age: 1.0, build: -0.9, leg: 0.12, muzzle: 0.0, skull: -1.9, ears: 1.15, ear_size: 1.8, tail: 1.1, curl: -1.0, height: 0.76 } }
    /// True for shapes with the head of a fox.
    pub fn is_fox(&self) -> bool { self.skull < -1.2 }
    /// A different dog for each seed: one of the three kinds, varied.
    pub fn from_seed(seed: u32) -> Self {
        let mut r = crate::math::Rng(seed.wrapping_mul(2654435761) | 1); r.f(); r.f();
        let mut v = |a: f32, by: f32, lo: f32| (a + (r.f() - 0.5) * 2.0 * by).clamp(lo, 1.0);
        let d = [Self::mongrel(), Self::terrier(), Self::guard()][seed as usize % 3];
        DogShape { build: v(d.build, 0.25, -1.0), leg: v(d.leg, 0.2, -1.0), muzzle: v(d.muzzle, 0.25, -1.0), skull: v(d.skull, 0.2, -0.5), ears: v(d.ears, 0.25, 0.0), ear_size: v(d.ear_size, 0.3, -1.0), tail: v(d.tail, 0.12, 0.25), curl: v(d.curl, 0.25, 0.0), ..d }
    }
    /// What `CatRig::scale` has to be for this height and age. Multiply it with a size of your own.
    pub fn size(&self) -> f32 { let a = self.age.clamp(0.0, 1.0); MEDIUM * self.height * (0.38 + 0.62 * (1.0 - (1.0 - a).powf(1.5))) / (1.0 + 0.15 * self.leg) }
    pub fn eye_scale(&self) -> f32 { 1.0 + 0.22 * (1.0 - self.age.clamp(0.0, 1.0)) + 0.06 * (1.0 - self.height).clamp(-0.5, 1.0) }
    /// Moves a rest-pose point of skin, teeth or tongue: a longer, shorter, deeper or finer muzzle. Apply before
    /// skinning, once per dog or in the vertex shader. It leaves everything behind the eyes alone.
    pub fn morph(&self, p: Vec3) -> Vec3 {
        let k = 0.24 * self.muzzle.clamp(-1.0, 1.0) - 0.30 * (1.0 - self.age.clamp(0.0, 1.0));
        let z = p.z - crate::plan::DOG.face.eye[0].z - 0.004;
        if z > 0.0 && p.y > 0.25 { let e = z / (z + 0.008); let b = e * (0.16 * self.skull.clamp(-2.0, 1.0) - 0.25 * k); let y = crate::plan::DOG.face.eye[0].y - 0.012; vec3(p.x * (1.0 + b), y + (p.y - y) * (1.0 + b), p.z + z * k * e) } else { p }
    }
    pub(crate) fn rest(&self) -> Rest {
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let k = 1.0 - self.age.clamp(0.0, 1.0); let b = self.build.clamp(-1.0, 1.0); let (fat, thin) = (b.max(0.0), (-b).max(0.0));
        let thin_leg = thin * 0.06 + (thin - 0.5).max(0.0) * 0.34;
        let (leg, wide, small) = (self.leg.clamp(-1.0, 1.0), if self.skull < -1.0 { -2.0 - self.skull.max(-2.0) } else { self.skull.min(1.0) }, (1.0 - self.height).clamp(-0.4, 0.5));
        let bones = &crate::plan::DOG.bones;
        let head = 1.06 * (1.0 + 0.34 * small + 0.07 * wide.max(0.0)) * mix(1.0, 1.42, k);
        let factor = |i: usize| -> (f32, f32) {
            match i {
                SACRUM => (1.0, 1.0 + fat * 0.08 - thin * 0.03),
                _ if LUMBAR.contains(&i) => (mix(1.0, 0.84, k), mix(1.0, 1.10, k) * (1.0 + fat * 0.14 - thin * 0.10)),
                _ if THORAX.contains(&i) => (mix(1.0, 0.86, k), 1.0 + fat * 0.17 - thin * 0.05),
                _ if NECK.contains(&i) => (mix(1.0, 0.78, k) * (1.0 - fat * 0.05), mix(1.0, 1.05, k) * (1.0 + fat * 0.32 - thin * 0.10)),
                SKULL | MANDIBLE => (head * (1.0 - 0.02 * wide), head * (1.0 + 0.15 * wide)),
                30 | 31 => { let e = 1.0 + 0.34 * self.ear_size.clamp(-1.0, 2.0); (e, if e > 1.0 { e } else { e * 0.5 + 0.5 }) }
                _ if TAIL.contains(&i) => { let u = (i - TAIL.start) as f32 / 19.0; (self.tail.clamp(0.2, 1.1) * mix(1.0, 0.75, k), (1.0 + fat * 0.12) * mix(1.0, 1.0 - 0.35 * u, k)) }
                POUCH | 71 | 72 => (1.0, 1.0),
                _ => {
                    let j = (i - LIMB0[0]) % 9;
                    let long = [0.25, 0.55, 1.0, 0.7, 0.0, 0.6, 1.0, 0.8, 0.0][j]; let young = [0.86, 0.76, 0.70, 0.74, 1.06, 0.78, 0.72, 0.74, 1.06][j];
                    let t = [0.96, 0.98, 1.10, 1.18, 1.22, 0.94, 1.02, 1.14, 1.22][j];
                    ((1.0 + 0.32 * leg * long) * mix(1.0, young, k), mix(1.0, t, k) * (1.0 + fat * if j == 0 || j == 5 { 0.14 } else { 0.28 } - if j == 0 || j == 5 { thin * 0.06 } else { thin_leg }) * if matches!(j, 4 | 8) { 1.0 + 0.06 * small } else { 1.0 })
                }
            }
        };
        let mut r = Rest::build(bones, factor, k * 0.008 + fat * 0.004);
        // The lips are part of the head and grow with it.
        for b in LIPS { r.warp[b] = r.warp[SKULL]; }
        r
    }
}
/// Body scale of a dog that stands half a metre at the withers.
const MEDIUM: f32 = 1.74;

/// What a dog says with its body: levels from 0 to 1, on top of `CatPose`. Set `CatRig::dog` and
/// leave it; the animator eases in and out, and all of them mix. Feelings in `CatPose` already do
/// part of this: joy wags, fear cowers, anger growls. `Act::Meow` is its voice, a bark.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DogSigns {
    /// Wags. Low levels are a slow swing of the tail, high ones move the whole rump.
    pub wag: f32,
    /// -1 the tail swings more to its left (it would rather withdraw), 1 more to its right (glad to see you).
    pub wag_side: f32,
    /// Play bow: elbows on the ground, rump up.
    pub bow: f32,
    /// Nose to the ground, reading.
    pub sniff: f32,
    /// Stiff, low head, lips up, teeth bare. The lips tremble.
    pub growl: f32,
    /// Whines: small lifts of the head, ears back, shifting feet.
    pub whine: f32,
    /// Makes itself small: crouched, back round, tail under the belly, ears flat, looking away.
    pub cower: f32,
    /// Mouth open, tongue out, quick breath.
    pub pant: f32,
    /// Waits below something it cannot climb: head up at `look`, treading, ready.
    pub wait: f32,
    /// Stands up on its hind legs with the forepaws against a wall about `0.26 * scale` metres ahead of `pos`.
    pub rear: f32,
    /// Shakes water off, from the head to the tail. About a second and a half does it.
    pub shake: f32,
}
