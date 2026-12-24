//! What one cat sends to the GPU each frame. Mirrors `shaders/common.wesl`.
use crate::{Cat, Scar, coat::{Coat, Pattern}, mesh::Landmarks};
use bevy::{color::LinearRgba, math::{Affine3A, Mat3, Vec3, Vec3A}};
use bytemuck::{Pod, Zeroable};

pub const FLAG_RESET: u32 = 1;
pub const FLAG_SIM: u32 = 2;
pub const MAX_PLANES: usize = 4;
pub const MAX_CAPSULES: usize = 16;
pub const MAX_SCARS: usize = 6;

type V = [f32; 4];
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct CatGpu {
    pub root: [V; 3], pub origin: V, pub shift: V, pub wind: V,
    pub count: [u32; 4], pub mode: [u32; 4],
    pub fur: V, pub wet: [V; 2], pub fluff: [V; 2], pub trim: [V; 2], pub dense: [V; 2],
    pub body: V, pub face: V, pub eye: V, pub gaze: V, pub eyes: [V; 6],
    pub coat: [V; 8], pub planes: [V; MAX_PLANES], pub caps: [[V; 3]; MAX_CAPSULES], pub scars: [[V; 2]; MAX_SCARS],
}

pub fn rows(a: Affine3A) -> [V; 3] {
    let m = a.matrix3; let t = a.translation;
    [0, 1, 2].map(|r| [m.x_axis[r], m.y_axis[r], m.z_axis[r], t[r]])
}
fn v(p: Vec3, w: f32) -> V { p.extend(w).into() }
fn col(c: LinearRgba, w: f32) -> V { [c.red, c.green, c.blue, w] }

fn coat(c: &Coat, seed: u32) -> [V; 8] {
    let pattern = match c.pattern { Pattern::Solid => 0.0, Pattern::Mackerel => 1.0, Pattern::Blotched => 2.0, Pattern::Ticked => 3.0, Pattern::Saddle => 4.0, Pattern::Brindle => 5.0, Pattern::Patches => 6.0, Pattern::Sable => 7.0, Pattern::Fox => 8.0 };
    [col(c.base, pattern), col(c.stripe, c.tabby), col(c.band, c.white), col(c.alt, c.tortie as u32 as f32), col(c.nose, c.point as u32 as f32),
     col(c.pad, (seed as f32 * 0.618_034).fract()), col(c.iris, c.length), [0.43, 0.4, 0.355, 0.0]]
}

/// A capsule that rides on a bone of this cat: rest-pose ends and radii.
#[derive(Clone, Copy, Debug)]
pub struct BodyCapsule { pub bone: usize, pub a: Vec3, pub b: Vec3, pub ra: f32, pub rb: f32 }

/// Surroundings of one cat for one frame.
pub struct World { pub origin: Vec3, pub last: Option<Vec3>, pub dt: f32, pub wind: Vec3, pub gust: f32, pub time: f32, pub night: f32 }

