//! What only dogs do: their signals, tail, ears and lips, on top of the shared animator.
//! For a cat every level here stays at zero.
use super::*;
use crate::dog::{DogSigns, LIPS};

/// Signals eased in and out, and the clocks they run on.
#[derive(Clone, Debug, Default)]
pub(super) struct State {
    pub s: DogSigns,
    /// Shaking starts at the head and travels to the tail: level at head, chest and rump.
    pub shake: [f32; 3], pub shake_ph: f32,
    wag_ph: f32, pant_ph: f32, pub tread: f32,
    /// Vertical speed of the head, for ears that flop.
    head: (f32, f32),
}

impl CatRig {
    pub fn is_dog(&self) -> bool { self.plan.kind == Kind::Dog }

    /// Joins what the game asks for with what the feelings call for, and eases all of it.
    pub(super) fn dog_signs(&mut self, s: &CatPose, h: f32) {
        if !self.is_dog() { return; }
        let slow = 1.0 - smooth((self.speed * self.scale - 0.4) / 1.6);
        let mut w = self.dog;
        w.growl = w.growl.max(s.anger).max(if s.act == Act::Hiss { 1.0 } else { 0.0 });
        w.cower = w.cower.max(s.fear) * mix(0.35, 1.0, slow); w.wag = w.wag.max(s.joy * 0.85);
        w.pant = w.pant.max(sat(self.gallop - 0.4) * 0.8);
        for x in [&mut w.bow, &mut w.wait, &mut w.rear, &mut w.shake, &mut w.whine] { *x *= slow; }
        let d = &mut self.d.s;
        for (x, to, k) in [(&mut d.wag, w.wag, 5.0), (&mut d.wag_side, w.wag_side, 3.0), (&mut d.bow, w.bow, 5.5), (&mut d.sniff, w.sniff, 4.5), (&mut d.growl, w.growl, 6.0), (&mut d.whine, w.whine, 5.0), (&mut d.cower, w.cower, 5.0), (&mut d.pant, w.pant, 4.0), (&mut d.wait, w.wait, 5.0), (&mut d.rear, w.rear, 5.0), (&mut d.shake, w.shake, 14.0)] { *x = damp(*x, to.clamp(-1.0, 1.0), k, h); }
        let to = [self.d.s.shake, self.d.shake[0], self.d.shake[1]];
        for (x, to) in self.d.shake.iter_mut().zip(to) { *x = damp(*x, to, 11.0, h); }
        // Smaller animals shake faster: frequency goes with body mass to the power -0.22 (Dickerson et al. 2012),
        // so with length to the power -0.66. The value for a medium dog is an estimate.
        self.d.shake_ph = (self.d.shake_ph + h * 4.6 * (self.scale / 1.74).max(0.2).powf(-0.66)).rem_euclid(1.0);
        self.d.wag_ph = (self.d.wag_ph + h * mix(1.3, 3.4, self.d.s.wag) * (1.74 / self.scale.max(0.4)).powf(0.4)).rem_euclid(1.0);
        self.d.pant_ph = (self.d.pant_ph + h * 3.6).rem_euclid(1.0); self.d.tread += h * mix(0.9, 1.35, self.d.s.wait);
    }
    /// Roll of the shaking wave at a place along the body: 0 head, 1 root of the tail.
    pub(super) fn shake_roll(&self, u: f32) -> f32 {
        let l = &self.d.shake; if l[0] + l[2] < 1e-4 { return 0.0; }
        let level = if u < 0.5 { mix(l[0], l[1], u * 2.0) } else { mix(l[1], l[2], u * 2.0 - 1.0) };
        level * mix(0.40, 0.32, u) * (self.d.shake_ph * TAU - u * 2.4).sin()
    }
    /// 0..1 swing of the wag, positive to the dog's left; `wag_side` pulls its middle to the right.
    pub(super) fn wag(&self) -> f32 { let s = (self.d.wag_ph * TAU).sin(); s - 0.35 * self.d.s.wag_side }
    /// The moment of a bark in which the breath comes out.
    pub(super) fn bark(&self, s: &CatPose) -> f32 {
        if !self.is_dog() || s.act != Act::Meow { return 0.0; }
        let t = s.act_t.clamp(0.0, 1.0); smooth(t / 0.20) * smooth((0.72 - t) / 0.40)
    }
    /// Lift of the root, curl of the two parts, sideways wrap, and the slow swing of a tail at rest.
    pub(super) fn dog_tail(&self, sit: f32, loaf: f32, sleep: f32) -> (f32, [f32; 2], f32, (f32, f32)) {
        let d = &self.d.s; let shape = self.dog_shape.unwrap_or_default(); let (c, brush) = (sat(shape.curl), sat(-shape.curl));
        let mv = sat(self.speed / 0.6); let (gal, down) = (self.gallop, sat(self.down.x)); let trot = self.trot * (1.0 - gal);
        // Joint by joint the same curl looks tighter on a shorter tail.
        let round = 0.27 * c * c + 0.03;
        let mut root = mix(mix(-0.72, -0.40, mv), 0.95, smooth(c)); let mut curl = [round, round];
        let to = |x: &mut f32, c: &mut [f32; 2], w: f32, r: f32, k: f32| { let w = sat(w); *x = mix(*x, r, w); for c in c { *c = mix(*c, k, w); } };
        to(&mut root, &mut curl, brush, mix(-0.62, -0.30, mv), 0.055);
        to(&mut root, &mut curl, trot, mix(-0.12, 1.0, c), mix(0.03, round, c));
        to(&mut root, &mut curl, gal, mix(0.05, 0.5, c), mix(0.01, 0.10, c));
        to(&mut root, &mut curl, d.wag * 0.8, mix(0.25, 0.95, c), mix(0.02, round, c));
        to(&mut root, &mut curl, d.bow.max(d.wait), mix(0.75, 1.05, c), mix(0.02, round, c));
        to(&mut root, &mut curl, d.growl, mix(0.70, 1.05, c), mix(0.0, round * 0.8, c));
        to(&mut root, &mut curl, d.sniff * 0.6, mix(-0.10, 0.9, c), mix(0.03, round, c));
        to(&mut root, &mut curl, self.air, 0.3, 0.03);
        let lying = sit.max(loaf); to(&mut root, &mut curl, lying, -0.10 * loaf * (1.0 - sleep), 0.0); to(&mut root, &mut curl, down, -0.1, 0.0);
        to(&mut root, &mut curl, (d.cower * 1.2).max(d.whine * 0.45), -1.45, -0.10);
        // A high stiff tail quivers; a relaxed one hardly moves of itself.
        let swing = if d.growl > 0.3 { (0.030 * d.growl, 4.2) } else { (0.012, 0.25) };
        (root, curl, sit * 0.03 + loaf * 0.05 + sleep * 0.03, swing)
    }
    /// Ears: one bone each, modelled standing out sideways and turned up or down from there.
    pub(super) fn dog_ears(&mut self, s: &CatPose, h: f32) {
        let d = self.d.s; let shape = self.dog_shape.unwrap_or_default(); let up = shape.ears.clamp(0.0, 1.2);
        let y = self.pos.y / self.scale + self.p[SKULL].y; let v = damp(self.d.head.1, ((y - self.d.head.0) / h).clamp(-6.0, 6.0), 40.0, h);
        let acc = ((v - self.d.head.1) / h).clamp(-40.0, 40.0); self.d.head = (y, v);
        let back = sat((d.cower).max(d.whine * 0.7).max(d.bow * 0.15).max(self.gallop * 0.75).max(self.sg.ears_back).max(if s.act == Act::Hit { 1.0 } else { 0.0 }));
        let alert = sat(d.wait.max(if s.look.is_some() { 0.5 } else { 0.0 }).max(d.growl * 0.6)) * (1.0 - back);
        for k in 0..2 {
            let sd = side(k); if self.rng.f() < h * 0.30 { self.ear_turn[k] = (self.rng.f() - 0.4) * 0.5; }
            let often = sat(s.signs.ear_flick[k]); if often > 0.01 { self.flick[k] -= h * (0.6 + 2.6 * often); if self.flick[k] < 0.0 { self.flick[k] = 0.5 + self.rng.f(); self.ears[k].v += 13.0; } } else { self.flick[k] = 0.05; }
            // Hanging ears are pendulums; pricked ones are held.
            let loose = 1.0 - 0.8 * up; let fling = self.d.shake[0] * (self.d.shake_ph * TAU - 1.0).sin() * sd * 420.0 * loose;
            let flop = self.ears[k].step(self.ear_turn[k] * up * 0.4, mix(3.0, 5.0, up), mix(0.35, 0.6, up), -acc * 3.2 * loose + fling, h).clamp(-0.8, 1.1);
            let rise = mix(-1.22, 0.78, up) + alert * mix(0.22, 0.12, up) - back * mix(0.10, 0.95, up) + flop;
            self.local[EARS[k]] = ry(sd * (back * mix(0.55, 0.95, up) - alert * 0.18 + self.ear_turn[k] * 0.4 * up)) * rz(sd * rise); self.fk(EARS[k], EARS[k]);
        }
    }
    pub(super) fn dog_jaw(&mut self, s: &CatPose, h: f32) -> f32 {
        let d = self.d.s; let a = s.act_t.clamp(0.0, 1.0); let breath = (self.d.pant_ph * TAU).sin();
        let act = match s.act { Act::Meow => 0.52 * self.bark(s), Act::Bite => 0.72 * smooth(a / 0.35) * smooth((0.72 - a) / 0.14), Act::Eat => 0.09 + 0.09 * (self.time * 13.0).sin(), Act::Groom => 0.10 + 0.05 * (self.time * 9.0).sin(), _ => 0.0 };
        let pant = d.pant * (1.0 - d.growl) * (1.0 - self.act_w * (s.act != Act::None) as u8 as f32);
        self.frame.tongue = damp(self.frame.tongue, sat(sat(self.sg.lick) * smooth(0.5 + 0.8 * (self.time * TAU * 1.25 + 0.4).sin()) + pant * (0.85 + 0.15 * breath)), 22.0, h);
        act.max(pant * (0.24 + 0.03 * breath)).max(d.growl * (0.085 + 0.012 * (self.time * 57.0).sin())).max(d.whine * 0.05 * (0.5 + 0.5 * (self.time * 7.0).sin()))
    }
    /// The upper lips: pulled up and back over the teeth, trembling, in a snarl.
    pub(super) fn dog_lips(&mut self, s: &CatPose, h: f32) {
        let snarl = self.d.s.growl.max(if s.act == Act::Bite { bell(s.act_t) } else { 0.0 }).max(self.bark(s) * 0.45);
        let size = self.rest.warp[SKULL].y_axis.y;
        for (k, b) in LIPS.into_iter().enumerate() {
            self.place(b); let sd = side(k);
            let x = self.mus_at_lip(k, snarl * (1.0 + 0.10 * (self.time * 61.0 + k as f32).sin() * self.d.s.growl), h);
            self.p[b] += self.q[SKULL] * (vec3(sd * 0.0015, 0.0085, -0.004) * size * x); self.q[b] = (self.q[SKULL] * rx(-0.16 * x)).normalize();
        }
    }
    fn mus_at_lip(&mut self, k: usize, to: f32, h: f32) -> f32 { self.soft[k + 1].x.y = damp(self.soft[k + 1].x.y, to, 22.0, h); self.soft[k + 1].x.y }
}
