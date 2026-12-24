//! Whole-body animator. Nothing is keyframed: the simulation says where the cat is and what it
//! does; gaits are footfall timings, height comes from gravity and leg forces, limbs are solved
//! to paws that stay where they were put, and tail and loose skin are simulated.
//!
//! Units inside are "cat metres": world metres divided by `scale`. The body frame has its origin
//! on the ground under the trunk, +Z forward, +Y up (or away from the wall while climbing).
use crate::anatomy::*;
use crate::math::*;
use crate::dog::{DogShape, DogSigns};
use crate::plan::{CAT, DOG, Kind, Plan};
use crate::shape::{Rest, Shape};
use crate::{Act, CatFrame, CatPose, Mode, Posture, Signs};
use glam::{Affine3A, Mat3, Mat3A, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::{PI, TAU};

mod dog;
mod glamour;

const G: f32 = 9.81;
/// Longest step of the inner simulation.
const STEP: f32 = 1.0 / 240.0;
const LF: usize = 0;

/// A paw came down: for sounds, dust and prints.
#[derive(Clone, Copy, Debug)]
pub struct Footfall { pub limb: usize, pub pos: Vec3, pub speed: f32 }

#[derive(Clone, Debug, Default)]
struct Leg {
    /// Where the paw stands, world metres.
    pos: Vec3,
    /// Where the swing began: in the world, and relative to the body; how far along it was then.
    from: Vec3, from_b: Vec3, s0: f32, arc: f32, clear: f32,
    /// Height it will come down at: eases when another foothold is chosen.
    aim: f32,

    planted: bool,
    /// Progress of the swing.
    s: f32,
    /// This leg's own place in the stride: stance first, then swing.
    lp: f32,
    since: f32,
    load: f32,
    /// Paw joint in the body frame, and the paw's heading and toe pitch there.
    loc: Vec3,
    yaw: f32,
    toe: f32,
    /// How far the wrist is folded back in swing.
    fold: f32,
    /// 1 when the limb is carried by the body instead of standing on something.
    free: f32,
    ground: f32,
    /// How far something else has taken the paw over: grooming, a swipe, a tuck.
    busy: f32,
    /// Heel lift at the end of stance: the paw rolls over its toes.
    roll: f32,
    /// How stretched the limb is: 1 is fully straight.
    reach: f32,
    /// How much `reach` grew in the last step.
    pull: f32,
    /// Hip or shoulder to paw: along the ground, down, and the full length of the limb.
    span: Vec3,
}

pub struct CatRig {
    /// Skeleton, muscles and face of this species.
    pub plan: &'static Plan,
    /// A dog's signals. Set them before `update`; a cat ignores them.
    pub dog: DogSigns,
    dog_shape: Option<DogShape>, d: dog::State, gl: glamour::State,
    pub rest: Rest,
    shape: Shape,
    /// Body size: 1 is an average adult.
    pub scale: f32,
    /// Joint positions and orientations in the body frame. Rest orientation is identity.
    pub p: Vec<Vec3>,
    pub q: Vec<Quat>,
    pub pos: Vec3,
    pub rot: Quat,
    pub frame: CatFrame,
    /// Paws that came down during the last `update`.
    pub footfalls: Vec<Footfall>,
    local: Vec<Quat>,
    legs: [Leg; 4],
    last: Option<CatPose>,
    rng: Rng,
    time: f32,
    // Travel.
    yaw: Spring, vel: Vec3, acc: Vec3, speed: f32, yaw_rate: f32,
    phase: f32, off: [f32; 4], freq: f32, duty: [f32; 2], trot: f32, gallop: f32, moving: bool,
    // Trunk: height of the hips and the withers, with real vertical speed.
    yh: f32, yf: f32, vh: f32, vf: f32, th: Spring, tf: Spring,
    pitch: f32, tuck_pelvis: Spring, flex: Spring, bend: Spring, sway: Spring,
    roll_h: Spring, roll_f: Spring, yaw_h: Spring, yaw_f: Spring,
    blade: [Spring; 2], mid: [f32; 4],
    // Posture weights.
    crouch: Spring, sit: Spring, loaf: Spring, sleep: Spring, tuck: [Spring; 2], climb: Spring, down: Spring, air: f32, arch: Spring, narrow: f32, charge: Spring, brace: f32, fall: f32, tail_floor: f32,
    /// Height of the ground under shoulders and hips, averaged over a stride: stairs feel like a slope.
    terrain: [f32; 2],
    air_time: f32,
    // Head.
    head_yaw: Spring, head_pitch: Spring, head_roll: Spring, neck: Spring, head_y: Spring, neck_bend: f32, jaw: f32, jaw_shut: f32, ears: [Spring; 2], ear_turn: [f32; 2], gaze: Vec3, eyes: Vec2, blink: f32, flat: f32,
    act_w: f32, act_was: Act, fresh: bool,
    /// `Signs`, eased.
    sg: Signs, sg_blink: Spring, tread: f32, breath: f32, sigh: f32, flick: [f32; 2], burst: f32, shake: [f32; 2],
    // Physical parts, in world space.
    tail: Vec<[Spring; 2]>, tail_aim: Vec<Vec2>, tail_q: Vec<Quat>, tail_base: (Vec3, Quat, Vec3, Vec3),
    soft: [Spring3; 3], soft_at: [(Vec3, Vec3); 3], mus: Vec<Spring>, mus_at: [(Vec3, Vec3); 4],
}

fn limb(i: usize) -> usize { LIMB0[i % 2] + if i < 2 { 0 } else { 5 } }
fn side(i: usize) -> f32 { if i % 2 == 0 { 1.0 } else { -1.0 } }

impl CatRig {
    pub fn new(shape: Shape, seed: u32) -> CatRig { let mut r = CatRig::build(&CAT, Rest::new(shape), shape, None, seed); r.fit_jaw(); r }
    /// A dog. Draw it with `dog.bin`; everything else works as for a cat.
    pub fn new_dog(shape: DogShape, seed: u32) -> CatRig {
        let mut r = CatRig::build(&DOG, shape.rest(), Shape { age: shape.age, build: shape.build }, Some(shape), seed);
        r.scale = shape.size(); r.frame.claws = 1.0; r.frame.pupil = 0.8; r.fit_jaw(); r
    }
    fn build(plan: &'static Plan, rest: Rest, shape: Shape, dog_shape: Option<DogShape>, seed: u32) -> CatRig {
        let s = |x: f32| Spring { x, v: 0.0 };
        let mut rng = Rng(seed.wrapping_mul(2654435761) | 1); rng.f(); rng.f();
        CatRig {
            plan, dog: DogSigns::default(), dog_shape, d: Default::default(), gl: Default::default(), shape, scale: 1.0, p: rest.head.clone(), q: vec![Quat::IDENTITY; BONE_COUNT], pos: Vec3::ZERO, rot: Quat::IDENTITY,
            frame: CatFrame { joints: vec![Affine3A::IDENTITY; BONE_COUNT], muscles: vec![0.0; plan.muscles.len()], lids: [1.0; 2], pupil: 0.3, ..Default::default() },
            footfalls: Vec::new(), local: vec![Quat::IDENTITY; BONE_COUNT], legs: Default::default(), last: None, time: rng.f() * 100.0,
            yaw: s(0.0), vel: Vec3::ZERO, acc: Vec3::ZERO, speed: 0.0, yaw_rate: 0.0,
            phase: rng.f(), off: [0.25, 0.75, 0.0, 0.5], freq: 1.0, duty: [0.65; 2], trot: 0.0, gallop: 0.0, moving: false,
            yh: rest.stand[0], yf: rest.stand[1], vh: 0.0, vf: 0.0, th: s(rest.stand[0]), tf: s(rest.stand[1]),
            pitch: 0.0, tuck_pelvis: s(0.0), flex: s(0.0), bend: s(0.0), sway: s(0.0), roll_h: s(0.0), roll_f: s(0.0), yaw_h: s(0.0), yaw_f: s(0.0), blade: [s(0.0); 2], mid: [0.0; 4],
            crouch: s(0.0), sit: s(0.0), loaf: s(0.0), sleep: s(0.0), tuck: [s(0.0); 2], climb: s(0.0), down: s(0.0), air: 0.0, arch: s(0.0), narrow: 0.0, charge: s(0.0), brace: 0.0, fall: 0.0, tail_floor: 0.0, terrain: [0.0; 2], air_time: 0.0,
            head_yaw: s(0.0), head_pitch: s(0.0), head_roll: s(0.0), neck: s(0.6), head_y: s(rest.head[SKULL].y), neck_bend: 0.0, jaw: 0.0, jaw_shut: plan.face.jaw_open, ears: [s(0.0); 2], ear_turn: [0.0; 2], gaze: Vec3::ZERO, eyes: Vec2::ZERO, blink: 1.0 + rng.f() * 4.0, flat: 0.0,
            act_w: 0.0, act_was: Act::None, fresh: true, sg: Signs::default(), sg_blink: s(0.0), tread: 0.0, breath: 0.0, sigh: 0.0, flick: [0.3, 0.6], burst: 0.0, shake: [0.0; 2], tail: vec![[Spring::default(); 2]; CAUDAL], tail_aim: vec![Vec2::ZERO; CAUDAL], tail_q: vec![Quat::IDENTITY; CAUDAL], tail_base: Default::default(), soft: Default::default(), soft_at: Default::default(), mus: vec![Spring::default(); plan.muscles.len()], mus_at: Default::default(),
            rng, rest,
        }
    }
    pub fn shape(&self) -> Shape { self.shape }
    /// Changes proportions, for a kitten that grows. Cheap enough to call every few seconds.
    pub fn set_shape(&mut self, s: Shape) {
        if s == self.shape { return; }
        self.shape = s;
        self.rest = if let Some(d) = &mut self.dog_shape { d.age = s.age; d.build = s.build; d.rest() } else { Rest::new(s) };
        self.fit_jaw();
    }
    /// How far the baked, open jaw turns until lip meets lip. A muzzle that is pressed shorter or drawn longer
    /// after baking changes that angle; with a fixed one, puppies and short-faced dogs would stand with an open mouth.
    fn fit_jaw(&mut self) {
        let b = &self.plan.bones; let o = b[MANDIBLE].head; let shut = b[SKULL].head + self.plan.face.lip;
        let wide = o + rx(self.plan.face.jaw_open) * (shut - o);
        let up = self.rest.warp[SKULL] * (self.morph(shut) - o); let low = self.rest.warp[MANDIBLE] * (self.morph(wide) - o);
        self.jaw_shut = (-low.y).atan2(low.z) - (-up.y).atan2(up.z);
    }
    pub fn dog_shape(&self) -> Option<DogShape> { self.dog_shape }
    /// Shapes a rest-pose point of the baked head to this animal's age and muzzle, before skinning.
    pub fn morph(&self, p: Vec3) -> Vec3 { match &self.dog_shape { Some(d) => d.morph(p), None => self.shape.morph(p) } }
    /// Eyeball in the rest pose: centre, axis and radius. It moves with the skull bone. `k`: 0 left, 1 right.
    pub fn eye(&self, k: usize) -> (Vec3, Vec3, f32) { let f = &self.plan.face; (f.eye[k], f.eye_axis[k], f.eye_r * self.dog_shape.map_or(self.shape.eye_scale(), |d| d.eye_scale())) }

    /// Moves the cat on by `dt` seconds. `ground(x, z, y)` is the height of the surface under a
    /// world point, looking down from about `y`.
    pub fn update(&mut self, s: &CatPose, dt: f32, ground: &dyn Fn(f32, f32, f32) -> f32) {
        self.footfalls.clear();
        let dt = dt.clamp(1e-4, 0.1);
        let from = match self.last.take() { Some(l) if l.pos.distance(s.pos) < 2.0 => l, _ => { self.reset(s, ground); s.clone() } };
        let n = (dt / STEP).ceil().max(1.0);
        let dyaw = wrap(s.yaw - from.yaw);
        for (k, z) in [(0, 0.115), (1, -0.125)] {
            let f = ry(s.yaw) * Vec3::Z * self.scale; let mut sum = 0.0;
            for j in 0..7 { let q = s.pos + f * (z + (j as f32 - 3.0) * 0.045); let y = ground(q.x, q.z, s.pos.y); sum += if (y - s.pos.y).abs() > 0.40 * self.scale { s.pos.y } else { y }; }
            self.terrain[k] = sum / 7.0;
        }
        // A ledge or a stair is one jump in the simulation; the body then takes its own time.
        for i in 1..=n as usize {
            let t = i as f32 / n;
            let mut m = s.clone();
            m.pos = from.pos.lerp(s.pos, t); m.yaw = from.yaw + dyaw * t; m.vel = from.vel.lerp(s.vel, t); m.roll = if s.mode == Mode::Air && from.mode == Mode::Air { mix(from.roll, s.roll, t) } else { s.roll };
            if s.act == from.act && s.act_t > from.act_t { m.act_t = mix(from.act_t, s.act_t, t); }
            self.step(&m, dt / n, ground);
        }
        self.last = Some(s.clone());
        self.write(s);
    }

    fn reset(&mut self, s: &CatPose, ground: &dyn Fn(f32, f32, f32) -> f32) {
        self.yaw = Spring { x: s.yaw, v: 0.0 }; self.pos = s.pos; self.rot = ry(s.yaw); self.vel = Vec3::ZERO; self.acc = Vec3::ZERO;
        let climb = if s.mode == Mode::Climb { 1.0 } else { 0.0 };
        self.climb = Spring { x: climb, v: 0.0 }; if climb > 0.0 { self.rot = Quat::from_mat3(&frame(s.yaw, s.wall, 1.0)); }
        self.yh = self.rest.stand[0]; self.yf = self.rest.stand[1]; self.vh = 0.0; self.vf = 0.0; self.th.x = self.yh; self.tf.x = self.yf;
        for i in 0..4 {
            let z = self.rest.head[limb(i) + if i < 2 { 4 } else { 3 }].z;
            self.mid[i] = z;
            let mut w = self.world(vec3(side(i) * 0.034, 0.0, z)); if climb == 0.0 { w.y = ground(w.x, w.z, s.pos.y); }
            self.legs[i] = Leg { pos: w, from: w, planted: s.mode != Mode::Air, since: 1.0, load: 1.0, s: 1.0, loc: self.local(w) + Vec3::Y * PAW_H, reach: 0.9, ..Default::default() };
        }
        self.p.copy_from_slice(&self.rest.head); self.q.fill(Quat::IDENTITY);
        for t in &mut self.tail { *t = Default::default(); } self.tail_base = Default::default();
        self.soft = Default::default(); self.soft_at = Default::default(); self.mus_at = Default::default(); self.air_time = 0.0; self.last = None;
    }
    fn world(&self, l: Vec3) -> Vec3 { self.pos + self.rot * l * self.scale }
    fn local(&self, w: Vec3) -> Vec3 { self.rot.inverse() * (w - self.pos) / self.scale }

    fn step(&mut self, s: &CatPose, h: f32, ground: &dyn Fn(f32, f32, f32) -> f32) {
        self.glam_restore(); self.time += h;
        let (t, sc) = (self.time, self.scale);
        let (gnd, airborne, climbing, downed) = (s.mode == Mode::Ground, s.mode == Mode::Air, s.mode == Mode::Climb, s.mode == Mode::Down);
        // ---------- body frame ----------
        // The whole cat turns a little later than its heading; the front leads and the spine bends.
        let lead = wrap(s.yaw - self.yaw.x);
        self.yaw.step(self.yaw.x + lead, mix(3.2, 5.0, self.gallop), 1.0, 0.0, h);
        self.yaw_rate = damp(self.yaw_rate, self.yaw.v.clamp(-12.0, 12.0), 30.0, h);
        self.climb.step(climbing as u8 as f32, 2.6, 1.0, 0.0, h);
        let climb = sat(self.climb.x);
        let old = self.pos; self.pos = s.pos;
        let q = Quat::from_mat3(&frame(self.yaw.x, s.wall, climb));
        self.rot = q.normalize();
        let inv = self.rot.inverse();
        let up = self.rot * Vec3::Y;
        // The hips and withers keep their height in the world when the ground under the root jumps.
        let rise = (self.pos - old).dot(up) / sc;
        if airborne { self.th.x = self.yh; self.tf.x = self.yf; } else { self.yh -= rise; self.yf -= rise; self.head_y.x -= rise; self.th.x -= rise; self.tf.x -= rise; self.tail_floor -= rise; }
        let lv = inv * s.vel / sc;
        let a = (lv - self.vel) / h; self.vel = lv;
        self.acc = self.acc.lerp(a.clamp_length_max(40.0), 1.0 - (-14.0 * h).exp());
        let planar = vec2(lv.x, lv.z).length();
        self.speed = damp(self.speed, planar, 18.0, h);
        let v = self.speed;
        // Dynamic similarity: short legs step faster at the same speed.
        let leg = (self.rest.leg * sc).max(0.1); let vv = v * sc / leg.sqrt(); let rate = 1.0 / leg.sqrt();
        let wob = 1.0 - sat(self.shape.age * 1.6); // young kittens are unsteady

        // ---------- posture ----------
        self.dog_signs(s, h); let (dg, hb) = (self.d.s, &self.plan.habits); let bark = self.bark(s);
        let still = v < 0.1 && gnd;
        self.crouch.step(if dg.cower > 0.0 { s.crouch.max(0.85 * dg.cower) } else { s.crouch }, 2.2, 1.0, 0.0, h); self.charge.step(s.charge, 3.0, 1.0, 0.0, h);
        let groom = s.act == Act::Groom && still;
        let want = |p: bool| if still && p { 1.0 } else { 0.0 };
        self.sit.step(want(s.posture == Posture::Sit || (groom && s.posture == Posture::Stand)), if still { 0.95 } else { 1.8 }, 1.0, 0.0, h);
        self.loaf.step(want(matches!(s.posture, Posture::Loaf | Posture::Sleep)), if still { 0.8 } else { 1.8 }, 1.0, 0.0, h);
        self.sleep.step(want(s.posture == Posture::Sleep) * smooth((self.loaf.x - 0.7) / 0.25), if still { 0.5 } else { 2.0 }, 1.0, 0.0, h);
        for i in 0..2 { let g = if self.loaf.x > 0.72 + i as f32 * 0.2 && s.posture == Posture::Loaf && still && self.sg.knead < 0.15 && !hb.sphinx { 1.0 } else { 0.0 }; self.tuck[i].step(g, if g > 0.0 { 1.0 } else if still { 1.3 } else { 2.0 }, 1.0, 0.0, h); }
        self.arch.step(if still && !hb.sphinx { (s.fear * 0.85).max(if s.act == Act::Hiss { 0.8 } else { 0.0 }) } else { 0.0 }, 1.8, 0.8, 0.0, h);
        self.down.step(downed as u8 as f32, 1.7, 1.0, 0.0, h);
        self.air = damp(self.air, airborne as u8 as f32, if airborne { 16.0 } else { 22.0 }, h);
        if airborne { self.air_time += h; } else if self.air_time > 0.0 { self.brace = 1.0; self.air_time = 0.0; if gnd { self.vh = self.fall; self.vf = self.fall; } }
        if airborne { self.fall = lv.y.clamp(-7.0, 0.0); }
        self.brace = damp(self.brace, 0.0, 5.0, h);
        let (crouch, sit, loaf, sleep, arch, charge) = (self.crouch.x, sat(self.sit.x), sat(self.loaf.x), sat(self.sleep.x), self.arch.x, self.charge.x);
        let rest_w = sit.max(loaf);
        if s.act != self.act_was { self.act_was = s.act; self.act_w = 0.0; }
        self.act_w = damp(self.act_w, 1.0, 14.0, h);
        let (aw, at) = (self.act_w, s.act_t.clamp(0.0, 1.0)); let aw = aw * smooth(at * 6.0) * smooth((1.0 - at) * 5.0);
        let act = |a: Act| if s.act == a { aw } else { 0.0 };

        // ---------- signs of feeling ----------
        let (w, g) = (s.signs, &mut self.sg);
        for (x, to, k) in [(&mut g.knead, w.knead, 4.0), (&mut g.whiskers, w.whiskers, 9.0), (&mut g.twitch, w.twitch, 10.0), (&mut g.ears_back, w.ears_back, 8.0), (&mut g.away, w.away, 7.0), (&mut g.floor, w.floor, 5.0), (&mut g.hold, w.hold, 7.0), (&mut g.bump, w.bump, 6.0), (&mut g.lick, w.lick, 5.0), (&mut g.lean, w.lean, 3.0)] { *x = damp(*x, to.clamp(-1.0, 1.0), k, h); }
        self.sg_blink.step(sat(w.blink), 1.5, 1.0, 0.0, h);
        if !still { g.knead = damp(g.knead, 0.0, 12.0, h); }
        let sg = *g; let knead = sat(sg.knead);
        // Each paw presses for a little more than half the time; the rhythm wanders.
        self.tread += h * (0.92 + 0.10 * (t * 0.37).sin());

        // ---------- gait ----------
        let was = self.moving;
        self.moving = v > if was { 0.06 } else { 0.1 } && (gnd || climbing);
        let g_on = !climbing && vv > if self.gallop > 0.5 { 2.8 } else { 3.2 };
        let t_on = !climbing && vv > if self.trot > 0.5 { 0.95 } else { 1.12 };
        self.gallop = damp(self.gallop, g_on as u8 as f32, 6.0, h); self.trot = damp(self.trot, t_on as u8 as f32, 6.0, h);
        let (gal, trot) = (self.gallop, self.trot * (1.0 - self.gallop));
        let walk = 1.0 - self.trot;
        let stalk = sat(crouch) * walk;
        let f = if climbing { 1.5 + vv * 1.3 } else { mix(mix(0.62 + 1.30 * vv, 1.95 + 0.42 * (vv - 1.0).max(0.0), self.trot), 2.95 + 0.14 * vv, gal) };
        self.freq = f * rate * (1.0 + wob * 0.12);
        let stride = v / self.freq;
        let ideal = if climbing { 0.62 } else { mix(mix((0.72 - 0.15 * vv).clamp(0.57, 0.7) + stalk * 0.06, 0.46, self.trot), 0.32, gal) };
        let reach = [mix(0.255, 0.265, gal), mix(0.27, 0.30, gal)].map(|r| r * hb.stride * self.rest.leg * (1.0 - 0.18 * crouch));
        for i in 0..2 { self.duty[i] = damp(self.duty[i], ideal.min(reach[i] / stride.max(0.01)).max(0.13), 10.0, h); }
        // Footfall order LF RF LH RH. Crouching evens the spacing out (Bishop et al. 2008).
        let lat = 0.19 + stalk * 0.06;
        let goal = if climbing || (self.trot > 0.5 && gal < 0.5) { [0.5, 0.0, 0.0, 0.5] } else if gal > 0.5 { [0.56, 0.44, 0.0, 0.11] } else { [lat, lat + 0.5, 0.0, 0.5] };
        for i in 0..4 { let d = wrap1(goal[i] - self.off[i]); self.off[i] += (d * 7.0).clamp(-1.6, 1.6) * h; }
        if self.moving {
            if !was { // set off with the hind paw that is furthest back
                let k = if self.legs[2].loc.z < self.legs[3].loc.z { 2 } else { 3 };
                self.phase = self.off[k] + self.duty[1] - 0.02;
                for i in 0..4 { let x = (self.phase - self.off[i]).rem_euclid(1.0); let d = self.duty[i / 2]; self.legs[i].lp = if x > d && i != k { d * 0.8 } else { x }; }
            }
            self.phase = (self.phase + self.freq * h).rem_euclid(1.0);
        }

        // ---------- paws ----------
        let was_yaw = self.yaw_rate;
        let heading = Vec3::new(lv.x, 0.0, lv.z);
        let ledge = gnd && { let probe = |x: f32| { let w = self.world(vec3(x, 0.0, 0.0)); ground(w.x, w.z, s.pos.y) < s.pos.y - 0.12 * sc }; probe(0.085) && probe(-0.085) };
        self.narrow = damp(self.narrow, ledge as u8 as f32, 8.0, h);
        let free_goal = if airborne || downed { 1.0 } else { 0.0 };
        let mut airborne_legs = self.legs.iter().filter(|l| !l.planted).count();
        // How the paws stand under shoulders and hips.
        let wide = mix(mix(0.034, 0.026, if self.moving { walk } else { 0.0 }), 0.020, self.trot) * mix(1.0, 0.4, self.narrow) * (1.0 + 0.35 * climb + 0.3 * stalk + wob * 0.35 + 0.25 * loaf);
        let fore_z = hb.fore_z + if hb.sphinx { loaf * 0.060 + dg.bow * 0.115 + dg.growl * 0.010 - dg.cower * 0.010 } else { 0.0 } - sit * 0.016 - arch * 0.040 + climb * 0.150 + stalk * 0.012 + self.brace * 0.02 + act(Act::Eat) * 0.03 + loaf * 0.05 - gal * 0.004;
        let hind_z = hb.hind_z + dg.cower * 0.030 + dg.rear * 0.010 + smooth(sit * 2.4) * 0.086 + arch * 0.075 + loaf * 0.058 - climb * 0.080 + charge * 0.03 + crouch * 0.012;
        let calm = if rest_w > 0.02 && rest_w < 0.98 { 0.014 } else { 0.030 };
        for i in 0..4 {
            let (sd, fore) = (side(i), i < 2);
            let root = if fore { self.p[limb(i) + 1] } else { self.p[limb(i)] };
            let nominal = root.z + (if fore { fore_z } else { hind_z }) * self.rest.leg;
            self.mid[i] = damp(self.mid[i], nominal.clamp(-0.32, 0.32), 7.0, h);
            let duty = self.duty[i / 2];
            let lame = sat(s.limp[i]);
            // Each leg is its own clock, held in step with the others.
            let pull = if self.moving { let e = wrap1(self.phase - self.off[i] - self.legs[i].lp); (1.0 + e * 4.0).clamp(0.5, 1.7) } else { 0.0 };
            let hz = self.freq * pull;
            let neutral = vec3(sd * wide, 0.0, self.mid[i]);
            let l = &self.legs[i];
            let stand = self.pos + self.rot * neutral * sc;
            let err = self.local(l.pos) - neutral; let err = vec2(err.x, err.z).length();
            let mut lift = false; let mut land = false;
            let (mut lp, mut sw) = (l.lp, l.s);
            if self.moving {
                lp += hz * h;
                if l.planted {
                    let d = duty * (1.0 - lame * 0.35);
                    let other = &self.legs[i ^ 1]; let alone = self.gallop < 0.5 && (self.trot < 0.5 || other.s < 0.6) && !climbing && !other.planted && l.reach < 1.0 - 0.02 * self.trot;
                    if alone { lp = lp.min(d); }
                    else if (lp >= d && lp < 1.0 - (1.0 - d) * 0.3) || (l.reach + l.pull * 1.5 > 1.0 && lp > d * 0.45) || (l.reach + l.pull > 1.015 && lp > d * 0.12) || l.reach > 1.05 { lift = true; lp = lp.max(d); }
                    if lp >= 1.0 { lp -= 1.0; }
                } else {
                    // Nothing else holds this end up: put the paw down now.
                    let rush = if self.gallop < 0.5 && !climbing && !self.legs[i ^ 1].planted && l.s > 0.5 { 1.7 } else { 1.0 };
                    lp += hz * h * (rush - 1.0); let hz = hz * rush;
                    let left = (1.0 - lp).max(1e-3);
                    sw += hz * h * (1.0 - sw) / left;
                    if lp >= 1.0 { lp -= 1.0; land = true; }
                }
            } else {
                lp = duty * 0.5;
                if l.planted {
                    let partner = !self.legs[i ^ 1].planted;
                    let busy = if self.yaw_rate.abs() > 1.2 || (rest_w > 0.02 && rest_w < 0.98) { 2 } else { 1 };
                    if gnd && ((err > calm && !partner && airborne_legs < busy && l.since > 0.05) || l.reach > if dg.shake > 0.02 { 1.03 } else { 0.995 }) { lift = true; }
                } else { sw += h / mix(0.24, 0.15, sat(self.yaw_rate.abs() / 3.0).max(bell(rest_w))) ; land = sw >= 1.0; }
            }
            let free = l.free;
            let l = &mut self.legs[i];
            l.lp = lp; l.s = sw.min(1.0); l.since += h;
            if free_goal > 0.0 && l.planted {
                // Taking off: hold the ground until the leg is straight.
                if downed || l.reach > 0.965 || self.air_time > 0.12 { l.planted = false; l.s = 1.0; }
            } else if free_goal == 0.0 && !l.planted && free > 0.0 {
                // Landing: forepaws reach down first, the hind paws follow.
                l.free = 0.0; l.from = self.pos + self.rot * (l.loc - Vec3::Y * PAW_H) * sc; l.s = if climbing { 0.35 } else if fore { 0.85 } else { 0.6 }; l.lp = mix(duty, 1.0, l.s); l.s0 = l.s; l.from_b = self.rot.inverse() * (l.from - self.pos) / sc; l.arc = 0.0; l.clear = 0.0; l.aim = l.from.y;
                // A forepaw that already touches stays where it came down.
                let y = ground(l.from.x, l.from.z, s.pos.y + 0.05 * sc);
                if fore && !climbing && (l.from.y - y).abs() < 0.06 * sc { l.planted = true; l.s = 1.0; l.lp = 0.0; l.since = 0.0; l.pos = l.from; l.pos.y = y; l.yaw = self.yaw.x; self.footfalls.push(Footfall { limb: i, pos: l.pos, speed: -self.fall }); continue; }
            } else if lift { l.planted = false; l.s = 0.0; l.s0 = 0.0; l.clear = 0.0; l.aim = l.pos.y; l.from = l.pos; l.from_b = self.rot.inverse() * (l.pos - self.pos) / sc; airborne_legs += 1; }
            if free_goal > 0.0 && !l.planted { l.free = (l.free + h / 0.09).min(1.0); continue; }
            if l.planted { l.ground = inv.mul_vec3(l.pos - self.pos).y / sc; continue; }
            // Where this paw will come down: under its shoulder at mid-stance.
            let l = &self.legs[i];
            let (wait, hold) = if self.moving { (if land { 0.0 } else { 1.0 - l.lp } / self.freq, (duty / self.freq).min(reach[i / 2] / v.max(0.05))) } else { ((1.0 - l.s) * 0.2, 0.0) };
            let ahead = heading * (wait + hold * 0.5);
            let swing_turn = ry((was_yaw * (wait + hold * 0.5)).clamp(-0.8, 0.8));
            let mut goal = self.pos + self.rot * (swing_turn * neutral + ahead) * sc;
            if climb < 0.5 {
                let mut y = ground(goal.x, goal.z, s.pos.y);
                if (y - s.pos.y).abs() > 0.37 * sc { let safe = ground(stand.x, stand.z, s.pos.y); if (safe - s.pos.y).abs() < 0.37 * sc { goal.x = stand.x; goal.z = stand.z; y = safe; } else { y = s.pos.y; } }
                goal.y = y;
                // Whole paw on the tread: not half over an edge.
                let fw = self.rot * Vec3::Z * 0.042 * sc;
                let (a, b) = (ground(goal.x + fw.x, goal.z + fw.z, s.pos.y), ground(goal.x - fw.x * 0.6, goal.z - fw.z * 0.6, s.pos.y));
                if (a - y).abs() > 0.045 * sc { goal -= fw; } else if (b - y).abs() > 0.045 * sc { goal += fw * 0.6; }
            } else { let g = self.local(goal); goal = self.pos + self.rot * vec3(g.x, 0.0, g.z) * sc; }
            let to_b = neutral + heading * (hold * 0.5); 
            let l = &mut self.legs[i];
            if was != self.moving && l.s > l.s0 { l.s0 = l.s.min(0.95); l.from = l.pos - up * l.arc * sc; l.from_b = self.rot.inverse() * (l.from - self.pos) / sc; }
            let e = sat((l.s - l.s0) / (1.0 - l.s0).max(1e-3)); let k = e * e * e * (10.0 - 15.0 * e + 6.0 * e * e); let k = mix(k, smooth(e), 0.5);
            let mut p = l.from.lerp(goal, k);
            if self.moving {
                // Seen from the body: the paw leaves going backwards with the ground, swings forward,
                // and is already moving back when it lands. In a gallop only partly so.
                let time = (1.0 - duty) / self.freq * (1.0 - l.s0); let (a, b) = (vec2(l.from_b.x, l.from_b.z), vec2(to_b.x, to_b.z));
                let back = (-vec2(heading.x, heading.z) * time).clamp_length_max((b - a).length() * 0.8);
                let (e2, e3) = (e * e, e * e * e);
                let q = a * (2.0 * e3 - 3.0 * e2 + 1.0) + back * (e3 - 2.0 * e2 + e) + b * (3.0 * e2 - 2.0 * e3) + back * (e3 - e2);
                p = self.pos + self.rot * vec3(q.x, mix(l.from_b.y, to_b.y, k), q.y) * sc;
            }
            if climb < 0.5 { // go up before going forward over a step, and down after
                l.aim = damp(l.aim, goal.y, mix(18.0, 60.0, e), h);
                let up = l.aim - l.from.y; let ky = if up > 0.0 { smooth(e * 1.7) } else { smooth((e - 0.35) / 0.65) }; p.y = l.from.y + up * ky;
                let fw = self.rot * Vec3::Z * 0.045 * sc;
                let over = ground(p.x, p.z, s.pos.y).max(ground(p.x + fw.x, p.z + fw.z, s.pos.y)).min(s.pos.y + 0.37 * sc) - p.y;
                l.clear = damp(l.clear, over.max(0.0), 35.0, h); p.y += l.clear;
            }
            let far = sat(l.from.distance(goal) / sc / 0.12);
            let high = (if fore { mix(mix(0.030, 0.040, trot), 0.055, gal) + stalk * 0.012 } else { mix(mix(0.020, 0.034, trot), 0.050, gal) + stalk * 0.008 }) * mix(0.45, 1.0, far) * mix(1.0, 0.5, climb) * self.rest.leg * (1.0 + wob * 0.4);
            let e = l.s; let arc = (PI * e.powf(0.85)).sin().max(0.0).powf(1.2) * high;
            l.arc = arc; l.pos = p + up * arc * sc;
            if land { l.planted = true; l.s = 1.0; l.since = 0.0; l.pos = goal; l.ground = inv.mul_vec3(goal - self.pos).y / sc; self.footfalls.push(Footfall { limb: i, pos: goal, speed: v }); }
        }
        // Load: ramps in at touch-down and out before lift-off.
        for i in 0..4 {
            let duty = self.duty[i / 2]; let lame = sat(s.limp[i]);
            let l = &mut self.legs[i];
            let goal = if !l.planted { 0.0 } else if self.moving { let u = sat(l.lp / duty); smooth(u / 0.18).max(if was { 0.0 } else { l.load }) * smooth((1.0 - u) / 0.22) } else { smooth(l.since / 0.10) } * (1.0 - 0.75 * lame) * if s.act == Act::Mark { 1.0 } else if i < 2 && knead > 0.002 && matches!(s.act, Act::None) { 1.0 + 0.3 * knead * (self.tread * TAU).sin() * if i == 0 { 1.0 } else { -1.0 } } else { 1.0 - l.busy };
            l.load = if goal > l.load { damp(l.load, goal, 60.0, h) } else { damp(l.load, goal, 45.0, h) };
        }

        // ---------- height: gravity against leg forces ----------
        let (rh, rf) = (self.rest.stand[0], self.rest.stand[1]); let lg = self.rest.leg;
        let low = crouch * 0.072 * lg;
        // Breath: held, it stops with the chest half full; then comes a sigh.
        let hold = sat(sg.hold); self.breath += h * mix(1.7, 3.2, sat(v * 0.3)) * mix(1.0, 0.7, sleep) * (1.0 - hold) * (1.0 + 0.5 * self.sigh);
        self.sigh = if hold > 0.6 { damp(self.sigh, 1.0, 1.5, h) } else { damp(self.sigh, 0.0, 0.5, h) };
        self.breath += h * dg.pant * 14.0;
        let breathe = mix(self.breath.sin() * (1.0 + 1.2 * self.sigh * (1.0 - hold)), 0.8, hold);
        let going = smooth(v / 0.4) * (1.0 - sat(crouch)) * lg;
        let mut gh = rh - low * 0.94 - charge * 0.040 * lg - 0.008 * going - 0.004 * self.trot - gal * 0.008;
        let mut gf = rf - low * 1.05 - charge * 0.030 * lg - 0.008 * going - 0.004 * self.trot - gal * 0.008;
        let stout = if hb.sphinx { self.rest.warp[LIMB0[0] + 5].x_axis.x.max(1.0) + (1.0 - lg).max(0.0) * 1.0 } else { 1.0 };
        gh = mix(gh, stout * hb.sit * lg.max(0.85), sit); gf = mix(gf, rf + 0.004, sit);
        gh = mix(gh, stout * hb.lie[0] * lg.max(0.9), loaf); gf = mix(gf, hb.lie[1] * lg.max(0.9), loaf);
        gh = mix(gh, stout * hb.sleep[0], sleep); gf = mix(gf, hb.sleep[1], sleep);
        if hb.sphinx { gh += (dg.bow * 0.004 - dg.cower * 0.016 - dg.rear * 0.012) * lg; gf = mix(gf, 0.128, dg.bow * (1.0 - loaf)) - (dg.sniff * 0.052 * (1.0 - loaf) + dg.cower * 0.006 - dg.growl * 0.002) * lg + bark * 0.016 + dg.rear * 0.165; }
        gh += arch * 0.030 - act(Act::SwipeL).max(act(Act::SwipeR)) * 0.014 - act(Act::Hit) * 0.015;
        gf += arch * 0.004 + act(Act::SwipeL).max(act(Act::SwipeR)) * 0.006 - act(Act::Eat) * 0.030 - act(Act::Hit) * 0.03 + act(Act::Bite) * 0.004 - self.brace * 0.018;
        // Kneading, the weight sinks onto one forepaw after the other. A head bump leans in.
        gf -= (knead * (0.008 + 0.004 * (self.tread * TAU * 2.0).cos()) + sg.bump * 0.010 + sg.lick * 0.004 + sat(sg.floor) * 0.006).min(0.018) * (1.0 - 0.8 * loaf) * lg;
        let hang = 0.132 * lg; gh = mix(gh, hang + 0.006, climb); gf = mix(gf, hang - 0.012, climb);
        let (uf, uh) = if gnd { let f = |y: f32| ((y - s.pos.y) / sc).clamp(-0.25, 0.25); (f(self.terrain[0]), f(self.terrain[1])) } else { (0.0, 0.0) };
        // A paw drawn up close under the hip or shoulder, on its way to a higher step, lifts that end.
        let cramped = |a: usize| (a..a + 2).map(|i| { let l = &self.legs[i]; if l.planted || l.free > 0.0 || l.busy > 0.0 { 0.0 } else { (0.46 - l.reach).max(0.0) * bell(l.s) } }).fold(0.0, f32::max) * 0.40 * lg * walk * (1.0 - sat(crouch)) * (1.0 - rest_w) * gnd as u8 as f32;
        let (uf, uh) = (uf + cramped(0), uh + cramped(2));
        self.tail_floor = damp(self.tail_floor, if gnd { self.legs[2].ground.min(self.legs[3].ground).min(0.0) } else { -0.5 }, if gnd { 14.0 } else { 6.0 }, h);
        self.tf.step(gf + uf, 5.5, 1.0, 0.0, h); self.th.step(gh + uh, 5.5, 1.0, 0.0, h);
        // Falling, the legs reach for the ground, so the trunk rides higher over the paws.
        let down_reach = mix(0.90, 1.0, smooth((-lv.y - 0.4) / 2.0));
        // In the air the trunk pitches along its path: up on the way up, nose down before landing.
        let tilt = self.air * (lv.y.clamp(-4.5, 4.0) * 0.085).clamp(-0.36, 0.42) * smooth(self.air_time / 0.08 + 0.3);
        let pair = [self.legs[0].load + self.legs[1].load, self.legs[2].load + self.legs[3].load];
        for (hind, y, vy, goal, gv) in [(true, &mut self.yh, &mut self.vh, self.th.x, self.th.v), (false, &mut self.yf, &mut self.vf, self.tf.x, self.tf.v)] {
            let (a, b, duty) = if hind { (2, 3, self.duty[1]) } else { (0, 1, self.duty[0]) };
            let load = self.legs[a].load + self.legs[b].load;
            let held = self.climb.x > 0.4 || airborne || downed || rest_w > 0.97 || (!hind && dg.rear > 0.03);
            if self.brace > 0.03 && gnd && rest_w < 0.5 {
                // A landing: critically damped, just stiff enough to stop within the length of the legs.
                let w = (-self.fall / (std::f32::consts::E * 0.105 * lg)).max(9.0);
                let e = goal - *y; *vy += h * (w * w * e - 2.0 * w * *vy);
            } else if held {
                let (goal, k) = if airborne { ((if hind { rh * down_reach - 0.13 * tilt } else { rf * down_reach + 0.13 * tilt }), 26.0f32) } else if downed { (0.094, 12.0) } else { (goal, 20.0) };
                *vy += h * (k * k * (goal - *y) - 2.0 * k * *vy); *vy /= 1.0 + h * 2.0;
            } else {
                let mean = if self.moving { 2.0 * duty * 0.80 } else { 2.0 };
                let e = goal - *y;
                // Stiffer when pressed deep, so that a hard landing never reaches the ground.
                let w = mix(2.3, 2.9, self.trot) * TAU * rate.min(1.6); let k = w * w * (1.0 + (e / 0.05).max(0.0).powi(2) * mix(1.0, 0.4, self.brace));
                let c = 2.0 * mix(mix(0.62, 0.85, self.brace.max(rest_w)), 1.15, smooth((*vy - gv) * 4.0)) * w; // legs do not throw the body
                // In fast gaits muscles and tendons of the back carry part of the bounce.
                let soft = mix(mix(1.0, 0.45, self.trot), 0.30, gal);
                // A leg that stands alone takes the weight of its partner.
                let push = mix((load / mean.max(0.15)).min(3.0), 1.0, 0.65 * walk * smooth(load / 0.35));
                // The trunk is a beam: for a moment one pair of legs can hold up the other end.
                let beam = if self.moving { 0.85 * smooth(pair[!hind as usize] / 0.6) * (1.0 - gal) } else { 0.0 };
                let push = push.max(beam);
                let mut f = G * soft * push + (k * e - c * (*vy - gv)) * mix((load / mean.max(0.6)).min(1.6), 1.0, 0.65 * walk * smooth(load / 0.35)).max(beam) * 0.9;
                let w2 = 1.6 * TAU; f += (w2 * w2 * e - 2.0 * w2 * (*vy - gv)) * self.trot;
                // Belly and rump carry the cat when it lies or sits.
                let seat = if hind { rest_w } else { loaf }; f = mix(f, G + 220.0 * e - 26.0 * *vy, seat * 0.9);
                *vy += h * (f.max(0.0) - G * soft);
                if *vy < -6.0 { *vy = -6.0; }
            }
            *y += *vy * h;
            // A leg that stands is a rod at most: the body sinks when both ends of the step are far out.
            if !held && *vy > -3.0 {
                for i in [a, b] { let l = &self.legs[i]; if l.planted && l.load > 0.15 && l.reach > 0.97 && l.span.x < 0.62 * l.span.z && l.ground > if hind { uh } else { uf } - 0.03 {
                    let over = (l.span.y - ((0.97 * l.span.z).powi(2) - l.span.x.powi(2)).sqrt()).max(0.0) * l.load; *y -= (over * (1.0 - (-50.0 * h).exp())).min(0.35 * h); *vy = vy.clamp(-0.35, 0.05_f32.max(gv));
                } }
            }
            let base = if gnd { if hind { uh } else { uf } } else { 0.0 }; let floor = 0.052 + base.min(0.0); if *y < floor { *y = floor; *vy = vy.max(0.0); }
            let ceil = 0.36 * lg.max(0.8) + base.max(0.0) + if hind { 0.0 } else { dg.rear * 0.14 }; if *y > ceil { *y = ceil; *vy = vy.min(0.0); }
        }

        // ---------- trunk ----------
        let ph = self.phase * TAU;
        let (ll, lr) = (|a: usize| self.legs[a].load, |a: usize| self.legs[a + 1].load);
        let lean = |a: usize| (ll(a) - lr(a)) / (ll(a) + lr(a)).max(0.7);
        let (df, dh) = (self.legs[0].loc.z - self.legs[1].loc.z, self.legs[2].loc.z - self.legs[3].loc.z);
        let up_w = (1.0 - rest_w) * (1.0 - self.air) * (1.0 - self.down.x);
        // The unloaded side sinks, the hip of the leading leg goes with it.
        self.roll_h.step(lean(2) * mix(0.075, 0.035, self.trot) * up_w * (1.0 - gal) - self.yaw_rate * v * 0.010 * up_w - sg.lean * 0.055, 3.2, 0.8, 0.0, h);
        self.roll_f.step(lean(0) * mix(0.055, 0.025, self.trot) * up_w * (1.0 - gal) - self.yaw_rate * v * 0.014 * up_w - sg.lean * 0.10 + knead * 0.045 * (self.tread * TAU).sin(), 3.2, 0.8, 0.0, h);
        self.yaw_h.step((-dh * 1.05).clamp(-0.2, 0.2) * up_w * (1.0 - gal * 0.7) + if dg.wag > 0.0 { self.wag() * 0.13 * smooth((dg.wag - 0.35) / 0.65) * (1.0 - gal) } else { 0.0 }, 4.0, 0.9, 0.0, h);
        self.yaw_f.step((-df * 0.62).clamp(-0.13, 0.13) * up_w * (1.0 - gal * 0.7), 4.0, 0.9, 0.0, h);
        let idle = (t * 0.41).sin() * 0.6 + (t * 0.23 + 1.0).sin() * 0.4;
        self.sway.step(((lean(0) + lean(2)) * 0.5 * mix(0.010, 0.003, self.trot) * (1.0 - self.narrow * 0.7) + if self.moving { 0.0 } else { idle * 0.004 } + wob * (t * 5.0).sin() * 0.004) * up_w + sg.lean * 0.020 + knead * 0.004 * (self.tread * TAU).sin(), 1.8, 0.8, 0.0, h);
        let run = (vv / 6.0).clamp(0.45, 1.0);
        let coil = gal * run * (0.06 + 0.46 * (ph - 0.94 * TAU).cos());
        let x = sat(s.roll.abs() / PI); let twist_arch = bell(x) * 0.7 * self.air;
        let mut fg = coil + charge * 0.42 + arch * 1.45 + loaf * 0.42 + sit * 0.62 - crouch * 0.04 + twist_arch + act(Act::Hit) * 0.3 + sleep * 0.30 * hb.curl_up + sat(self.down.x) * 0.34;
        fg += self.air * (smooth(-lv.y / 3.0 + 0.2) * 0.30 - smooth(lv.y / 2.5) * 0.36);
        // Under load the back gives a little; the abdominals pull it round when the legs push.
        let give = (self.vh + self.vf) * 0.5;
        if hb.sphinx { fg += dg.cower * 0.62 - bark * 0.20 + dg.bow * -0.25; }
        self.flex.step(fg * hb.flex, mix(4.5, 8.0, gal), 0.75, give * -14.0 * up_w, h);
        let turning = hb.bend * (lead * 0.75 + self.yaw_rate * 0.055).clamp(-0.75, 0.75) * (1.0 - climb);
        self.bend.step(turning, 3.4, 0.9, 0.0, h);
        let (flex, bend) = (self.flex.x, self.bend.x);
        let curl = sleep * hb.curl_up;
        for q in &mut self.local { *q = Quat::IDENTITY; }
        const LW: [f32; 7] = [0.10, 0.14, 0.16, 0.16, 0.14, 0.11, 0.08];
        let (yaw_h, yaw_f) = (self.yaw_h.x, self.yaw_f.x);
        let side_bend = bend + yaw_f - yaw_h + curl * 1.5;
        for (k, b) in LUMBAR.enumerate() { self.local[b] = ry(side_bend * 0.085) * rx(flex * LW[k]); }
        for (k, b) in THORAX.enumerate() {
            let fx = if k < 4 { flex * 0.0275 } else { sit * 0.012 - loaf * 0.012 - arch * 0.028 };
            self.local[b] = ry(side_bend * 0.031) * rx(fx);
        }
        // Pelvic pitch such that the withers sit where the forelegs carry them.
        let ha = |i: usize| { let l = &self.legs[i]; let hip = self.p[limb(i)]; (l.loc.z - hip.z).atan2((hip.y - l.loc.y).max(0.06)) };
        self.tuck_pelvis.step((-(ha(2) + ha(3)) * 0.5 * mix(0.25, 0.42, gal)).clamp(-0.35, 0.40) * up_w, 7.0, 0.9, 0.0, h);
        let ls = self.tuck_pelvis.x; self.local[1] *= rx(-ls * 0.6); self.local[2] *= rx(-ls * 0.4);
        for _ in 0..3 {
            self.q[SACRUM] = ry(yaw_h - bend * 0.45 - curl * 0.75) * rx(self.pitch + ls);
            self.p[SACRUM] = vec3(0.0, self.yh, 0.0);
            self.fk(LUMBAR.start, CHEST);
            let span = (self.p[CHEST].z - self.p[SACRUM].z).abs().max(0.12);
            self.pitch = (self.pitch + ((self.p[CHEST].y - self.yf) / span).clamp(-0.5, 0.5)).clamp(-1.35, 0.9);
        }
        self.q[SACRUM] = ry(yaw_h - bend * 0.45 - curl * 0.75) * rx(self.pitch + ls); self.fk(LUMBAR.start, NECK.start - 1);
        // Keep the middle of the trunk over the root.
        let want_z = (self.rest.head[SACRUM].z + self.rest.head[CHEST].z) * 0.5 + arch * 0.01 - charge * 0.022 + act(Act::Bite) * 0.025 - act(Act::Hit) * 0.015 + sg.bump * 0.022 + if hb.sphinx { act(Act::Bite) * 0.045 + bark * 0.020 - dg.cower * 0.012 + dg.growl * 0.006 - dg.bow * 0.02 + dg.rear * 0.03 } else { 0.0 } - self.acc.z.clamp(-15.0, 15.0) * 0.0009 * up_w;
        let mid = (self.p[SACRUM] + self.p[CHEST]) * 0.5; let shift = vec3(self.sway.x - mid.x, 0.0, want_z - mid.z);
        for b in 0..NECK.start { self.p[b] += shift; }
        // Roll about the long axis: gait roll, lying down, and the righting reflex, where the
        // front half turns first and the hind half follows so that the total spin stays zero.
        let sg = s.roll.signum();
        let lay = self.down.x * 1.42 + sleep * 0.75 * hb.curl_up;
        let r_h = self.roll_h.x + sg * PI * x.powf(0.62) * self.air + lay;
        let r_f = self.roll_f.x + sg * PI * x * x * self.air + lay * mix(1.0, 0.85, sleep);
        let axis = mix(self.p[SACRUM].y - 0.022, 0.5 * (self.yh + self.yf) - 0.045, self.air.max(self.down.x));
        for b in 0..NECK.start {
            let u = if b == SACRUM { 0.0 } else { smooth((b as f32 - 0.5) / 15.0) };
            let r = rz(mix(r_h, r_f, u) + self.shake_roll(0.85 - 0.60 * u) * if b > 12 { 0.62 } else { 1.10 }); let c = vec3(0.0, mix(axis, self.p[b].y - 0.03, (1.0 - self.air.max(self.down.x)) * 0.8), self.p[b].z);
            self.p[b] = c + r * (self.p[b] - c); self.q[b] = r * self.q[b];
        }

        // ---------- limbs ----------
        for i in 0..4 { self.limb(i, s, h, r_f, r_h, downed || self.down.x > 0.4, sleep * hb.curl_up, act(Act::SwipeL), act(Act::SwipeR), act(Act::Groom) * sit); }
        self.head(s, h, still, up_w);
        self.tail(s, h, arch, sit, loaf, sleep, climb);
        let first = std::mem::take(&mut self.fresh); self.glam(s, h, first, ground);
        self.flesh(s, h, breathe, sleep); self.glam_belly(ground);
        let claws = matches!(s.act, Act::SwipeL | Act::SwipeR | Act::Mark) || climbing;
        if self.is_dog() { self.frame.claws = 1.0; } else { self.frame.claws = damp(self.frame.claws, (claws as u8 as f32).max(sat(knead) * 0.55), 18.0, h); }
        self.frame.hackles = damp(self.frame.hackles, if self.is_dog() { sat(dg.growl * 0.9) } else { sat((s.anger * 0.75).max(s.fear)) }, 4.0, h);
    }

    fn toe_len(&self, i: usize) -> f32 { self.rest.len[limb(i) + if i < 2 { 4 } else { 3 }] * 0.95 }
    fn place(&mut self, i: usize) { let p = self.plan.bones[i].parent.unwrap(); self.p[i] = self.p[p] + self.q[p] * self.rest.off[i]; }
    /// Forward kinematics for a run of bones, both ends included.
    fn fk(&mut self, a: usize, b: usize) { for i in a..=b { self.place(i); let p = self.plan.bones[i].parent.unwrap(); self.q[i] = (self.q[p] * self.local[i]).normalize(); } }
    /// Points a bone along `dir` with as little twist from `base` as possible.
    fn aim(&mut self, i: usize, dir: Vec3, base: Quat) { self.q[i] = (turn(base * self.rest.dir[i], dir) * base).normalize(); }

    #[allow(clippy::too_many_arguments)]
    fn limb(&mut self, i: usize, s: &CatPose, h: f32, r_f: f32, r_h: f32, lying: bool, sleep: f32, swl: f32, swr: f32, groom: f32) {
        let (fore, sd, b0) = (i < 2, side(i), limb(i));
        let girdle = if fore { CHEST } else { SACRUM };
        let gq = self.q[girdle]; let lg = self.rest.leg;
        let (sit, loaf, climb, crouch) = (sat(self.sit.x), sat(self.loaf.x), sat(self.climb.x), self.crouch.x);
        let duty = self.duty[i / 2];
        let mut l = self.legs[i].clone();
        // Heading of the paw: flat to the ground, following the girdle loosely.
        let fw = gq * Vec3::Z; let gy = fw.x.atan2(fw.z.max(0.05));
        let world_yaw = self.yaw.x;
        if l.planted { l.yaw = wrap(l.yaw); } else { l.yaw += wrap(world_yaw + gy * 0.5 - l.yaw) * (1.0 - (-24.0 * h).exp()); }
        let foot_yaw = if self.climb.x > 0.5 || l.free > 0.0 { gy * 0.5 } else { wrap(l.yaw - world_yaw).clamp(-0.9, 0.9) };
        let mut fq = ry(foot_yaw + sd * (0.06 + sit * 0.10 + if fore { 0.0 } else { 0.12 * loaf }));
        // Paw joint in the body frame.
        let mut m = if l.free > 0.0 { l.loc } else { self.local(l.pos) + Vec3::Y * PAW_H };
        let e = l.s;
        let swing = !l.planted && l.free == 0.0;
        // Toes trail as the paw leaves the ground and lift before it lands.
        let toe_goal = if l.free > 0.0 { 0.5 } else if swing { mix(1.0, -0.22, smooth(e / 0.75)) * smooth(e / 0.12 + 0.2) * smooth((1.0 - e) / 0.2) } else { 0.0 };
        let fold_goal = if swing && fore { smooth(e / 0.30) * smooth((0.92 - e) / 0.45) * mix(0.75, 1.0, self.trot) * (1.0 - 0.85 * climb) } else { 0.0 };
        let quick = mix(26.0, 45.0, self.gallop);
        l.fold = damp(l.fold, fold_goal, quick, h);
        let mut toe = damp(l.toe, toe_goal + l.fold * 0.9, if l.planted { 70.0 } else { quick }, h);

        // Heel up at the end of stance: the paw joint pivots about the toe tips, which stay put.
        let u = if l.planted && self.moving { sat(l.lp / duty) } else { 0.0 };
        let roll_goal = if l.planted { smooth((u - 0.55) / 0.45) * 0.95 } else { 0.0 };
        l.roll = damp(l.roll, roll_goal, if l.planted { 60.0 } else { 14.0 }, h);
        let tl = self.toe_len(i);
        let tip = self.rest.dir[b0 + if fore { 4 } else { 3 }] * tl;
        if l.planted { toe = damp(l.toe, l.roll, if l.roll > 0.01 { 1e3 } else { 90.0 }, h); m += fq * (tip - rx(l.roll) * tip); } else { m += fq * (tip - rx(l.roll) * tip); }

        l.busy = 0.0;
        // Limb carried by the body: in the air, lying, tucked, or doing something.
        if l.free > 0.0 {
            let (vy, x) = (s.vel.y, sat(s.roll.abs() / PI));
            let hq = rz(if fore { r_f } else { r_h });
            let reachy = smooth((-vy - 0.4) / 2.0) * (1.0 - bell(x)); let push = smooth(vy / 2.0) * smooth(1.0 - self.air_time / 0.35);
            let root = if fore { self.p[b0 + 1] } else { self.p[b0] };
            let rel = if lying { // the upper legs lie folded over the lower ones
                    match (fore, sd > 0.0) { (true, true) => vec3(0.012, -0.098, 0.062), (true, false) => vec3(-0.012, -0.135, 0.040), (false, true) => vec3(0.010, -0.120, 0.030), _ => vec3(-0.010, -0.150, -0.030) } }
                else if fore { vec3(sd * 0.0, -0.105, 0.045).lerp(vec3(0.0, -0.165, 0.085), reachy).lerp(vec3(0.0, -0.07, 0.10), push) }
                else { vec3(0.0, -0.115, 0.050).lerp(vec3(0.0, -0.160, 0.055), reachy).lerp(vec3(0.0, -0.165, -0.125), push) };
            let goal = root + if lying { hq * (rel * lg) } else { hq * (gq_flat(gq) * (rel * lg)) };
            m = l.loc.lerp(goal, 1.0 - (-mix(12.0, 9.0, self.down.x) * smooth(l.free) * h).exp());
            // On the way there the paw goes round the shoulder or hip, not through it.
            if !lying { let (d, g) = (m - root, goal - root); let near = 1.0 - smooth(d.length() / (0.9 * g.length())); m = root + (d + g * near * 0.8).normalize_or(-Vec3::Y) * d.length().max(g.length() * (1.0 - 0.36 * (1.0 - near))); }
            if lying { let y = if sd > 0.0 { 0.046 } else { 0.013 }; m.y = mix(m.y, y, smooth(self.down.x * 1.5 - 0.5)).max(y); fq = self.q[girdle]; }
            else { fq = hq * fq; }
            toe = damp(l.toe, if lying { 0.5 } else { mix(0.7, -0.1, reachy) }, 14.0, h);
        } else if sleep > 0.001 {
            // Curled up: paws drawn in to the belly.
            let rel = if fore { vec3(sd * 0.012, -0.085, if sd > 0.0 { 0.050 } else { 0.012 }) } else { vec3(sd * 0.022, -0.085, 0.085) };
            let mut goal = self.p[if fore { b0 + 1 } else { b0 }] + gq * (rel * lg); goal.y = goal.y.max(0.012 + if sd > 0.0 { 0.014 } else { 0.0 });
            fq = fq.slerp(gq, sleep * 0.8);
            m = m.lerp(goal, sleep); l.busy = sat(sleep * 4.0);
        }
        if fore && self.tuck[i].x > 0.001 && sleep < 0.5 {
            // Loaf: forearms flat along the ground, paws folded under the chest.
            let w = smooth(self.tuck[i].x) * (1.0 - sleep);
            let c = self.p[CHEST];
            m = m.lerp(vec3(sd * 0.017, 0.013 + bell(w) * 0.014, c.z + 0.030 * lg), w); l.fold = mix(l.fold, 1.20, w); toe = mix(toe, 2.7, w); l.busy = sat(w * 20.0);
        }
        let sw = if fore { if i == 0 { swl } else { swr } } else { 0.0 };
        if sw > 0.0 {
            let a = s.act_t; let arc = smooth((a - 0.26) / 0.22);
            let c = self.p[b0 + 1];
            let cocked = vec3(sd * 0.105, c.y + 0.012, c.z + 0.060); let hit = vec3(-sd * 0.030, c.y - 0.055, c.z + 0.150);
            let mut k = cocked.lerp(hit, arc); k.z += bell(arc) * 0.045; k.y += bell(arc) * 0.012;
            l.busy = sat(sw * 20.0); m = m.lerp(k, sw.powf(0.7)); toe = mix(toe, mix(-0.5, 0.7, arc), sw); l.fold = mix(l.fold, 0.35 * (1.0 - arc), sw);
        }
        if s.act == Act::Groom && i == LF && groom > 0.0 {
            let k = self.p[SKULL] + self.q[SKULL] * (self.plan.face.mouth * self.rest.warp[SKULL].x_axis.x) + vec3(0.0, (self.time * 9.0).sin() * 0.008, 0.0);
            l.busy = sat(groom * 20.0); m = m.lerp(k, smooth(groom)); toe = mix(toe, 0.5, groom); l.fold = mix(l.fold, 0.9, groom);
        }
        if fore && self.sg.knead > 0.002 && self.sleep.x < 0.5 {
            // Kneading: reach out, spread the toes and press; then curl them and draw the paw back.
            let w = smooth(self.sg.knead * 1.4) * (1.0 - smooth(self.tuck[i].x * 1.3 - 0.15)); let u = (self.tread + if i == 0 { 0.0 } else { 0.5 }).rem_euclid(1.0);
            let press = smooth(u / 0.16) * smooth((0.62 - u) / 0.12); let back = smooth((u - 0.10) / 0.50) * smooth((1.0 - u) / 0.34);
            let c = self.p[CHEST]; let ahead = mix(0.052, 0.096, loaf) + if sit > 0.5 { 0.012 } else { 0.0 };
            let k = vec3(sd * mix(0.030, 0.024, loaf), PAW_H - 0.002 * press + (1.0 - press) * 0.017, c.z + (ahead - 0.026 * back) * lg);
            l.busy = l.busy.max(sat(w * 20.0)); m = m.lerp(k, w); toe = mix(toe, mix(1.15, -0.30, press), w); l.fold = mix(l.fold, 0.45 * (1.0 - press), w);
        }
        let dg = self.d.s;
        if fore && dg.wait.max(dg.whine * 0.7) > 0.02 && !swing && l.free == 0.0 && !self.moving {
            // Cannot keep its forepaws still.
            let u = (self.d.tread + if i == 0 { 0.0 } else { 0.5 }).rem_euclid(1.0); let up = bell(sat(u / 0.34)) * dg.wait.max(dg.whine * 0.7) * (1.0 - loaf);
            m.y += up * 0.024 * lg; m.z += up * 0.006; toe = mix(toe, 0.7, up); l.fold = l.fold.max(up * 0.5); l.busy = l.busy.max(sat(up * 6.0) * 0.8);
        }
        if fore && dg.rear > 0.002 {
            let w = smooth(dg.rear * 1.3); let c = self.p[b0 + 1]; let scratch = (self.time * 5.0 + if i == 0 { 0.0 } else { 2.2 }).sin() * 0.010;
            m = m.lerp(vec3(sd * 0.036, c.y + 0.030 + scratch, c.z + 0.112), w); l.busy = l.busy.max(sat(w * 20.0)); toe = mix(toe, -1.1, w);
        }
        if s.act == Act::Mark && fore {
            let w = bell(s.act_t).sqrt() * self.act_w; let c = (self.time * 11.0 + if i == 0 { 0.0 } else { PI }).sin();
            l.busy = sat(w * 20.0);
            m = m.lerp(vec3(sd * 0.030, 0.020 + (-c).max(0.0) * 0.02, self.p[CHEST].z + 0.055 + c * 0.045), w * 0.9);
        }
        if climb < 0.3 && l.free == 0.0 && !swing { m.y = m.y.max(PAW_H + l.ground.min(0.0).max(-0.3)); }
        l.toe = toe;

        if fore {
            let k = i;
            // The blade turns with the leg and rides up the ribs when the leg carries weight.
            let nominal = self.p[CHEST] + gq * (self.rest.off[b0] + self.rest.warp[b0] * (self.plan.bones[b0].tail - self.plan.bones[b0].head));
            let to = gq.inverse() * (m - nominal);
            let ang = to.z.atan2((-to.y).max(0.05));
            let swing_ang = ((ang + 0.20) * 0.52).clamp(-0.36, 0.42) * (1.0 - 0.6 * loaf) - loaf * 0.10 - sit * 0.02;
            self.blade[k].step(swing_ang, 7.0 + 5.0 * self.gallop, 0.9, 0.0, h);
            let a = self.blade[k].x;
            let ride = (l.load - 0.5) * 0.011 * (1.0 - self.air) * (1.0 - loaf) + crouch.max(0.0) * 0.017 + loaf * 0.004 - sit * 0.012 + self.brace * 0.014;
            let v = self.rest.warp[b0] * (self.plan.bones[b0].tail - self.plan.bones[b0].head);
            let r = rx(-a) * rz(-sd * 0.05 * crouch);
            let pivot = v * 0.38;
            self.q[b0] = (gq * r).normalize();
            self.p[b0] = self.p[CHEST] + gq * (self.rest.off[b0] + pivot - r * pivot + vec3(-sd * 0.003 * crouch, ride, a * 0.030));
        }
        self.place(b0 + fore as usize);
        let (up, lo, foot, toes) = if fore { (b0 + 1, b0 + 2, b0 + 3, b0 + 4) } else { (b0, b0 + 1, b0 + 2, b0 + 3) };
        let hip = self.p[up];
        let (a, b, c) = (self.rest.len[up], self.rest.len[lo], self.rest.len[foot]);
        // Never ask for more than the leg has.
        let full = (a + b + c) * if fore { 0.985 } else { 0.975 };
        let mut d = m - hip;
        // Swinging past close under the body, the limb goes round it on the outside.
        if swing { let near = smooth((0.48 - d.length() / full) / 0.30); m.x += sd * mix(0.050, 0.020, climb) * lg * near * bell(l.s); d = m - hip; }
        // On steep steps the paw stays well under the joint that carries it.
        if swing { let top = (hip.y - 0.085 * lg).max(PAW_H + l.ground); if m.y > top { m.y = mix(m.y, top, bell(l.s).max(0.0).powf(0.3) * (1.0 - climb)); d = m - hip; } }
        if swing { let l0 = d.length(); let least = 0.31 * full; if l0 < least { d = d.normalize_or(-Vec3::Y) * mix(l0, least, bell(l.s).max(0.0).sqrt()); m = hip + d; } }
        // Not planted, the leg never snaps quite straight.
        if swing { let w = smooth(l.s / 0.2) * smooth((1.0 - l.s) / 0.2) * (1.0 - climb); let (l0, a) = (d.length(), 0.90 * full); if l0 > a { d *= mix(1.0, (a + (full - a) * (1.0 - (-(l0 - a) / (full - a)).exp())) / l0, w); m = hip + d; } }
        let len = d.length();
        // A paw that comes down out of reach comes down shorter, instead of being dragged there.
        if l.planted && l.since == 0.0 && len > full && self.moving {
            let flat = vec2(d.x, d.z).length(); let to = (full * full - d.y * d.y).max(0.0).sqrt();
            if to < flat { let by = vec3(d.x, 0.0, d.z) * (to / flat - 1.0); m += by; d += by; l.pos += self.rot * by * self.scale; }
        }
        let len = d.length(); l.pull = (len / full - l.reach).max(0.0); l.reach = len / full; l.span = vec3(vec2(d.x, d.z).length(), -d.y, full);
        if len > full { d *= full / len; m = hip + d; }
        // Orientation of the long foot bones, as the angle by which the heel lies behind the paw.
        let limb_ang = (d.z).atan2((-d.y).max(0.02));
        let mut heel: Vec3; // unit vector from paw joint up to wrist or ankle
        if fore {
            let stance = 0.42 + if limb_ang > 0.0 { limb_ang * 0.75 } else { limb_ang * 1.15 };
            let ang = mix(stance.clamp(-0.55, 0.95), -1.15, sat(l.fold)) - (l.fold - 1.0).max(0.0) * 1.9;
            heel = fq * vec3(0.0, ang.cos(), -ang.sin());
            if sit > 0.0 { heel = heel.lerp(fq * vec3(0.0, 0.96, -0.28), sit * 0.6 * (1.0 - sat(l.fold))).normalize(); }
            // Lying like a sphinx or bowing: the whole forearm is on the ground.
            let prone = if self.plan.habits.sphinx { (loaf * (1.0 - sleep)).max(self.d.s.bow) * (1.0 - sat(l.fold)) } else { 0.0 };
            if prone > 0.0 { heel = heel.lerp(fq * vec3(0.0, 0.10, -1.0).normalize(), smooth(prone)).normalize_or(heel); }
        } else {
            // Pantograph: thigh and metatarsus stay near parallel, so the leg solves as two rods.
            let (r1, r2) = (a + c, b); let dl = len.min(full).max(0.03);
            let cos = ((r1 * r1 + dl * dl - r2 * r2) / (2.0 * r1 * dl)).clamp(-1.0, 1.0);
            let dir = d / dl; let hint = dir.cross(gq * Vec3::X).normalize_or(Vec3::Y);
            let thigh = dir * cos + hint * (1.0 - cos * cos).sqrt();
            heel = -thigh;
            let u = if l.planted && self.moving { sat(l.lp / duty) } else { 0.4 };
            let off = -0.13 + if l.planted { (u - 0.4) * 0.22 } else { 0.10 * bell(e) };
            heel = Quat::from_axis_angle((gq * Vec3::X).normalize(), off) * heel;
            // Seated and lying cats rest on the whole hind foot.
            let flat = sit.max(loaf * (1.0 - sleep * 0.5));
            if flat > 0.0 { let k = fq * vec3(0.0, 0.24, -1.0).normalize(); heel = heel.lerp(k, flat).normalize_or(k); }
        }
        let ankle_of = |h: Vec3| m + h * c;
        let mut ankle = ankle_of(heel);
        // If the two upper bones cannot span the gap, tip the foot towards the hip until they can.
        let top = (a + b) * 0.992; let shut = if fore { 0.93 } else { 0.99 }; // cosine of the tightest elbow or knee
        let least = ((a - b).abs() + 0.012).max((a * a + b * b - 2.0 * a * b * shut).sqrt());
        for _ in 0..6 {
            let r = ankle.distance(hip);
            if r > top { heel = (heel + (hip - m).normalize() * ((r - top) / c + 0.02).min(0.8)).normalize(); ankle = ankle_of(heel); }
            else if r < least { heel = (heel - (hip - m).normalize_or(Vec3::Y) * ((least - r) / c + 0.01).min(0.4)).normalize(); ankle = ankle_of(heel); } else { break; }
        }
        let dv = ankle - hip; let dl = dv.length().clamp(least * 0.8, a + b - 1e-4); let dir = dv.normalize_or(-Vec3::Y);
        let cos = ((a * a + dl * dl - b * b) / (2.0 * a * dl)).clamp(-1.0, 1.0);
        let out = sd * if fore { 0.14 + sat(crouch) * 0.30 + loaf * 0.25 + groom * 0.2 + climb * 0.8 } else { 0.24 + sit * 0.45 + loaf * 0.12 + climb * 0.5 } * if fore { 1.0 } else { 1.0 - 1.25 * sat(sd * self.sg.lean) * sit }; // a neighbour leaves no room for the knee
        // The bend lies in the plane of the limb: elbow behind, knee in front, both a little out.
        let across = gq * Vec3::X; let mut hint = dir.cross(across);
        // Folded right up under the hip that plane is undefined: the knee simply points forward.
        let tight = 1.0 - smooth(dv.reject_from_normalized(across.normalize()).length() / 0.05); if fore { hint = -hint; }
        hint = hint.lerp(gq * if fore { vec3(0.0, 0.3, -1.0) } else { vec3(0.0, 0.3, 1.0) }, tight).normalize_or(Vec3::Y) + across * out;
        let hint = hint.reject_from_normalized(dir).normalize_or(Vec3::Y);
        let knee = hip + dir * (cos * a) + hint * ((1.0 - cos * cos).max(0.0).sqrt() * a);
        let base = if fore { self.q[b0] } else { gq };
        self.aim(up, knee - hip, base);
        self.p[lo] = knee; let uq = self.q[up]; self.aim(lo, ankle - knee, uq);
        self.p[foot] = ankle;
        // Twist of the foot follows its heading, its axis the solved direction.
        self.aim(foot, m - ankle, fq);
        self.p[toes] = m;
        self.q[toes] = (fq * rx(toe)).normalize();
        l.loc = m;
        self.legs[i] = l;
    }

    fn head(&mut self, s: &CatPose, h: f32, still: bool, up_w: f32) {
        let (t, v, gal, tight) = (self.time, self.speed, self.gallop, self.plan.habits.curl_up);
        let (sit, loaf, sleep, climb, down, crouch, arch) = (sat(self.sit.x), sat(self.loaf.x), sat(self.sleep.x), sat(self.climb.x), sat(self.down.x), self.crouch.x, self.arch.x);
        let (aw, at) = (self.act_w, s.act_t.clamp(0.0, 1.0)); let aw = aw * smooth(at * 6.0) * smooth((1.0 - at) * 5.0);
        let act = |a: Act| if s.act == a { aw } else { 0.0 };
        let trot = self.trot * (1.0 - gal); let walk = if self.moving { 1.0 - self.trot } else { 0.0 };
        // Where to look.
        let (mut ty, mut tp): (f32, f32); let mut eyes = Vec2::ZERO;
        let sg = self.sg; let away = sat(sg.away.abs().max(sat(sg.floor)));
        if let Some(l) = s.look {
            let d = self.local(l) - self.p[SKULL];
            ty = d.x.atan2(d.z); tp = -d.y.atan2(vec2(d.x, d.z).length());
            if ty.abs() > 2.3 { ty = 0.0; tp = 0.0; }
            eyes = vec2((ty - self.head_yaw.x) * 0.8, (self.head_pitch.x - tp) * 0.8);
        } else if still {
            self.gaze.z -= h;
            if self.gaze.z < 0.0 { let (a, b, c) = (self.rng.f(), self.rng.f(), self.rng.f()); self.gaze = vec3((a - 0.5) * 1.5, (b - 0.6) * 0.4, 1.0 + c * 3.5); }
            ty = self.gaze.x * (1.0 - sleep) * (1.0 - loaf * 0.4); tp = self.gaze.y * (1.0 - sleep);
        } else { ty = self.bend.x * 0.9 + self.yaw_rate * 0.05; tp = 0.0; }
        if s.look.is_none() { ty -= self.d.s.cower * 0.8; } ty *= 1.0 - 0.85 * self.d.shake[0];
        ty = mix(ty, sg.away * 1.05, away); tp = mix(tp, 0.16 * sg.away.abs() + 0.62 * sat(sg.floor), away);
        if away > 0.01 { eyes = eyes.lerp(vec2(sg.away * 0.5, -0.35 * sat(sg.floor) - 0.12), away); }
        self.eyes = self.eyes.lerp(eyes.clamp_length_max(0.6), 1.0 - (-22.0 * h).exp());
        self.head_yaw.step(ty.clamp(-1.3, 1.3), 1.9, 0.9, 0.0, h);
        self.head_pitch.step(tp.clamp(-0.9, 0.8), 1.9, 0.9, 0.0, h);
        // Elevation of the neck above the horizontal.
        let mut el = 0.92 - walk * 0.38 - trot * 0.48 - gal * 0.72 - sat(crouch) * 0.95 - loaf * 0.10 + sit * 0.10 - self.air * 0.45 - climb * 0.35 - self.charge.x * 0.62 + s.joy * 0.10 - s.anger * 0.35 - arch * 0.45;
        let (dg, bark) = (self.d.s, self.bark(s));
        if self.is_dog() {
            el += self.plan.habits.neck + bark * 0.32 + dg.wait * 0.25 + act(Act::Bite) * 0.25 - (dg.growl - s.anger).max(0.0) * 0.35 - dg.growl * 0.25 - dg.cower * 0.40 + dg.bow * 0.10 + dg.whine * 0.10 * (0.5 + 0.5 * (t * 7.0).sin());
            el = mix(el, -1.38 + 0.05 * (t * 3.1).sin(), dg.sniff);
        }
        el = mix(el, -0.95, act(Act::Eat)); el = mix(el, -0.10, act(Act::Groom) * sit); el -= act(Act::Bite) * 0.55; el += act(Act::Meow) * 0.12; el = mix(el, mix(-0.88, -0.42, tight), sleep); el = mix(el, 0.25, down); el -= act(Act::Hit) * 0.4; el += arch * 0.1;
        el -= sat(sg.floor) * 0.42 + sat(sg.knead) * 0.22 + sg.away.abs() * 0.06;
        let near = sat(sg.bump).max(sat(sg.lick));
        if near > 0.0 {
            // Stretch the neck to the height of the other head; a bump pushes, a tongue strokes upwards.
            let at = s.look.map_or(self.p[NECK.start].y + 0.055, |l| self.local(l).y) - self.p[NECK.start].y;
            let to = (at / 0.13).clamp(-0.9, 0.95).asin() + sg.lick * 0.10 * (t * TAU * 1.25).sin(); el = mix(el, to, near);
        }
        self.neck.step(el, 1.9, 0.95, 0.0, h);
        self.place(NECK.start);
        let base = self.p[NECK.start]; let cq = self.q[NECK.start - 1];
        let reach = self.rest.off[SKULL].length() + (NECK.start..NECK.end).skip(1).map(|b| self.rest.off[b].length()).sum::<f32>() * 0.86;
        // The head keeps its height while the chest bobs: a slow goal, met by bending the neck.
        let goal = base.y + reach * self.neck.x.sin();
        let steady = up_w * (1.0 - act(Act::Eat)) * (1.0 - sat(self.brace * 2.0)) * (1.0 - smooth(self.tf.v.abs() / 0.12) * (1.0 - self.moving as u8 as f32)) * (1.0 - smooth(self.crouch.v.abs() / 1.2));
        self.head_y.step(goal, mix(5.0, 1.3, steady * (1.0 - near)), 1.0, 0.0, h);
        let want = mix(goal, self.head_y.x, steady).clamp(base.y - reach * 0.97, base.y + reach * 0.97);
        let chest_f = cq * Vec3::Z;
        let limp = down.max(self.air * sat(s.roll.abs()));
        let sideways = self.head_yaw.x * 0.55 + sleep * 1.05 * tight - (chest_f.x.atan2(chest_f.z)) * 0.5 * (1.0 - sleep);
        // Lower neck lifts, upper neck levels: the S-curve of a cat's neck.
        let was_bend = self.neck_bend;
        const NW: [f32; 7] = [0.26, 0.22, 0.17, 0.13, 0.10, 0.07, 0.05];
        for _ in 0..3 {
            for (k, b) in NECK.enumerate() { self.local[b] = ry(sideways * NW[k] * if k == 0 { 0.6 } else { 1.06 }) * rx(self.neck_bend * NW[k]); }
            self.fk(NECK.start, NECK.end - 1); self.place(SKULL);
            let d = self.p[SKULL] - base; let run = vec2(d.x, d.z).length().max(0.035);
            self.neck_bend = (self.neck_bend + ((self.p[SKULL].y - want) / run).clamp(-0.4, 0.4) * (1.0 - limp)).clamp(-1.6, 1.9);
        }
        let fast = 7.0 * h; self.neck_bend = self.neck_bend.clamp(was_bend - fast, was_bend + fast);
        for (k, b) in NECK.enumerate() { self.local[b] = ry(sideways * NW[k] * if k == 0 { 0.6 } else { 1.06 }) * rx(self.neck_bend * NW[k]); }
        self.fk(NECK.start, NECK.end - 1); self.place(SKULL);
        if limp > 0.0 { self.neck_bend = damp(self.neck_bend, 0.25, 6.0 * limp, h); }
        // The skull stays level in the world whatever the neck does.
        let mut nod = 0.10 + act(Act::Bite) * 0.25 + act(Act::Eat) * (0.95 + (t * 8.0).sin() * 0.05) + s.anger * 0.12 + arch * 0.10 + gal * 0.02 + sleep * mix(0.02, 0.32, tight) - act(Act::Meow) * 0.30 + sat(crouch) * 0.02 - loaf * 0.05;
        if self.is_dog() { nod += dg.sniff * (0.86 + 0.05 * (t * 9.0).sin()) - bark * 0.10 - dg.cower * 0.05 - 0.04 + dg.shake * 0.25 + dg.growl * 0.03 * (t * 53.0).sin() * 0.3; }
        nod += act(Act::Groom) * sit * (0.62 + (t * 9.0).sin() * 0.14);
        nod += sg.bump * (0.50 + 0.06 * (t * 5.0).sin()) + sg.lick * (0.10 - 0.24 * (t * TAU * 1.25 + 0.5).sin()) + sat(sg.knead) * (0.10 + 0.025 * (self.tread * TAU * 2.0).sin()) + sg.twitch * self.burst * 0.02 * (t * 41.0).sin();
        let roll = -sg.lean * 0.24 + sg.bump * 0.30 + act(Act::Rub) * (s.act_t * TAU * 1.5).sin() * 0.55 + sleep * 0.35 * tight + s.anger * 0.06 * (t * 0.7).sin();
        self.head_roll.step(roll - self.yaw_rate * 0.02, 3.0, 0.9, 0.0, h);
        let yaw = self.head_yaw.x + act(Act::Rub) * (s.act_t * TAU * 1.5).sin() * 0.45 + sleep * 1.9 * tight + (t * 23.0).sin() * act(Act::Hit) * 0.1;
        let yaw = yaw + if self.is_dog() { dg.sniff * 0.22 * (t * 1.7).sin() } else { 0.0 };
        let level = ry(yaw) * rx(self.head_pitch.x + nod) * rz(self.head_roll.x + 1.5 * self.shake_roll(0.0));
        let c1 = self.q[NECK.end - 1];
        let carried = (limp).max(climb * 0.35);
        let mut q = level.slerp(c1 * rx(0.25), carried);
        // The skull can only turn so far on the neck.
        let rel = c1.inverse() * q; let ang = rel.angle_between(Quat::IDENTITY); let most = 1.45;
        if ang > most { q = c1 * Quat::IDENTITY.slerp(rel, most / ang); }
        self.q[SKULL] = q.normalize();
        // Jaw, ears, eyes.
        let a = s.act_t;
        let open = match s.act { Act::Hiss => 0.62 * smooth(a * 6.0) * smooth((1.0 - a) * 5.0), Act::Meow => 0.42 * bell(a), Act::Bite => 0.6 * bell(a * 1.25), Act::Eat => 0.09 + 0.09 * (t * 14.0).sin(), Act::Groom => 0.10 + 0.05 * (t * 9.0).sin(), _ => if v > 6.0 { 0.04 } else { 0.0 } };
        let open = open.max(sat(sg.lick) * (0.10 + 0.09 * (t * TAU * 1.25).sin()));
        if !self.is_dog() { self.frame.tongue = damp(self.frame.tongue, sat(sg.lick) * smooth(0.5 + 0.8 * (t * TAU * 1.25 + 0.4).sin()), 30.0, h); }
        let open = if self.is_dog() { self.dog_jaw(s, h) } else { open };
        self.jaw = damp(self.jaw, open, 26.0, h);
        self.local[MANDIBLE] = rx(self.jaw - self.jaw_shut); self.fk(MANDIBLE, MANDIBLE);
        let hard = matches!(s.act, Act::Hiss | Act::Hit) as u8 as f32;
        self.flat = damp(self.flat, sat(s.anger.max(s.fear * 0.8).max(hard).max(gal * 0.4).max(sg.ears_back)), 9.0, h);
        if self.is_dog() { self.dog_ears(s, h); } else { for k in 0..2 {
            let sg = side(k); if self.rng.f() < h * 0.35 { self.ear_turn[k] = (self.rng.f() - 0.35) * 0.7; }
            // A flick is over in a tenth of a second.
            let often = sat(s.signs.ear_flick[k]); if often > 0.01 { self.flick[k] -= h * (0.6 + 2.6 * often); if self.flick[k] < 0.0 { self.flick[k] = 0.5 + self.rng.f(); self.ears[k].v += 17.0; } } else { self.flick[k] = 0.05; }
            let tw = self.ears[k].step(self.ear_turn[k] * (1.0 - self.flat), 4.0, 0.6, 0.0, h);
            self.local[EARS[k]] = ry(sg * (self.flat + tw * 0.55)) * rx(-self.flat * 0.75 - sleep * 0.05) * rz(-sg * self.flat * 0.62); self.fk(EARS[k], EARS[k]);
        } }
        self.blink -= h; if self.blink < -0.16 { self.blink = 2.5 + self.rng.f() * 6.0; }
        let lid = if self.blink < 0.0 { (self.blink / 0.08 + 1.0).abs() } else { 1.0 };
        let slow = if s.act == Act::Blink { 1.0 - 0.95 * smooth(bell(a) * 1.5) } else { 1.0 };
        // Trembling comes in bursts of a few tenths of a second.
        self.burst = damp(self.burst, if (t * 5.3).sin() + (t * 8.9).sin() * 0.7 > -0.1 { 1.0 } else { 0.1 }, 14.0, h);
        for k in 0..2 {
            let own = 0.02 * (t * 1.3 + k as f32 * 2.0).sin(); let base = 0.42 * sg.whiskers + sat(crouch) * 0.25 + s.joy * 0.12 + sg.bump * 0.30 - self.flat * 0.38;
            let shake = sg.twitch * self.burst * (0.17 * (t * 71.0 + k as f32 * 1.1).sin() + 0.07 * (t * 47.0).sin());
            self.frame.whiskers[k] = damp(self.frame.whiskers[k] - self.shake[k], base + own, 16.0, h) + shake; self.shake[k] = shake;
        }
        let slow = slow * (1.0 - self.sg_blink.x.clamp(0.0, 1.0)) * (1.0 - 0.45 * sat(sg.knead)) * (1.0 - 0.75 * sg.bump) * (1.0 - 0.5 * sg.lick);
        let lid = lid.min(slow) * mix(mix(1.0, 0.72, (s.joy * 0.6).max(s.anger * 0.5).max(loaf * 0.6)), 0.0, sleep.max(down * 0.9)) * (1.0 - hard * 0.3);
        // Calm eyes are round. The upper lid comes down flat over them, the glare, only in anger, in fear with flat ears or at full stalk.
        let round = if self.is_dog() { 1.0 } else { mix(mix(1.35, 1.6, 1.0 - self.shape.age.clamp(0.0, 1.0)), 1.0, sat(s.anger * 1.5).max(sat(crouch) * 0.5).max(hard)) };
        for l in &mut self.frame.lids { *l = damp(*l, lid * round, 45.0, h); }
        self.frame.pupil = damp(self.frame.pupil, sat(0.28 + s.fear * 0.7 + s.charge * 0.5 + sat(crouch) * 0.3 - s.anger * 0.1), 5.0, h);
        if self.is_dog() { self.frame.pupil = damp(self.frame.pupil, 0.75 + 0.25 * dg.cower, 5.0, h); }
        self.frame.gaze = self.eyes;
    }

    /// The tail is twenty joints, each a damped spring that gets softer towards the tip. Muscles set
    /// the shape it returns to; every push and turn of the pelvis throws it the other way.
    fn tail(&mut self, s: &CatPose, h: f32, arch: f32, sit: f32, loaf: f32, sleep: f32, climb: f32) {
        let (t, gal, down) = (self.time, self.gallop, sat(self.down.x));
        let mv = sat(self.speed / 0.6); let trot = self.trot * (1.0 - gal);
        let joy = sat(s.joy) * (1.0 - gal) * (1.0 - self.crouch.x) * (1.0 - sit.max(loaf));
        // Lift of the root over the pelvis line, and curl along the length (both upwards).
        let mut root = mix(-0.75, -0.50, mv); let mut curl = [0.02f32, 0.085];
        root = mix(root, -0.22, trot); curl = [mix(curl[0], 0.02, trot), mix(curl[1], 0.03, trot)];
        root = mix(root, 0.02, gal); curl = [mix(curl[0], 0.0, gal), mix(curl[1], 0.02, gal)];
        root = mix(root, 1.25, joy); curl = [mix(curl[0], 0.03, joy), mix(curl[1], -0.09, joy)];
        root = mix(root, -0.35, sat(self.crouch.x)); curl = [mix(curl[0], 0.015, sat(self.crouch.x)), mix(curl[1], 0.02, sat(self.crouch.x))];
        root = mix(root, 1.25, arch); curl = [mix(curl[0], -0.02, arch), mix(curl[1], -0.10, arch)];
        root = mix(root, 0.15, self.air); root = mix(root, -0.55, climb); root = mix(root, -0.1, down);
        let lying = sit.max(loaf); root = mix(root, -0.75 * loaf * (1.0 - sleep), lying); curl = [mix(curl[0], 0.0, lying), mix(curl[1], 0.0, lying)];
        let wrap_y = sit * 0.205 + loaf * 0.200 * (1.0 - sleep) + sleep * 0.17;
        let (amp, hz) = if s.anger > 0.3 { (0.16 * s.anger, 1.15) } else { (0.030 + 0.020 * mv, 0.23) };
        let (root, curl, wrap_y, (amp, hz)) = if self.is_dog() { self.dog_tail(sit, loaf, sleep) } else { (root, curl, wrap_y, (amp, hz)) };
        let (wag, wagging) = if self.is_dog() { (self.wag(), self.d.s.wag * (1.0 - 0.4 * lying) * (1.0 - gal)) } else { (0.0, 0.0) };
        // Counterweight: the tail goes to the outside of a turn and against a stumble.
        let bal = -self.bend.x * 0.55 - self.yaw_rate * 0.030 + self.narrow * (t * 1.9).sin() * 0.30 - self.roll_h.x * 1.2;
        let pf = self.q[SACRUM] * Vec3::Z; let pel = pf.y.clamp(-1.0, 1.0).asin();
        let level = pel * mix(0.7, 1.0, sit.max(loaf)) * (1.0 - down) * (1.0 - climb);
        // What the tail feels: acceleration and angular acceleration of the pelvis, in the world.
        let base = self.p[SACRUM] + self.q[SACRUM] * self.rest.off[TAIL.start];
        let w = self.pos / self.scale + self.rot * base; let wq = self.rot * self.q[SACRUM];
        let (pw, pq, pv, pr) = self.tail_base;
        let (mut nv, mut nr) = ((w - pw) / h, (wq * pq.inverse()).to_scaled_axis() / h);
        if pw == Vec3::ZERO || nv.length() > 25.0 { nv = pv; nr = pr; }
        let k = 1.0 - (-45.0 * h).exp(); let (sv, sr) = (pv.lerp(nv, k), pr.lerp(nr, k));
        let (acc, spin) = (((sv - pv) / h).clamp_length_max(45.0), ((sr - pr) / h).clamp_length_max(160.0));
        self.tail_base = (w, wq, sv, sr);
        let inv = self.rot.inverse(); let (acc, spin) = (inv * acc, inv * spin);
        let grounded = climb < 0.5;
        let (mut q, mut p) = (self.q[SACRUM], base);
        for i in 0..CAUDAL {
            let b = TAIL.start + i; let u = i as f32 / CAUDAL as f32;
            let k = if i < 4 { 0.25 } else { 0.0 };
            let lift = (root + level) * k + if i < 4 { 0.0 } else if u < 0.6 { curl[0] } else { curl[1] };
            let lash = (t * hz * TAU - u * 3.4).sin() * amp * (0.3 + u);
            let side = bal * if i < 6 { 0.115 } else { 0.025 } + lash + if i > 3 { wrap_y * 1.25 } else if i > 0 { wrap_y * 0.9 } else { 0.0 } + if wagging > 0.0 && i < 7 { wag * wagging * mix(0.20, 0.05, i as f32 / 6.0) } else { 0.0 } + if i < 4 { self.shake_roll(1.2) * 0.6 } else { 0.0 };
            // A resting tail lies where its weight takes it.
            let dn = q.inverse() * -Vec3::Y * mix(0.14, 0.34, if self.is_dog() { 0.0 } else { loaf * (1.0 - sleep) }) * sat(lying * 1.5 - 0.5); let (lift, side) = (lift + dn.y, side + dn.x);
            // Muscle tone changes smoothly.
            let aim = &mut self.tail_aim[i]; *aim = aim.lerp(vec2(lift, side), 1.0 - (-mix(7.0, 40.0, sat(wagging * 3.0)) * h).exp()); let aim = *aim;
            let (x, y) = (q * Vec3::X, q * Vec3::Y);
            let gain = 0.045 + 0.075 * u; let arm = 0.11;
            let push = vec2(-acc.dot(y) / arm - spin.dot(x), -acc.dot(x) / arm + spin.dot(y)) * gain;
            let f = mix(4.2, 1.9, u.sqrt()); let j = &mut self.tail[i];
            let (a, c) = (j[0].step(aim.x, f, 0.55, push.x, h), j[1].step(aim.y, f, 0.55, push.y, h));
            let most = if i < 4 { 0.55 } else { 0.34 };
            for s in j.iter_mut() { if s.x.abs() > most { s.x = s.x.clamp(-most, most); s.v *= 0.5; } }
            let bq = q * ry(-c.clamp(-most, most)) * rx(a.clamp(-most, most));
            let axis = self.rest.dir[b]; let len = if i + 1 < CAUDAL { self.rest.off[b + 1].length() } else { self.rest.len[b] };
            let mut d = bq * axis;
            if grounded { // lie on the ground rather than in it
                let y = p.y + d.y * len; let rad = mix(0.012, 0.0065, u) + self.tail_floor;
                if y < rad { let dy = ((rad - p.y) / len).clamp(-1.0, 1.0); d = (vec2(d.x, d.z).normalize_or(vec2(0.0, -1.0)) * (1.0 - dy * dy).max(0.0).sqrt()).extend(dy); d = vec3(d.x, d.z, d.y); }
            }
            let to = q.inverse() * turn(bq * axis, d) * bq;
            // Touching something may stop the tail but never snaps it.
            let was = self.tail_q[i]; let turn = was.angle_between(to); let most = 12.0 * h;
            self.tail_q[i] = if turn > most { was.slerp(to, most / turn) } else { to }.normalize();
            q = (q * self.tail_q[i]).normalize();
            self.p[b] = p; self.q[b] = q; p += q * self.rest.off.get(b + 1).filter(|_| i + 1 < CAUDAL).copied().unwrap_or(axis * len);
        }
    }

    /// Belly pouch, flanks, and muscle bellies: springs shaken by the bones they hang on.
    fn flesh(&mut self, pose: &CatPose, h: f32, breathe: f32, sleep: f32) {
        let o = self.pos / self.scale;
        let shake = |at: &mut (Vec3, Vec3), w: Vec3| -> Vec3 {
            if at.0 == Vec3::ZERO { *at = (w, Vec3::ZERO); return Vec3::ZERO; }
            let v = (w - at.0) / h; if v.length() > 25.0 { *at = (w, Vec3::ZERO); return Vec3::ZERO; }
            let a = (v - at.1) / h; *at = (w, at.1.lerp(v, 1.0 - (-60.0 * h).exp())); a.clamp_length_max(60.0)
        };
        let breath = breathe * mix(0.0011, 0.0020, sleep);
        let soft = if self.is_dog() { self.dog_lips(pose, h); 1 } else { 3 };
        for k in 0..soft {
            let b = POUCH + k; self.place(b);
            let p = self.plan.bones[b].parent.unwrap(); let w = o + self.rot * self.p[b];
            let a = self.rot.inverse() * shake(&mut self.soft_at[k], w);
            let (f, z, most) = if k == 0 { (2.9, 0.30, 0.016) } else { (4.2, 0.34, 0.007) };
            let sd = if k == 1 { 1.0 } else { -1.0 };
            let g = self.rot.inverse() * -Vec3::Y; let hang = self.q[p] * Vec3::Y;
            // The rest pose already hangs under gravity, so only a change of direction shifts it.
            let sag = (g + hang) * if k == 0 { 0.008 } else { 0.003 };
            let goal = sag + if k == 0 { vec3(0.0, -breath * 0.7 - self.rest.belly, 0.0) } else { self.q[p] * vec3(sd * (breath + self.rest.belly * 0.6), 0.0, 0.0) };
            let x = self.soft[k].step(goal, f, z, -a * 0.75, h);
            let lim = most + self.rest.belly; if x.length() > lim { self.soft[k].x = x.normalize() * lim; self.soft[k].v *= 0.6; }
            self.p[b] += self.soft[k].x; self.q[b] = self.q[p];
        }
        // One accelerometer per limb: shoulder or thigh.
        let mut jolt = [Vec3::ZERO; 4];
        for i in 0..4 { let b = limb(i) + (i < 2) as usize; let c = (self.p[b] + self.p[b + 1]) * 0.5; let w = o + self.rot * c; jolt[i] = self.rot.inverse() * shake(&mut self.mus_at[i], w); }
        let plan = self.plan; for (i, m) in plan.muscles.iter().enumerate() {
            let at = |b: usize, r: Vec3| self.p[b] + self.q[b] * (self.rest.warp[b] * (r - self.plan.bones[b].head));
            let (a, b) = (at(m.origin.0, m.origin.1), at(m.insertion.0, m.insertion.1));
            let ratio = (a.distance(b) / m.rest_len).clamp(0.55, 1.6);
            // Constant volume: a belly that shortens to L has its radius grow with 1/sqrt(L).
            let swell = m.r * (1.0 / ratio.sqrt() - 1.0) * 0.8;
            let load = self.legs[m.limb].load * (1.0 - sat(self.sit.x + self.loaf.x)); let tense = m.r * 0.10 * (load - 0.5) * smooth(self.speed + self.brace * 2.0 + self.charge.x);
            let j = jolt[m.limb]; let push = (j.y * 0.6 + j.z * 0.25 + j.x * side(m.limb)) * m.r * 4.0;
            let x = self.mus[i].step(swell + tense, mix(9.0, 5.5, sat(m.r / 0.022)), 0.30, push, h);
            self.mus[i].x = x.clamp(-m.r * 0.40, m.r * 0.45);
        }
    }

    fn write(&mut self, _s: &CatPose) {
        self.frame.root = Affine3A::from_scale_rotation_translation(Vec3::splat(self.scale), self.rot, self.pos);
        for i in 0..BONE_COUNT {
            let m = Mat3A::from_quat(self.q[i]) * self.rest.warp[i];
            self.frame.joints[i] = Affine3A { matrix3: m, translation: (self.p[i] - m * self.plan.bones[i].head).into() };
        }
        for (o, m) in self.frame.muscles.iter_mut().zip(&self.mus) { *o = m.x; }
    }

    // ---------- for tests, sounds and debugging ----------
    /// World position of a joint.
    pub fn joint(&self, b: usize) -> Vec3 { self.world(self.p[b]) }
    /// Where a rest-pose point that belongs to bone `b` is now, in the world.
    pub fn world_of(&self, b: usize, rest: Vec3) -> Vec3 { self.world(self.p[b] + self.q[b] * (self.rest.warp[b] * (rest - self.plan.bones[b].head))) }
    /// Paw joint in the world, whether it is standing, and how much weight it carries (0..1).
    pub fn paw(&self, i: usize) -> (Vec3, bool, f32) { let l = &self.legs[i]; (self.joint(limb(i) + if i < 2 { 4 } else { 3 }), l.planted && l.busy < 0.05, l.load) }
    /// Tip of the toes in the world: the point that must not slide while the paw stands.
    pub fn toe_tip(&self, i: usize) -> Vec3 { let b = limb(i) + if i < 2 { 4 } else { 3 }; self.world(self.p[b] + self.q[b] * (self.rest.dir[b] * self.toe_len(i))) }
    /// How stretched the limb is (1 is as far as it goes).
    pub fn reach(&self, i: usize) -> f32 { self.legs[i].reach }
    /// Angle at each joint in degrees, 180 is straight: shoulder elbow wrist, or hip (trunk to thigh) knee ankle.
    pub fn angles(&self, i: usize) -> [f32; 3] {
        let b = limb(i); let p = |k: usize| self.p[b + k];
        let at = |a: Vec3, o: Vec3, c: Vec3| (a - o).angle_between(c - o).to_degrees();
        if i < 2 { [at(p(0), p(1), p(2)), at(p(1), p(2), p(3)), at(p(2), p(3), p(4))] } else { [at(self.p[LUMBAR.start + 3], p(0), p(1)), at(p(0), p(1), p(2)), at(p(1), p(2), p(3))] }
    }
    /// Height of hips and withers in the body frame, and the flexion of the back in radians.
    pub fn trunk(&self) -> (f32, f32, f32) { (self.yh, self.yf, self.flex.x) }
}

/// Body axes: heading `yaw` on the ground, turning belly to the wall as `climb` goes to 1.
fn frame(yaw: f32, wall: Vec3, climb: f32) -> Mat3 {
    let flat = vec3(yaw.sin(), 0.0, yaw.cos());
    if climb < 1e-3 { return Mat3::from_cols(Vec3::Y.cross(flat), Vec3::Y, flat); }
    let n = vec3(wall.x, 0.0, wall.z).normalize_or(-flat);
    let up = Vec3::Y.lerp(n, climb).normalize_or(n);
    let f = flat.lerp(Vec3::Y, climb); let f = f.reject_from_normalized(up).normalize_or(Vec3::Y);
    Mat3::from_cols(up.cross(f), up, f)
}
/// Heading and roll of a girdle without its pitch: a hanging leg does not follow the pelvis up.
fn gq_flat(q: Quat) -> Quat { let f = q * Vec3::Z; ry(f.x.atan2(f.z.max(0.08)) * 0.8) }
