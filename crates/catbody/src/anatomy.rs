//! Feline skeleton in its rest (standing) pose. Metres, +Z forward, +Y up, +X the cat's left.
//!
//! C7 T13 L7 S3 (fused) Cd20: every presacral and tail vertebra is a real bone in the rig.
//! docs/ANATOMY.md says what is measured and what is estimated.
use glam::{Vec3, vec3};
use std::sync::LazyLock;

#[derive(Clone, Debug)]
pub struct Bone {
    pub name: String,
    pub parent: Option<usize>,
    /// Proximal end (the joint) and distal end in the rest pose.
    pub head: Vec3,
    pub tail: Vec3,
}

// Bone indices. Vertebrae run from tail to head: L7..L1, T13..T1, C7..C1.
pub const SACRUM: usize = 0;
pub const LUMBAR: std::ops::Range<usize> = 1..8;
pub const THORAX: std::ops::Range<usize> = 8..21;
pub const NECK: std::ops::Range<usize> = 21..28;
/// T4: carries the shoulder blades.
pub const CHEST: usize = 17;
pub const SKULL: usize = 28;
pub const MANDIBLE: usize = 29;
pub const EARS: [usize; 2] = [30, 31];
pub const TAIL: std::ops::Range<usize> = 32..52;
pub const CAUDAL: usize = 20;
/// First limb bone, per side: scapula humerus radius carpus manus femur tibia tarsus pes.
pub const LIMB0: [usize; 2] = [52, 61];
/// Loose skin with its own spring: belly pouch, left flank, right flank.
pub const POUCH: usize = 70;
pub const FLANKS: [usize; 2] = [71, 72];
/// Real bones, without the soft-tissue handles.
pub const HARD_BONES: usize = 70;
pub const BONE_COUNT: usize = 73;

/// The atlanto-occipital joint is the origin of head-local millimetres.
pub const HEAD_SCALE: f32 = 1.20;
/// The jaw is modelled open by this angle so that the mouth can be meshed.
pub const JAW_REST_OPEN: f32 = 0.26;
const EYE_RAW: f32 = 0.0104;
pub const EYE_R: f32 = EYE_RAW * HEAD_SCALE;
/// Height of the metacarpo- and metatarsophalangeal joints over the ground.
pub const PAW_H: f32 = 0.010;

fn curve(p: &[Vec3], samples: usize) -> Vec<Vec3> {
    let n = p.len() - 1;
    (0..=samples).map(|i| {
        let t = i as f32 / samples as f32 * n as f32;
        let k = (t as usize).min(n - 1);
        let f = t - k as f32;
        let (a, b, d, e) = (p[k.saturating_sub(1)], p[k], p[k + 1], p[(k + 2).min(n)]);
        0.5 * (2.0 * b + (d - a) * f + (2.0 * a - 5.0 * b + 4.0 * d - e) * f * f + (3.0 * b - a - 3.0 * d + e) * f * f * f)
    }).collect()
}
/// Splits a curve into consecutive segments whose lengths follow `w`.
fn divide(p: &[Vec3], w: &[f32]) -> Vec<Vec3> {
    let c = curve(p, 400);
    let mut acc = vec![0.0f32];
    for i in 1..c.len() { acc.push(acc[i - 1] + c[i].distance(c[i - 1])); }
    let (total, sum) = (*acc.last().unwrap(), w.iter().sum::<f32>());
    let (mut out, mut run) = (vec![c[0]], 0.0);
    for w in w {
        run += w / sum * total;
        let mut i = 1;
        while i < acc.len() - 1 && acc[i] < run { i += 1; }
        out.push(c[i - 1].lerp(c[i], ((run - acc[i - 1]) / (acc[i] - acc[i - 1]).max(1e-9)).min(1.0)));
    }
    out
}