/// Fills in everything but `count` and the flags, which belong to the level of detail. `scars` lie on the skin already.
pub fn pack(cat: &Cat, scars: &[Scar], lm: &Landmarks, own: &[BodyCapsule], w: &World, width: f32) -> CatGpu {
    let f = &cat.frame;
    let mut g = CatGpu::zeroed();
    let mut root = f.root; root.translation -= Vec3A::from(w.origin);
    let scale = f.root.matrix3.x_axis.length();
    g.root = rows(root);
    g.origin = v(w.origin, scale);
    g.shift = v(w.last.unwrap_or(w.origin) - w.origin, w.dt);
    g.wind = v(w.wind, w.time);
    g.mode = [0, ((w.dt * 60.0).round() as u32).clamp(1, 3), 0, 0];
    g.fur = [f.hackles.clamp(0.0, 1.0), w.gust, cat.girth, width];
    let six = |a: &[f32; 6]| [[a[0], a[1], a[2], a[3]], [a[4], a[5], 0.0, 0.0]];
    g.wet = six(&cat.wet.wet); g.wet[1][2] = if cat.body.is_dog() { 1.0 } else { f.claws }; g.fluff = six(&cat.wet.fluff); g.fluff[1][2..].copy_from_slice(&f.whiskers);
    g.trim = six(&cat.groom.length.map(|x| x.clamp(0.05, 2.5))); g.trim[1][2] = f.tongue; g.dense = six(&cat.groom.density.map(|x| x.clamp(0.0, 1.0)));
    g.body = [lm.back, lm.belly, lm.head.y, lm.head.z];
    g.face = v(lm.eye, lm.head_scale);
    g.eye = [f.lids[0], f.lids[1], f.pupil, w.night];
    g.gaze = [f.gaze.x, f.gaze.y, cat.tone, lm.eye_r];
    let skull = root * f.joints.get(lm.skull).copied().unwrap_or(Affine3A::IDENTITY);
    for (i, s) in [1.0f32, -1.0].into_iter().enumerate() {
        let m = |p: Vec3| Vec3::new(p.x * s, p.y, p.z);
        let z = m(lm.eye_axis); let x = Vec3::Y.cross(z).normalize();
        let e = Affine3A::from_mat3_translation(Mat3::from_cols(x, z.cross(x), z) * lm.eye_r * cat.body.eye_scale(), m(lm.eye));
        g.eyes[i * 3..i * 3 + 3].copy_from_slice(&rows(skull * e));
    }
    g.coat = coat(&cat.coat, cat.seed); let kit = 1.0 - cat.body.age().clamp(0.0, 1.0); g.coat[7][3] = kit;
    // Kittens are born with blue eyes and get their own colour at about two months.
    let blue = ((kit - 0.55) / 0.35).clamp(0.0, 1.0); for (c, b) in g.coat[6][..3].iter_mut().zip([0.16, 0.27, 0.4]) { *c += (b - *c) * blue * 0.85; }
    g.dense[1][2] = cat.body.is_dog() as u32 as f32; g.dense[1][3] = cat.coat.wire;
    for (o, p) in g.planes.iter_mut().zip(&cat.near.planes) { *o = v(p.normal, p.d + p.normal.dot(w.origin)); g.mode[2] += 1; }
    let mut n = 0;
    for c in cat.near.capsules.iter().take(MAX_CAPSULES - own.len().min(MAX_CAPSULES)) {
        g.caps[n] = [v(c.a - w.origin, c.ra), v(c.b - w.origin, c.rb), v(c.vel, c.soft.clamp(0.0, 1.0))]; n += 1;
    }
    for c in own.iter().take(MAX_CAPSULES) {
        let m = root * f.joints.get(c.bone).copied().unwrap_or(Affine3A::IDENTITY);
        g.caps[n] = [v(m.transform_point3(c.a), c.ra * scale), v(m.transform_point3(c.b), c.rb * scale), v(Vec3::ZERO, -1.0)]; n += 1;
    }
    g.mode[3] = n as u32;
    for (o, s) in g.scars.iter_mut().zip(scars) { *o = [v(s.pos, s.len * 0.5), v(s.dir.normalize_or(Vec3::Y), s.width * 0.5)]; }
    g
}

/// Joint matrices as rows, then muscles, padded to `joints` and `muscles`.
pub fn pose(cat: &Cat, joints: usize, muscles: usize) -> Vec<V> {
    let mut o = Vec::with_capacity(joints * 3 + muscles.div_ceil(4));
    for j in 0..joints { o.extend(rows(cat.frame.joints.get(j).copied().unwrap_or(Affine3A::IDENTITY))); }
    let m = &cat.frame.muscles;
    o.extend((0..muscles.div_ceil(4)).map(|i| [0, 1, 2, 3].map(|k| m.get(i * 4 + k).copied().unwrap_or(0.0))));
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Capsule, Plane};
    use bevy::math::Vec4;
    #[test]
    fn layout_matches_the_shader() {
        // Vec4 count of `Cat` in common.wesl.
        assert_eq!(size_of::<CatGpu>() / 16, 3 + 3 + 2 + 1 + 8 + 4 + 6 + 8 + 4 + 48 + 12);
    }
    #[test]
    fn everything_is_relative_to_the_origin() {
        let m = crate::mesh::CatMesh::from_bin(crate::CAT_BIN).unwrap(); let lm = crate::landmarks(&m);
        let at = Vec3::new(300.0, 5.0, -200.0);
        let mut c = Cat::default();
        c.frame.root = Affine3A::from_scale_rotation_translation(Vec3::splat(1.2), Default::default(), at);
        c.near.planes.push(Plane::ground(5.0));
        c.near.capsules.push(Capsule { a: at, b: at + Vec3::Y, ra: 0.1, rb: 0.1, ..Default::default() });
        c.scars.push(Scar { pos: Vec3::Y * 0.2, dir: Vec3::Z, len: 0.03, width: 0.003 });
        let own = crate::body_capsules(&m, &lm);
        let g = pack(&c, &c.scars, &lm, &own, &World { origin: at, last: None, dt: 1.0 / 60.0, wind: Vec3::ZERO, gust: 0.0, time: 0.0, night: 0.0 }, 1.0);
        assert!(g.root.iter().all(|r| r[3] == 0.0) && (g.origin[3] - 1.2).abs() < 1e-5);
        assert!(g.planes[0][3].abs() < 1e-4, "a cat standing on the ground is at height 0");
        assert_eq!(g.caps[0][0], [0.0, 0.0, 0.0, 0.1]);
        assert_eq!(g.mode[3] as usize, (own.len() + 1).min(MAX_CAPSULES));
        // The left eye is on +X, looks forward and has the right size.
        assert!(g.eyes[0][3] > 0.0 && g.eyes[3][3] < 0.0 && g.eyes[2][2] > 0.0);
        assert!((Vec4::from(g.eyes[0]).truncate().length() - lm.eye_r * 1.2).abs() < 0.2 * lm.eye_r);
    }
}
