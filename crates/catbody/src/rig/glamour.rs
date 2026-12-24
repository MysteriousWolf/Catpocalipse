//! Solver for the held poses of `crate::glamour`. A pose is a short list of numbers: where hips and paws are, how the
//! back bends, where the head points. Between two poses the numbers are blended and the limbs solved again, so paws
//! travel instead of cutting through the body. The usual animator keeps running underneath and takes over again.
use super::*;
use crate::glamour::{Glam, GlamPose, Spot};

/// One pose, unmirrored, in the body frame. Paws are given from their shoulder or hip joint, in units of the
/// cat's adult limb, so that short and long legs both fit; heights are over the surface.
#[derive(Clone, Copy, Debug)]
struct Spec([Vec3; N]);
const N: usize = 28;
/// Middle of the trunk (x, z) and height of the lumbosacral joint, which counts when `FLAGS.x` is 0; pelvis, loin and chest as pitch (nose down), yaw (left), roll (left side up).
const HIP: usize = 0; const PELVIS: usize = 1; const LOIN: usize = 2; const RIBS: usize = 3;
/// Per limb: paw, direction from the paw joint up to wrist or ankle, where elbow or knee points, paw pitch, yaw and roll.
const PAW: usize = 4; const HEEL: usize = 8; const POLE: usize = 12; const TOE: usize = 16;
/// Pitch, yaw, roll of the head when nothing is looked at; how much of the way to `look` it turns, chin (+ down), lift of the neck.
const HEAD: usize = 20; const NECKS: usize = 21;
/// Pitch and yaw of the tail root, and per joint further along; swing of the tip.
const ROOT: usize = 22; const CURL: usize = 23;
/// Lids as a share of open: left, right; tongue.
const FACE: usize = 24;
/// 1 if the trunk lies on the surface; share of the chest in finding the lowest point; jaw.
const FLAGS: usize = 25;
/// Turn of the ears against the head, back; widest turn of the head from the chest, radians.
const EARS_: usize = 26;
/// How far the left forepaw is at the mouth instead.
const LICK: usize = 27;