/// Joint positions of one species, from which `lay` builds the skeleton. Every species here has the
/// same bones under the same numbers, so one animator moves them all.
pub(crate) struct Joints<'a> {
    /// Lumbosacral joint to the atlas, through points on the way; tail root to tip.
    pub spine: &'a [Vec3], pub tail: &'a [Vec3],
    pub fore: [Vec3; 6], pub hind: [Vec3; 5],
    /// Head-local points to body space, given the atlanto-occipital joint.
    pub head: &'a dyn Fn(Vec3, f32, f32, f32) -> Vec3,
    /// Tip of the skull, both ends of the jaw, both ends of the left ear.
    pub skull: [f32; 3], pub jaw: [[f32; 3]; 2], pub ear: [[f32; 3]; 2],
    pub pouch: [Vec3; 2], pub soft: [Vec3; 2], pub soft_on: usize, pub soft_name: &'a str,
}
pub(crate) fn lay(j: &Joints) -> Vec<Bone> {
    let mut b: Vec<Bone> = Vec::new();
    let mut add = |name: String, parent: Option<usize>, head: Vec3, tail: Vec3| { b.push(Bone { name, parent, head, tail }); b.len() - 1 };
    // The pelvis is the root. The presacral column runs forward from the lumbosacral joint.
    let mut prev = add("sacrum".into(), None, j.spine[0], j.tail[0]);
    let len = [15.0, 19.0, 19.0, 18.5, 17.5, 16.5, 15.5, 14.5, 13.5, 12.0, 10.5, 10.0, 9.5, 9.5, 9.5, 9.5, 9.5, 9.5, 9.5, 10.0, 9.5, 10.0, 11.0, 11.5, 12.0, 17.0, 8.0];
    let col = divide(j.spine, &len);
    let names = (1..=7).rev().map(|i| format!("L{i}")).chain((1..=13).rev().map(|i| format!("T{i}"))).chain((1..=7).rev().map(|i| format!("C{i}")));
    for (i, n) in names.enumerate() { prev = add(n, Some(prev), col[i], col[i + 1]); }
    let h = |[x, y, z]: [f32; 3]| (j.head)(col[27], x, y, z);
    add("skull".into(), Some(prev), h([0.0; 3]), h(j.skull));
    add("mandible".into(), Some(SKULL), h(j.jaw[0]), h(j.jaw[1]));
    for (s, n) in SIDES { let e = j.ear.map(|[x, y, z]| h([s * x, y, z])); add(format!("ear{n}"), Some(SKULL), e[0], e[1]); }
    let cd: Vec<f32> = (0..CAUDAL).map(|i| { let f = i as f32; if i < 4 { 9.0 + f * 1.5 } else if i < 9 { 15.0 } else { 15.0 - (f - 9.0) * 0.45 } }).collect();
    let tp = divide(j.tail, &cd);
    prev = SACRUM;
    for i in 0..CAUDAL { prev = add(format!("Cd{}", i + 1), Some(prev), tp[i], tp[i + 1]); }
    for (s, n) in SIDES {
        // The shoulder blade has no joint with the trunk: it hangs in muscle, so it both turns and slides.
        for (names, at, root) in [(&["scapula", "humerus", "radius", "carpus", "manus"][..], &j.fore[..], CHEST), (&["femur", "tibia", "tarsus", "pes"][..], &j.hind[..], SACRUM)] {
            prev = root;
            for (name, w) in names.iter().zip(at.windows(2)) { let m = vec3(s, 1.0, 1.0); prev = add(format!("{name}{n}"), Some(prev), w[0] * m, w[1] * m); }
        }
    }
    add("pouch".into(), Some(4), j.pouch[0], j.pouch[1]);
    for (s, n) in SIDES { let m = vec3(s, 1.0, 1.0); add(format!("{}{n}", j.soft_name), Some(j.soft_on), j.soft[0] * m, j.soft[1] * m); }
    assert_eq!(b.len(), BONE_COUNT);
    b
}
/// The cat.
pub static BONES: LazyLock<Vec<Bone>> = LazyLock::new(|| {
    let v = |y, z| vec3(0.0, y, z);
    lay(&Joints {
        spine: &[v(0.241, -0.118), v(0.2485, -0.06), v(0.2475, 0.0), v(0.238, 0.06), v(0.226, 0.105), v(0.219, 0.130), v(0.231, 0.147), v(0.251, 0.161), v(0.266, 0.171)],
        tail: &[v(0.230, -0.156), v(0.222, -0.2), v(0.213, -0.28), v(0.208, -0.36), v(0.202, -0.435)],
        fore: [vec3(0.0195, 0.246, 0.090), vec3(0.04, 0.207, 0.134), vec3(0.041, 0.14, 0.069), vec3(0.034, 0.043, 0.079), vec3(0.034, 0.01, 0.094), vec3(0.034, 0.006, 0.116)],
        hind: [vec3(0.029, 0.216, -0.143), vec3(0.043, 0.1322, -0.0884), vec3(0.035, 0.067, -0.172), vec3(0.034, 0.01, -0.15), vec3(0.034, 0.006, -0.126)],
        head: &head_mm_at, skull: [0.0, 3.0, 82.0], jaw: [[0.0, -7.0, 20.0], [0.0, -16.0, 70.0]], ear: [[21.0, 25.0, 16.0], [32.0, 62.0, 16.0]],
        pouch: [v(0.152, -0.055), v(0.135, -0.055)], soft: [vec3(0.035, 0.185, -0.045), vec3(0.05, 0.18, -0.045)], soft_on: 4, soft_name: "flank",
    })
});

pub const SIDES: [(f32, char); 2] = [(1.0, 'L'), (-1.0, 'R')];
pub fn bone(name: &str) -> usize { BONES.iter().position(|b| b.name == name).unwrap_or_else(|| panic!("no bone {name}")) }

/// Cats have very short faces.
pub fn shorten(z: f32) -> f32 { if z > 45.0 { 45.0 + (z - 45.0) * 0.8 } else { z } }
fn head_mm_at(o: Vec3, x: f32, y: f32, z: f32) -> Vec3 { o + vec3(x, y, shorten(z)) * (HEAD_SCALE / 1000.0) }
pub fn head_origin() -> Vec3 { BONES[SKULL].head }
/// Head-local millimetres before `HEAD_SCALE`, for the sculpting tools.
pub fn raw_head(x: f32, y: f32, z: f32) -> Vec3 { head_origin() + vec3(x, y, shorten(z)) / 1000.0 }
pub fn head_mm(x: f32, y: f32, z: f32) -> Vec3 { head_mm_at(head_origin(), x, y, z) }
pub fn raw_eye(s: f32) -> Vec3 { raw_head(s * 16.4, 8.4, 43.5) }
/// Centre of the eyeball in the rest pose; `s` is +1 left, -1 right. It moves with the skull bone.
pub fn eye_centre(s: f32) -> Vec3 { head_origin() + (raw_eye(s) - head_origin()) * HEAD_SCALE }
/// Orbital axis: forward with a slight outward splay.
pub fn eye_axis(s: f32) -> Vec3 { vec3(s * 0.27, 0.1, 1.0).normalize() }