impl Spec {
    fn lerp(&self, o: &Spec, t: f32) -> Spec { let mut r = *self; for (a, b) in r.0.iter_mut().zip(o.0) { *a = a.lerp(b, t); } r }
    fn set(&mut self, i: usize, x: f32, y: f32, z: f32) -> &mut Self { self.0[i] = vec3(x, y, z); self }
    fn paw(&mut self, i: usize, at: [f32; 3], heel: [f32; 3], pole: [f32; 3], toe: [f32; 3]) -> &mut Self {
        for (k, v) in [(PAW, at), (HEEL, heel), (POLE, pole), (TOE, toe)] { self.0[k + i] = Vec3::from(v); } self
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct State {
    /// How much of the pose shows, 0..1, and what it was asked to be.
    w: f32, now: Option<Glam>, span: f32,
    from: Option<Spec>, cur: Option<Spec>, t: f32,
    /// Seconds in the present pose, for those that move.
    clock: f32,
    /// Joints as the usual animator left them.
    base: Option<(Vec<Vec3>, Vec<Quat>)>,
    /// The same for lids, tongue and pupil; and the eyes of the pose.
    face: Option<([f32; 2], f32, f32)>, eyes: Vec2,
    /// Head turning with weight, and ears that lag behind it.
    aim: [Spring; 2], lag: Spring, wink: f32, side: f32,
    /// Every joint against its parent, a step ago.
    last: Vec<Quat>,
}

/// Lengths that differ between species and breeds.
struct Body { dog: bool, fore: f32, hind: f32, stand: f32 }

/// A cycle of `Shampoo`: position of the head from its right (-1) to its left (1), and how far the eyes are shut.
fn shampoo(t: f32) -> (f32, f32) {
    let u = t.rem_euclid(9.0);
    let x = if u < 1.0 { -1.0 } else if u < 4.6 { mix(-1.0, 1.0, smooth((u - 1.0) / 3.6)) } else if u < 7.2 { 1.0 } else { mix(1.0, -1.0, smooth((u - 7.2) / 1.8)) };
    (x, bell((u - 1.0) / 3.2) * 0.75)
}
/// A cycle of `CaughtWashing`: 1 while licking, 0 while staring, and the phase of the tongue.
fn washing(t: f32) -> (f32, f32) { let u = t.rem_euclid(8.5); (smooth(u / 0.5) * (1.0 - smooth((u - 3.4) / 0.22)), u * 1.5) }

fn spec(g: &Glam, b: &Body, t: f32) -> Spec {
    let mut s = Spec([Vec3::ZERO; N]); let d = b.dog as u8 as f32;
    // Defaults: sitting upright.
    s.set(NECKS, 1.0, 0.0, 0.0).set(ROOT, -0.6, -0.8, 0.0).set(CURL, 0.0, -0.18, 0.05).set(FACE, 1.0, 1.0, 0.0).set(EARS_, 0.0, 0.0, 2.2);
    let sit = |s: &mut Spec, up: f32| {
        s.set(HIP, 0.0, mix(0.087, 0.098, d) * mix(1.0, b.stand / BONES[SACRUM].head.y, 0.6), 0.0).set(PELVIS, -0.95 - up * 0.25, 0.0, 0.0).set(LOIN, 0.60 - up * 0.10, 0.0, 0.0).set(RIBS, 0.10 - up * 0.10, 0.0, 0.0);
        for (i, sd) in [(0, 1.0), (1, -1.0)] { s.paw(i, [-0.004 * sd, 0.010, 0.030], [0.0, 0.96, -0.28], [0.0, 0.0, -1.0], [0.0, 0.08 * sd, 0.0]); }
        for (i, sd) in [(2, 1.0), (3, -1.0)] { s.paw(i, [0.020 * sd, 0.010, 0.112], [0.0, 0.24, -1.0], [0.75 * sd, 0.55, 1.0], [0.0, 0.28 * sd, 0.0]); }
    };
    match g.pose {
        GlamPose::Lounge => {
            s.set(FLAGS, 1.0, 0.0, 0.0).set(PELVIS, -0.10, 0.05, 1.30).set(LOIN, -0.28, 0.10, -0.40).set(RIBS, -0.20, 0.25, -0.45);
            s.paw(0, [0.055, 0.016, 0.085], [-0.35, 0.18, -1.0], [0.5, 0.3, -1.0], [0.0, 0.3, 0.0]);
            s.paw(1, [0.060, 0.011, 0.095], [-0.15, 0.10, -1.0], [-0.2, -0.2, -1.0], [0.0, 0.25, 0.0]);
            s.paw(2, [0.165, 0.016, 0.075], [-0.85, 0.22, -0.5], [1.0, -0.15, 0.9], [0.1, 0.9, 0.9]);
            s.paw(3, [0.150, 0.014, 0.020], [-0.9, 0.05, -0.3], [0.5, 0.0, 1.0], [0.1, 0.9, 1.2]);
            s.set(HEAD, 0.05, 0.5, 0.0).set(NECKS, 1.0, -0.05, 0.45).set(ROOT, -0.1, -0.2, 0.0).set(CURL, 0.0, -0.13, 0.10);
        }
        GlamPose::LookBack => {
            sit(&mut s, 0.8); s.set(RIBS, 0.0, 0.42, 0.0).set(LOIN, 0.50, 0.28, 0.0);
            s.set(HEAD, 0.0, 2.1, -0.08).set(NECKS, 1.0, 0.06, 0.25).set(CURL, 0.0, -0.20, 0.08).set(EARS_, 0.0, 0.0, 2.5);
        }
        GlamPose::Hero => {
            sit(&mut s, 1.3); s.set(HEAD, -0.16, 0.0, 0.0).set(NECKS, 0.8, -0.18, 0.40).set(RIBS, -0.10, 0.0, 0.03);
            s.paw(0, [0.006, 0.075, 0.075], [0.0, 0.9, -0.45], [0.15, 0.1, -1.0], [0.05, 0.05, 0.0]);
        }
        GlamPose::LeanWall => {
            s.set(HIP, 0.0, b.stand * 0.985, 0.0).set(PELVIS, 0.02, -0.10, -0.12).set(LOIN, 0.05, 0.12, -0.04).set(RIBS, 0.05, 0.12, -0.10);
            s.paw(0, [-0.052, 0.010, 0.010], [0.0, 1.0, -0.42], [0.1, 0.0, -1.0], [0.0, 0.0, 0.0]);
            s.paw(1, [0.060, 0.020, 0.050], [-0.25, 0.9, -0.15], [-0.2, 0.0, -1.0], [0.70, 0.1, 0.0]);
            s.paw(2, [-0.030, 0.010, -0.005], [0.0, 0.7, -0.7], [0.2, 0.0, 1.0], [0.0, 0.1, 0.0]);
            s.paw(3, [-0.045, 0.010, 0.030], [0.0, 0.7, -0.7], [-0.2, 0.0, 1.0], [0.0, -0.1, 0.0]);
            s.set(HEAD, -0.08, -0.65, 0.06).set(NECKS, 0.25, -0.06, 0.35).set(ROOT, -0.9, 0.0, 0.0).set(CURL, 0.05, 0.02, 0.10);
        }
        GlamPose::Shampoo => {
            sit(&mut s, 1.0); let (x, shut) = shampoo(t);
            s.set(HEAD, -0.10 - 0.22 * bell((x + 1.0) * 0.5), x * 0.75, -0.14 * x).set(NECKS, 0.55 * smooth(x), -0.05, 0.30).set(FACE, 1.0 - shut, 1.0 - shut, 0.0);
        }
        GlamPose::Sphinx => {
            s.set(FLAGS, 1.0, 1.0, 0.0).set(PELVIS, -0.38, 0.0, 0.0).set(LOIN, 0.42, 0.0, 0.0).set(RIBS, -0.22, 0.0, 0.0);
            s.paw(0, [-0.040, 0.030, 0.105], [0.24, 0.05, -1.0], [0.25, 0.1, -1.0], [0.15, -0.25, 0.0]);
            s.paw(1, [0.030, 0.011, 0.095], [-0.18, 0.08, -1.0], [-0.25, 0.1, -1.0], [0.0, 0.2, 0.0]);
            for (i, sd) in [(2, 1.0), (3, -1.0)] { s.paw(i, [0.012 * sd, 0.010, 0.066], [0.0, 0.16, -1.0], [0.22 * sd, 0.6, 1.0], [0.0, 0.2 * sd, 0.0]); }
            s.set(HEAD, -0.05, 0.0, 0.0).set(NECKS, 1.0, -0.06, 0.55).set(ROOT, -0.3, -0.25, 0.0).set(CURL, 0.0, -0.17, 0.06);
        }
        GlamPose::CaughtWashing => {
            sit(&mut s, 0.6); let (lick, ph) = washing(t); let k = (ph * TAU).sin();
            s.paw(0, [-0.016, 0.150, 0.085], [0.0, -0.75, -0.65], [0.5, -0.5, -0.4], [0.9, 0.0, 0.0]);
            s.set(HEAD, mix(0.10, 0.55 + 0.12 * k, lick), 0.12 * lick, 0.10 * lick).set(NECKS, 1.0 - lick, 0.0, 0.05).set(FACE, mix(1.1, 0.55, lick), mix(1.1, 0.55, lick), mix(0.55, 0.5 + 0.5 * k, lick)).set(FLAGS, 0.0, 0.0, 0.10).set(LICK, lick, 0.0, 0.0);
        }
        GlamPose::Boss => {
            s.set(FLAGS, 1.0, 1.0, 0.0).set(PELVIS, -0.44, 0.25, 1.15).set(LOIN, 0.10, -0.05, -0.55).set(RIBS, -0.16, -0.05, -0.52);
            s.paw(0, [0.012, -0.020, 0.112], [0.0, 0.85, -0.55], [0.35, 0.1, -1.0], [1.15, 0.0, 0.0]);
            s.paw(1, [0.000, 0.011, 0.062], [0.10, 0.10, -1.0], [-0.25, 0.1, -1.0], [0.0, 0.10, 0.0]);
            s.paw(2, [0.145, 0.014, 0.080], [-0.7, 0.18, -0.8], [1.0, 0.2, 0.9], [0.0, 0.7, 0.6]);
            s.paw(3, [0.125, 0.013, 0.050], [-0.8, 0.08, -0.6], [0.6, 0.0, 1.0], [0.0, 0.8, 0.9]);
            s.set(HEAD, -0.12, 0.0, 0.05).set(NECKS, 1.0, -0.16, 0.20).set(ROOT, -0.6, -0.35, 0.0).set(CURL, 0.0, -0.15, 0.06);
        }
        GlamPose::BackToBack => {
            sit(&mut s, 1.8); s.set(HEAD, -0.06, 1.35, 0.0).set(NECKS, 1.0, -0.06, 0.35);
            s.paw(0, [-0.036, 0.012, 0.050], [0.18, 0.95, -0.25], [0.1, 0.0, -1.0], [0.05, -0.15, 0.0]);
            s.paw(1, [0.030, 0.010, 0.030], [-0.12, 0.95, -0.28], [-0.1, 0.0, -1.0], [0.0, 0.10, 0.0]);
        }
    }
    // The face on top.
    let m = &g.mood; let (sm, sg, dp) = (sat(m.smoulder), sat(m.smug), sat(m.deadpan));
    let f = &mut s.0[FACE]; f.x *= (1.0 - 0.50 * sm) * (1.0 - 0.18 * sg) * (1.0 - 0.30 * dp); f.y *= (1.0 - 0.50 * sm) * (1.0 - 0.52 * sg) * (1.0 - 0.30 * dp);
    s.0[NECKS].y += 0.10 * sm - 0.08 * sg; s.0[HEAD].z += 0.13 * sg; s.0[HEAD].z *= 1.0 - 0.8 * dp; s.0[CURL].z *= 1.0 - 0.6 * dp;
    s
}

impl CatRig {
    /// Puts the joints of the usual animator back before it takes its next step.
    pub(super) fn glam_restore(&mut self) {
        if let Some((p, q)) = &self.gl.base { self.p.copy_from_slice(p); self.q.copy_from_slice(q); }
        if let Some((l, t, p)) = self.gl.face.take() { self.frame.lids = l; self.frame.tongue = t; self.frame.pupil = p; }
    }

    /// Moves the held pose on and lays it over the animator's joints. Returns how much of it shows.
    pub(super) fn glam(&mut self, s: &CatPose, h: f32, first: bool, ground: &dyn Fn(f32, f32, f32) -> f32) -> f32 {
        if let Some(g) = s.signs.glam {
            let fresh = self.gl.now.is_none(); let changed = self.gl.now.is_none_or(|n| n.pose != g.pose || n.mirror != g.mirror);
            if changed {
                self.gl.span = if g.blend > 0.0 { g.blend } else { 1.2 }; self.gl.clock = 0.0;
                if fresh && self.gl.w <= 0.0 { self.gl.from = None; self.gl.t = 1.0; self.gl.side = if g.mirror { -1.0 } else { 1.0 }; self.gl.aim = Default::default(); self.gl.cur = None; self.gl.wink = 3.0; if first { self.gl.w = 1.0; } } else { self.gl.from = self.gl.cur; self.gl.t = 0.0; }
            }
            self.gl.now = Some(g); self.gl.w = (self.gl.w + h / self.gl.span).min(1.0);
        } else { self.gl.now = None; self.gl.w = (self.gl.w - h / self.gl.span.max(0.1)).max(0.0); }
        if self.gl.w <= 0.0 { self.gl.base = None; self.gl.cur = None; self.gl.last.clear(); return 0.0; }
        let live = s.signs.glam.map_or(1.0, |g| 1.0 - sat(g.still));
        self.gl.clock += h * live; self.gl.t = (self.gl.t + h / self.gl.span).min(1.0);
        let len = |r: &Rest, b: usize| r.len[b] + r.len[b + 1]; let cat = |b: usize| { let b = &BONES[b]; b.head.distance(b.tail) };
        let l0 = LIMB0[0]; let body = Body { dog: self.is_dog(), fore: len(&self.rest, l0 + 1) / (cat(l0 + 1) + cat(l0 + 2)), hind: len(&self.rest, l0 + 5) / (cat(l0 + 5) + cat(l0 + 6)), stand: self.rest.stand[0] };
        let mut cur = match self.gl.now { Some(g) => spec(&g, &body, self.gl.clock), None => match self.gl.cur { Some(c) => c, None => return 0.0 } };
        if let Some(f) = &self.gl.from { cur = f.lerp(&cur, smooth(self.gl.t)); }
        self.gl.cur = Some(cur);
        // Going over to the other side passes through the middle: the mirror image is blended in joint space.
        let to = if self.gl.now.is_some_and(|g| g.mirror) || (self.gl.now.is_none() && self.gl.side < 0.0) { -1.0 } else { 1.0 };
        self.gl.side = self.gl.side + (to - self.gl.side).clamp(-2.0 * h / self.gl.span, 2.0 * h / self.gl.span);
        let base = (self.p.clone(), self.q.clone());
        let posed = if self.gl.side.abs() >= 1.0 { self.glam_solve(&cur, &body, self.gl.side, s, h, live, ground) } else {
            let a = self.glam_solve(&cur, &body, 1.0, s, h, live, ground); let b = self.glam_solve(&cur, &body, -1.0, s, 0.0, live, ground); self.between(&a, &b, smooth(0.5 - self.gl.side * 0.5))
        };
        let w = smooth(self.gl.w); let out = if w >= 1.0 { posed } else { self.between(&base, &posed, w) };
        self.p = out.0; self.q = out.1; self.gl.base = Some(base);
        for i in 0..4 { self.glam_lift(i, ground); }
        // Whatever the way from one pose to the next, no joint snaps.
        let local = |r: &CatRig, i: usize| { let k = r.plan.bones[i].parent.unwrap(); let q = r.q[k].inverse(); (q * (r.p[i] - r.p[k]), (q * r.q[i]).normalize()) };
        let mut now: Vec<(Vec3, Quat)> = (1..BONE_COUNT).map(|i| local(self, i)).collect();
        if self.gl.last.len() == now.len() { let most = 13.0 * h; for (n, was) in now.iter_mut().zip(&self.gl.last) { let a = was.angle_between(n.1); if a > most { n.1 = was.slerp(n.1, most / a).normalize(); } }
            for i in 1..BONE_COUNT { let k = self.plan.bones[i].parent.unwrap(); let (o, q) = now[i - 1]; self.p[i] = self.p[k] + self.q[k] * o; self.q[i] = (self.q[k] * q).normalize(); } }
        self.gl.last = now.into_iter().map(|x| x.1).collect();
        w
    }
    /// Between poses, or when the surface is not what a pose expects, a paw may end up below it: bends the leg until it does not.
    fn glam_lift(&mut self, i: usize, ground: &dyn Fn(f32, f32, f32) -> f32) {
        let b0 = limb(i) + (i < 2) as usize; let (up, lo, foot, toes) = (b0, b0 + 1, b0 + 2, b0 + 3); let m = self.p[toes]; let w = self.world(m);
        let floor = ((ground(w.x, w.z, self.pos.y) - self.pos.y) / self.scale).clamp(-0.12, 0.12) + PAW_H * 0.85; let by = floor - m.y; if by <= 0.0 { return; }
        let (hip, knee) = (self.p[up], self.p[lo]); let (a, b) = (self.rest.len[up], self.rest.len[lo]);
        let ankle = self.p[foot] + Vec3::Y * by; let dv = ankle - hip; let dl = dv.length().clamp((a - b).abs() + 0.004, a + b - 1e-4); let dir = dv.normalize_or(-Vec3::Y);
        let cos = ((a * a + dl * dl - b * b) / (2.0 * a * dl)).clamp(-1.0, 1.0); let side = (knee - hip).reject_from_normalized(dir).normalize_or(Vec3::Y);
        let k = hip + dir * (cos * a) + side * (1.0 - cos * cos).sqrt() * a; let ankle = hip + dir * dl;
        let turned = |q: Quat, was: Vec3, to: Vec3| (turn(was.normalize_or(Vec3::Y), to.normalize_or(Vec3::Y)) * q).normalize();
        self.q[up] = turned(self.q[up], knee - hip, k - hip); self.q[lo] = turned(self.q[lo], self.p[foot] - knee, ankle - k);
        let d = ankle - self.p[foot]; self.p[lo] = k; self.p[foot] = ankle; self.p[toes] = m + d;
    }
    /// Joint by joint between two whole poses: bones turn, they do not shrink.
    fn between(&self, a: &(Vec<Vec3>, Vec<Quat>), b: &(Vec<Vec3>, Vec<Quat>), t: f32) -> (Vec<Vec3>, Vec<Quat>) {
        let mut o = a.clone(); o.0[0] = a.0[0].lerp(b.0[0], t); o.1[0] = a.1[0].slerp(b.1[0], t);
        for i in 1..BONE_COUNT { let k = self.plan.bones[i].parent.unwrap(); let rel = |x: &(Vec<Vec3>, Vec<Quat>)| { let q = x.1[k].inverse(); (q * (x.0[i] - x.0[k]), q * x.1[i]) }; let ((pa, qa), (pb, qb)) = (rel(a), rel(b)); o.0[i] = o.0[k] + o.1[k] * pa.lerp(pb, t); o.1[i] = (o.1[k] * qa.slerp(qb, t)).normalize(); }
        o
    }
    /// The loose belly of a cat rests on the surface instead of hanging through it. Called once the soft parts have moved.
    pub(super) fn glam_belly(&mut self, ground: &dyn Fn(f32, f32, f32) -> f32) {
        if self.gl.w <= 0.0 || self.is_dog() { return; }
        let at = self.p[POUCH]; let w = self.world(at); let g = ((ground(w.x, w.z, self.pos.y) - self.pos.y) / self.scale).clamp(-0.12, 0.12);
        let r = 0.026 * self.rest.warp[LUMBAR.start + 3].y_axis.y + self.rest.belly; let up = g + r - at.y; if up > 0.0 { self.p[POUCH].y += up * smooth(self.gl.w); }
    }
    /// Lowest point of the skin around a vertebra of the trunk, for a body lying any way up.
    fn underside(&self, b: usize) -> f32 {
        let (deep, r) = if b == SACRUM { (0.016, vec3(0.038, 0.031, 0.0)) } else if b < THORAX.start { (0.034, vec3(0.038, 0.044, 0.0)) } else { (0.045, vec3(0.040, if self.is_dog() { 0.056 } else { 0.061 }, 0.0)) };
        let q = self.q[b]; let g = self.rest.warp[b]; let (gx, gy) = (g.x_axis.x, g.y_axis.y); let (x, y) = ((q * Vec3::X).y * r.x * gx, (q * Vec3::Y).y * r.y * gy);
        self.p[b].y - (q * Vec3::Y).y * deep * gy - x.hypot(y)
    }
    #[allow(clippy::too_many_arguments)]
    fn glam_solve(&mut self, c: &Spec, body: &Body, side_: f32, s: &CatPose, h: f32, live: f32, ground: &dyn Fn(f32, f32, f32) -> f32) -> (Vec<Vec3>, Vec<Quat>) {
        let c = &c.0; let t = self.time; let mir = |v: Vec3| vec3(v.x * side_, v.y, v.z);
        let under = |r: &CatRig, p: Vec3| { let w = r.world(mir(p)); ((ground(w.x, w.z, r.pos.y) - r.pos.y) / r.scale).clamp(-0.12, 0.12) };
        let euler = |v: Vec3| ry(v.y) * rx(v.x) * rz(v.z);
        // ---------- trunk ----------
        let air = 0.010 * live * (t * 0.42 * TAU).sin();
        for b in LUMBAR { let k = 1.0 / LUMBAR.len() as f32; self.local[b] = ry(c[LOIN].y * k) * rx(c[LOIN].x * k) * rz(c[LOIN].z * k); }
        for b in THORAX { let k = 1.0 / THORAX.len() as f32; self.local[b] = ry(c[RIBS].y * k) * rx((c[RIBS].x + air) * k) * rz(c[RIBS].z * k); }
        // A chest held higher than the forelegs reach comes down, turning about the hips, until both paws stand.
        let mut dip = 0.0;
        for _ in 0..5 {
            self.q[SACRUM] = euler(c[PELVIS] + Vec3::X * dip); self.p[SACRUM] = Vec3::ZERO; self.fk(LUMBAR.start, NECK.start - 1);
            let mid = (self.p[SACRUM] + self.p[CHEST]) * 0.5;
            let mut by = vec3(c[HIP].x - mid.x, c[HIP].y, c[HIP].z - mid.z);
            let lie = c[FLAGS].x;
            if lie > 0.0 {
                let mut low = f32::MAX; for b in 0..=if c[FLAGS].y > 0.5 { CHEST } else { 11 } { let p = self.p[b] + vec3(by.x, 0.0, by.z); low = low.min(self.underside(b) - under(self, p)); }
                by.y = mix(by.y, 0.001 - low, sat(lie));
            } else { by.y += under(self, by + self.p[SACRUM]); }
            for b in 0..NECK.start { self.p[b] += by; }
            // A paw counts as far as it is meant to stand, so that nothing jumps when one is lifted.
            let mut short = 0.0f32; for i in 0..2 { let y = c[PAW + i].y; let w = smooth((y + 0.012) / 0.020) * smooth((0.060 - y) / 0.020) * (1.0 - c[LICK].x * (1 - i) as f32); if w > 0.0 { short = short.max(w * self.glam_limb(i, c, body, &under, side_)); } }
            if short < 5e-5 { break; } dip += short / (self.p[CHEST].z - self.p[SACRUM].z).abs().max(0.05);
        }
        // ---------- neck and head ----------
        let cq = self.q[NECK.start - 1]; let (cf, clift) = (cq * Vec3::Z, c[NECKS].z);
        self.place(NECK.start); let eye = self.p[NECK.start] + vec3(0.0, 0.07, 0.06);
        let heading = cf.x.atan2(cf.z);
        let seen = s.look.map(|l| { let mut d = self.local(l); d.x *= side_; let d = d - eye; (d.x.atan2(d.z), (-d.y).atan2(vec2(d.x, d.z).length())) });
        let (mut yaw, mut pitch) = (c[HEAD].y, c[HEAD].x);
        // A point behind is reached the short way round from where the head already points.
        if let Some((ty, tp)) = seen { let near = c[HEAD].y; let ty = near + wrap(ty - near); yaw = mix(yaw, ty, sat(c[NECKS].x)); pitch = mix(pitch, tp * 0.7, sat(c[NECKS].x)); }
        let most = c[EARS_].z; yaw = heading + wrap(yaw - heading).clamp(-most, most); pitch = (pitch + c[NECKS].y).clamp(-0.7, 0.9);
        if h > 0.0 { if self.gl.aim[0] == Spring::default() { self.gl.aim = [Spring { x: yaw, v: 0.0 }, Spring { x: pitch, v: 0.0 }]; } self.gl.aim[0].step(yaw, 1.1, 1.0, 0.0, h); self.gl.aim[1].step(pitch, 1.1, 1.0, 0.0, h); let v = self.gl.aim[0].v; self.gl.lag.step(-v * 0.28, 1.6, 0.35, 0.0, h); }
        let idle = live * 0.012; let (yaw, pitch) = (self.gl.aim[0].x + idle * (t * 0.7).sin(), self.gl.aim[1].x + idle * (t * 0.9 + 1.0).sin());
        let want = ry(yaw) * rx(pitch) * rz(c[HEAD].z);
        const NW: [f32; 7] = [0.26, 0.22, 0.17, 0.13, 0.10, 0.07, 0.05];
        // The turn is shared by the whole neck; `clift` bends its base up and its top down again.
        let rel = (cq.inverse() * want).normalize(); let rel = if rel.w < 0.0 { -rel } else { rel };
        for (k, b) in NECK.enumerate() { self.local[b] = Quat::IDENTITY.slerp(rel, 0.66 / 7.0) * rx(-clift * (NW[k] - if k > 3 { 0.24 } else { 0.0 })); }
        self.fk(NECK.start, NECK.end - 1); self.place(SKULL);
        let c1 = self.q[NECK.end - 1]; let r = (c1.inverse() * want).normalize(); let a = r.angle_between(Quat::IDENTITY); self.q[SKULL] = if a > 1.1 { c1 * Quat::IDENTITY.slerp(r, 1.1 / a) } else { want }.normalize();
        self.local[MANDIBLE] = rx((self.jaw + c[FLAGS].z) - self.jaw_shut); self.fk(MANDIBLE, MANDIBLE);
        let was = [self.local[EARS[0]], self.local[EARS[1]]];
        for k in 0..2 { let e = EARS[k]; self.local[e] = ry(self.gl.lag.x.clamp(-0.6, 0.6)) * was[k]; } self.fk(EARS[0], EARS[1]); for k in 0..2 { self.local[EARS[k]] = was[k]; }
        // Eyes go the rest of the way.
        if h > 0.0 {
            let f = self.q[SKULL].inverse() * match s.look { Some(l) => { let mut d = self.local(l); d.x *= side_; (d - self.p[SKULL] - self.q[SKULL] * vec3(0.0, 0.01, 0.05)).normalize_or(Vec3::Z) } None => self.q[SKULL] * Vec3::Z };
            self.gl.wink -= h * live; if self.gl.wink < -1.1 { self.gl.wink = 5.0 + 5.0 * self.rng.f(); }
            let to = vec2(f.x.atan2(f.z.max(0.05)) * side_, f.y) * 0.8; self.glam_eyes(to.clamp_length_max(0.6), c, h, side_);
        }
        // ---------- limbs ----------
        for i in 0..4 { self.glam_limb(i, c, body, &under, side_); }
        // ---------- tail ----------
        let (mut q, mut p) = (self.q[SACRUM], self.p[SACRUM] + self.q[SACRUM] * self.rest.off[TAIL.start]);
        // Its root is given against the surface: four joints lead from the pelvis there, no joint further than it can.
        let back = self.q[SACRUM] * Vec3::Z; let lead = ry(back.x.atan2(back.z) + c[ROOT].y) * rx(c[ROOT].x);
        let rel = { let r = (q.inverse() * lead).normalize(); let r = if r.w < 0.0 { -r } else { r }; let a = r.angle_between(Quat::IDENTITY); Quat::IDENTITY.slerp(r, 0.25 * (2.0 / a.max(1e-4)).min(1.0)) };
        for i in 0..CAUDAL {
            let b = TAIL.start + i; let u = i as f32 / CAUDAL as f32; let sway = c[CURL].z * live * u * u * ((t * 0.31 * TAU - u * 2.6).sin() + 0.5 * (t * 0.83 * TAU - u * 4.0).sin() * smooth((u - 0.6) / 0.3));
            let bq = if i < 4 { q * rel * ry(sway) } else { q * ry(c[CURL].y * mix(1.7, 0.5, u) + sway) * rx(c[CURL].x) };
            let axis = self.rest.dir[b]; let len = if i + 1 < CAUDAL { self.rest.off[b + 1].length() } else { self.rest.len[b] };
            let mut d = bq * axis; let rad = mix(0.013, 0.0075, u) + under(self, p);
            if p.y + d.y * len < rad { let dy = ((rad - p.y) / len).clamp(-1.0, 1.0); let f = vec2(d.x, d.z).normalize_or(vec2(0.0, -1.0)) * (1.0 - dy * dy).max(0.0).sqrt(); d = vec3(f.x, dy, f.y); }
            q = (turn(bq * axis, d) * bq).normalize(); self.p[b] = p; self.q[b] = q; p += q * self.rest.off.get(b + 1).filter(|_| i + 1 < CAUDAL).copied().unwrap_or(axis * len);
        }
        for b in POUCH..BONE_COUNT { self.place(b); self.q[b] = self.q[self.plan.bones[b].parent.unwrap()]; }
        if side_ > 0.0 { return (self.p.clone(), self.q.clone()); }
        // Mirror image: swap the sides, turn every rotation over.
        let twin = |i: usize| if i == EARS[0] || i == 71 { i + 1 } else if i == EARS[1] || i == 72 { i - 1 } else if (LIMB0[0]..LIMB0[1]).contains(&i) { i + 9 } else if (LIMB0[1]..POUCH).contains(&i) { i - 9 } else { i };
        ((0..BONE_COUNT).map(|i| mir(self.p[twin(i)])).collect(), (0..BONE_COUNT).map(|i| { let q = self.q[twin(i)]; Quat::from_xyzw(q.x, -q.y, -q.z, q.w) }).collect())
    }
    fn glam_eyes(&mut self, to: Vec2, c: &[Vec3; N], h: f32, side_: f32) {
        let w = smooth(self.gl.w); self.gl.eyes = self.gl.eyes.lerp(to, 1.0 - (-14.0 * h).exp());
        self.gl.face = Some((self.frame.lids, self.frame.tongue, self.frame.pupil));
        let slow = bell((-self.gl.wink / 1.1).max(0.0)); let round = if self.is_dog() { 1.0 } else { mix(1.35, 1.6, 1.0 - sat(self.shape.age)) };
        for k in 0..2 { let open = if (k == 0) == (side_ > 0.0) { c[FACE].x } else { c[FACE].y }; let l = &mut self.frame.lids[k]; let blink = sat(*l / round); let to = (open * round).max(0.0) * blink * (1.0 - smooth(slow * 1.4)); *l = mix(*l, to, w); }
        self.frame.tongue = mix(self.frame.tongue, c[FACE].z, w); self.frame.gaze = self.eyes.lerp(self.gl.eyes, w);
        self.frame.pupil = mix(self.frame.pupil, 0.25, w * 0.5);
    }
    fn glam_limb(&mut self, i: usize, c: &[Vec3; N], body: &Body, under: &dyn Fn(&CatRig, Vec3) -> f32, side_: f32) -> f32 {
        let (fore, b0) = (i < 2, limb(i)); let gq = self.q[if fore { CHEST } else { SACRUM }]; let unit = if fore { body.fore } else { body.hind };
        let want = c[PAW + i];
        // Shoulder or hip as it would be with the blade at rest; the paw is placed from there over the surface.
        let v = self.rest.warp[b0] * (self.plan.bones[b0].tail - self.plan.bones[b0].head);
        let root = if fore { self.p[CHEST] + gq * (self.rest.off[b0] + v) } else { self.p[SACRUM] + self.q[SACRUM] * self.rest.off[b0] };
        let mut m = vec3(root.x + want.x * unit, want.y * if want.y > 0.05 || want.y < 0.0 { unit } else { 1.0 }, root.z + want.z * unit); m.y += under(self, m);
        // Washing, the paw goes to the mouth wherever that is.
        if i == 0 && c[LICK].x > 0.0 { let mouth = self.p[SKULL] + self.q[SKULL] * (self.rest.warp[SKULL] * (self.plan.face.lip + vec3(0.0, -0.004, 0.010))); m = m.lerp(mouth, c[LICK].x); }
        if fore && i == 0 && let Some(g) = &self.gl.now && g.pose == GlamPose::Hero && let Some(at) = g.prop { let mut l = self.local(at) + Vec3::Y * PAW_H; l.x *= side_; m = m.lerp(l, if self.gl.from.is_some() { smooth(self.gl.t) } else { 1.0 }); }
        let asked = m.y;
        if fore {
            let to = gq.inverse() * (m - root); let ang = to.z.atan2((-to.y).max(0.05)); let a = ((ang + 0.20) * 0.52).clamp(-0.30, 0.42);
            let r = rx(-a); let pivot = v * 0.38; self.q[b0] = (gq * r).normalize(); self.p[b0] = self.p[CHEST] + gq * (self.rest.off[b0] + pivot - r * pivot + vec3(0.0, 0.0, a * 0.030));
        }
        self.place(b0 + fore as usize);
        let (up, lo, foot, toes) = if fore { (b0 + 1, b0 + 2, b0 + 3, b0 + 4) } else { (b0, b0 + 1, b0 + 2, b0 + 3) };
        let hip = self.p[up]; let (a, b, k) = (self.rest.len[up], self.rest.len[lo], self.rest.len[foot]);
        let heel = c[HEEL + i].normalize_or(Vec3::Y); let mut ankle = m + heel * k;
        // Bones neither stretch nor fold flat: what is out of reach comes nearer, paw and all.
        let top = (a + b) * 0.985; let shut = if fore { 0.90 } else { 0.93 }; let least = (a * a + b * b - 2.0 * a * b * shut).sqrt();
        let dv = ankle - hip; let dl = dv.length(); let to = dl.clamp(least, top); if (to - dl).abs() > 1e-6 { let fix = dv.normalize_or(-Vec3::Y) * (to - dl); ankle += fix; m += fix; }
        // Never through the surface: then the whole foot tips up instead.
        let floor = PAW_H * 0.9 + under(self, m); if want.y >= 0.0 && m.y < floor { m.y = floor; ankle = m + (ankle - m).normalize_or(heel) * k; }
        let dv = ankle - hip; let dl = dv.length().clamp(least * 0.9, a + b - 1e-4); let dir = dv.normalize_or(-Vec3::Y);
        let cos = ((a * a + dl * dl - b * b) / (2.0 * a * dl)).clamp(-1.0, 1.0); let out = (1.0 - cos * cos).max(0.0).sqrt() * a;
        let mut hint = c[POLE + i]; let r = if fore { 0.019 } else { 0.019 } * self.rest.warp[up].x_axis.x; let mut knee = hip;
        for _ in 0..10 { let g = hint.reject_from_normalized(dir).normalize_or(Vec3::Y); knee = hip + dir * (cos * a) + g * out; let sunk = r + under(self, knee) - knee.y; if sunk <= 0.0 { break; } hint = g + Vec3::Y * (sunk / out.max(0.01) + 0.02); }
        let first = if fore { self.q[b0] } else { gq }; self.aim(up, knee - hip, first); self.p[lo] = knee; let uq = self.q[up]; self.aim(lo, ankle - knee, uq);
        let e = c[TOE + i]; let paw = ry(e.y) * rx(e.x) * rz(e.z);
        self.p[foot] = ankle; self.aim(foot, m - ankle, paw); self.p[toes] = m; self.q[toes] = paw.normalize();
        (m.y - asked).max(0.0)
    }

    /// Where ball, wall, seat edge or partner belong for this animal in this pose, at the place and heading of its last `update`.
    pub fn spot(&self, pose: GlamPose, mirror: bool) -> Spot {
        let sd = if mirror { -1.0 } else { 1.0 }; let at = |v: Vec3| self.world(vec3(v.x * sd, v.y, v.z)); let mut o = Spot { prop: None, wall: None, edge: None, partner: None };
        let lf = LIMB0[0]; let g = self.rest.leg;
        match pose {
            GlamPose::Hero => o.prop = Some(at(vec3(0.045, 0.066 * g, 0.16 * g))),
            GlamPose::LeanWall => { let wide = 0.052 * self.rest.warp[lf].x_axis.x; o.wall = Some((at(vec3(wide, self.rest.head[lf + 1].y, 0.10)), self.rot * vec3(-sd, 0.0, 0.0))); }
            // Half the trunk, the shoulder before it, the short reach of the paw that stays on the seat, its toes.
            GlamPose::Boss => { let h = &self.rest.head; o.edge = Some(at(vec3(0.0, 0.0, (h[CHEST].z - h[SACRUM].z) * 0.5 + h[lf + 1].z - h[CHEST].z + 0.060 * g + 0.024))); }
            GlamPose::BackToBack => o.partner = Some(at(vec3(0.0, 0.0, -0.26 * g))),
            _ => {}
        }
        o
    }
}
