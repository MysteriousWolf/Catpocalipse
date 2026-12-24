//! Sounds that are worked out, not recorded: blows, things that break, horns,
//! wings. No free recording was at hand for them. They are written once, when
//! the bank is made, and played like the short recordings. Real recordings can
//! take their place one by one.

use crate::bank::{Clip, Kind, RATE, Shape};
use crate::rng::Rng;
use std::f32::consts::{PI, TAU};

/// Something that happens, as opposed to something an animal says.
/// All of these are synthesised.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Effect {
    /// Paws push off.
    Jump,
    /// The weight of a body coming down. [`crate::Sounds::land`] adds the ground.
    Thud,
    /// A paw through the air.
    Swipe,
    /// A paw that meets fur.
    Blow,
    /// Claws take hold.
    Grab,
    /// Claws drawn down a post, several times.
    Scratch,
    Eat,
    /// Leaving a scent mark.
    Mark,
    /// A special ability begins.
    Ability,
    /// A mouse.
    Squeak,
    /// A pigeon takes off.
    Flap,
    /// A pigeon talks.
    Coo,
    Horn,
    /// Pots, bowls, gnomes.
    BreakPot,
    /// Bottles and greenhouses.
    BreakGlass,
    /// Crates, fences, trellises.
    BreakWood,
    /// Bins and letterboxes.
    BreakMetal,
    /// Cardboard boxes.
    BreakBox,
}

impl Effect {
    pub const ALL: [Effect; 18] = {
        use Effect::*;
        [
            Jump, Thud, Swipe, Blow, Grab, Scratch, Eat, Mark, Ability, Squeak, Flap, Coo, Horn, BreakPot, BreakGlass, BreakWood,
            BreakMetal, BreakBox,
        ]
    };
    /// Loudness against a normal meow, and how far it carries in metres.
    pub(crate) fn level(self) -> (f32, f32) {
        use Effect::*;
        match self {
            Jump | Mark => (0.16, 14.0),
            Grab | Swipe => (0.28, 16.0),
            Thud => (0.45, 20.0),
            Scratch | Eat => (0.28, 18.0),
            Blow => (0.6, 26.0),
            Ability => (0.35, 20.0),
            Squeak => (0.22, 22.0),
            Coo => (0.3, 35.0),
            Flap => (0.45, 35.0),
            Horn => (0.75, 160.0),
            BreakBox => (0.5, 35.0),
            _ => (0.8, 70.0),
        }
    }
}

/// A sound being put together.
struct Draft {
    x: Vec<f32>,
    r: Rng,
}

impl Draft {
    fn new(seconds: f32, seed: u64) -> Draft {
        Draft { x: vec![0.0; (seconds * RATE) as usize], r: Rng::new(seed) }
    }
    fn add(&mut self, from: f32, seconds: f32, mut f: impl FnMut(f32, &mut Rng) -> f32) {
        let a = (from.max(0.0) * RATE) as usize;
        for (i, o) in self.x.iter_mut().skip(a).take((seconds * RATE) as usize).enumerate() {
            *o += f(i as f32 / RATE, &mut self.r);
        }
    }
    /// Noise between `lo` and `hi` Hz that rises in `rise` seconds and fades by `fall`.
    fn noise(&mut self, from: f32, rise: f32, fall: f32, lo: f32, hi: f32, amp: f32) {
        let k = |hz: f32| 1.0 - (-TAU * hz / RATE).exp();
        let (kl, kh) = (k(lo), k(hi));
        let (mut a, mut b, mut c, mut d) = (0.0, 0.0, 0.0, 0.0);
        // The narrower the band, the less is left of it.
        let amp = amp * (RATE * 0.5 / (hi - lo).max(50.0)).sqrt().min(8.0);
        let (sink, mut left) = ((-1.0 / (fall * RATE)).exp(), 1.0f32);
        self.add(from, rise + fall * 6.0, |t, r| {
            if t > rise {
                left *= sink;
            }
            a += ((r.unit() * 2.0 - 1.0) - a) * kh;
            b += (a - b) * kh;
            c += (b - c) * kl;
            d += (b - c - d) * kl;
            (b - c - d) * amp * (t / rise).min(1.0) * left
        });
    }
    /// One tone of something struck.
    fn ring(&mut self, from: f32, hz: f32, fall: f32, amp: f32) {
        if hz < RATE * 0.45 {
            // A pointer that turns and shrinks a little with every sample.
            let (sin, cos) = (TAU * hz / RATE).sin_cos();
            let sink = (-1.0 / (fall * RATE)).exp();
            let (mut x, mut y) = (amp, 0.0f32);
            self.add(from, fall * 6.0, |t, _| {
                let v = y * (t * 2000.0).min(1.0);
                (x, y) = ((x * cos - y * sin) * sink, (x * sin + y * cos) * sink);
                v
            });
        }
    }
    /// Something struck: a click and a few tones that do not belong together.
    fn struck(&mut self, from: f32, tones: &[f32], hz: f32, fall: f32, amp: f32) {
        for (i, t) in tones.iter().enumerate() {
            let (hz, a) = (hz * t * self.r.between(0.97, 1.03), self.r.between(0.5, 1.0) / (1.0 + i as f32 * 0.4));
            self.ring(from, hz, fall / (1.0 + i as f32 * 0.35), amp * a);
        }
        self.noise(from, 0.0005, 0.004, 800.0, 9000.0, amp * 0.5);
    }
}

/// Tones of a plate or shard, against the lowest.
const PLATE: [f32; 6] = [1.0, 1.59, 2.14, 2.92, 3.6, 4.7];
/// Tones of a bar of wood.
const BAR: [f32; 4] = [1.0, 2.76, 5.4, 8.93];

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A tone with overtones whose pitch follows `hz(0..1)`.
fn sung(d: &mut Draft, from: f32, seconds: f32, amp: f32, tones: &[f32], hz: impl Fn(f32) -> f32) {
    let mut turn = 0.0f32;
    d.add(from, seconds, |t, _| {
        let p = t / seconds;
        turn += hz(p) / RATE;
        let v: f32 = tones.iter().enumerate().map(|(i, a)| (TAU * turn * (i + 1) as f32).sin() * a).sum();
        v * amp * (PI * p).sin().max(0.0).powf(0.6)
    });
}

fn draw(e: Effect, take: u64) -> Vec<f32> {
    let mut d = Draft::new(2.2, (e as u64) << 8 | take);
    let v = d.r.between(0.88, 1.14);
    match e {
        Effect::Jump => {
            d.noise(0.0, 0.012, 0.03, 150.0, 900.0, 0.8);
            d.noise(0.03, 0.05, 0.05, 500.0 * v, 2600.0 * v, 0.35);
        }
        Effect::Thud => {
            let mut turn = 0.0;
            d.add(0.0, 0.3, |t, _| {
                turn += (62.0 + 90.0 * (-t / 0.02).exp()) * v / RATE;
                (TAU * turn).sin() * (-t / 0.05).exp() * (t * 500.0).min(1.0)
            });
            d.noise(0.0, 0.002, 0.025, 120.0, 1200.0, 0.6);
            d.noise(0.018 * v, 0.002, 0.02, 120.0, 900.0, 0.35);
        }
        Effect::Swipe => {
            d.noise(0.0, 0.07 * v, 0.03, 700.0 * v, 3200.0 * v, 0.6);
            d.noise(0.04, 0.05 * v, 0.018, 2500.0 * v, 7000.0, 0.35);
        }
        Effect::Blow => {
            let mut turn = 0.0;
            d.add(0.0, 0.2, |t, _| {
                turn += (95.0 + 160.0 * (-t / 0.012).exp()) * v / RATE;
                (TAU * turn).sin() * (-t / 0.035).exp() * (t * 900.0).min(1.0)
            });
            d.noise(0.0, 0.001, 0.02, 300.0, 2600.0, 0.9);
            d.noise(0.012, 0.004, 0.035, 1500.0, 6000.0, 0.2);
        }
        Effect::Grab => {
            for i in 0..4 {
                let t = i as f32 * 0.016 + d.r.unit() * 0.008;
                d.noise(t, 0.001, 0.007, 1200.0 * v, 6000.0, 0.7 - 0.1 * i as f32);
            }
            d.noise(0.0, 0.004, 0.03, 200.0, 900.0, 0.5);
        }
        Effect::Scratch => {
            for i in 0..4 {
                let from = i as f32 * 0.27 * v + d.r.unit() * 0.03;
                // Claws skip along the grain: many tiny ticks, faster in the middle.
                let mut t = 0.0;
                while t < 0.17 {
                    let hard = (PI * t / 0.17).sin();
                    let (lo, a) = (d.r.between(900.0, 1700.0), d.r.between(0.25, 0.8) * hard);
                    d.noise(from + t, 0.0008, 0.0035, lo, 6500.0, a);
                    t += d.r.between(0.004, 0.009) / (0.5 + hard);
                }
            }
        }
        Effect::Eat => {
            let mut t = 0.0;
            for _ in 0..6 {
                // A crunch, then the soft smack of the mouth opening.
                for _ in 0..5 {
                    let (at, a) = (t + d.r.unit() * 0.045, d.r.between(0.2, 0.7));
                    d.noise(at, 0.001, 0.006, 900.0 * v, 5000.0, a);
                }
                d.noise(t + 0.11, 0.012, 0.014, 350.0, 1800.0 * v, 0.3);
                t += d.r.between(0.22, 0.31);
            }
        }
        Effect::Mark => {
            d.noise(0.0, 0.06, 0.09, 2500.0 * v, 9000.0, 0.4);
            d.noise(0.16, 0.05, 0.07, 2500.0, 9000.0, 0.25);
        }
        Effect::Ability => {
            d.noise(0.0, 0.22, 0.07, 300.0, 2400.0 * v, 0.5);
            sung(&mut d, 0.0, 0.42, 0.35, &[1.0, 0.4, 0.2], |p| 180.0 * v * 2f32.powf(1.6 * p));
            for (i, s) in [1.0, 1.5, 2.0].iter().enumerate() {
                d.ring(0.24 + 0.03 * i as f32, 660.0 * s, 0.13, 0.2);
            }
        }
        Effect::Squeak => {
            let mut t = 0.0;
            for _ in 0..2 + take as usize % 3 {
                let (hz, long) = (d.r.between(4200.0, 5600.0), d.r.between(0.04, 0.09));
                sung(&mut d, t, long, 0.6, &[1.0, 0.25, 0.08], |p| hz * (1.0 + 0.35 * (PI * (p * 0.8 + 0.1)).sin()));
                t += long + d.r.between(0.03, 0.09);
            }
        }
        Effect::Flap => {
            let mut t = 0.0;
            for i in 0..9 {
                let far = (-(i as f32) / 6.0).exp();
                d.noise(t, 0.008, 0.016, 350.0 * v, 2600.0, 0.9 * far);
                // The tips clap together, and the feathers whistle.
                d.noise(t + 0.004, 0.0008, 0.005, 1200.0, 7000.0, 0.8 * far);
                d.noise(t + 0.03, 0.02, 0.015, 1700.0 * v, 2500.0 * v, 0.12 * far);
                t += d.r.between(0.085, 0.1) + 0.003 * i as f32;
            }
        }
        Effect::Coo => {
            // "Coo-COO-coo", low and nearly without overtones.
            for (from, long, hz, a) in [(0.0, 0.28, 430.0, 0.5), (0.36, 0.62, 480.0, 1.0), (1.08, 0.3, 420.0, 0.6)] {
                sung(&mut d, from, long, a * 0.6, &[1.0, 0.12, 0.05], |p| {
                    hz * v * (0.92 + 0.1 * (PI * p).sin()) * (1.0 + 0.02 * (TAU * 21.0 * long * p).sin())
                });
                d.noise(from, long * 0.4, long * 0.12, 350.0, 700.0, 0.03 * a);
            }
        }
        Effect::Horn => {
            // Two notes a third apart, as most cars have, pressed once or twice.
            let press: &[(f32, f32)] = if take == 1 { &[(0.0, 0.16), (0.26, 0.55)] } else { &[(0.0, 0.62)] };
            for &(from, long) in press {
                for hz in [415.0 * v, 415.0 * 1.26 * v] {
                    // The horn's bell favours what lies near 2100 Hz.
                    let throat: [f32; 13] = std::array::from_fn(|h| 1.0 / (1.0 + ((hz * (h + 1) as f32 - 2100.0) / 900.0).powi(2)));
                    d.add(from, long, |t, _| {
                        let open = (t / 0.018).min((long - t) / 0.03).clamp(0.0, 1.0);
                        // Overtones by turning on from the one before.
                        let (sin, cos) = (TAU * (hz * t).fract()).sin_cos();
                        let (mut x, mut y, mut w) = (cos, sin, 0.0);
                        for (h, a) in throat.iter().enumerate() {
                            w += y * (a + 0.35 / (h + 1) as f32);
                            (x, y) = (x * cos - y * sin, x * sin + y * cos);
                        }
                        w * open * 0.2
                    });
                }
            }
        }
        Effect::BreakPot => {
            d.noise(0.0, 0.0008, 0.03, 300.0, 5000.0, 1.0);
            d.struck(0.0, &PLATE, 620.0 * v, 0.05, 0.6);
            for _ in 0..16 {
                let t = 0.03 + d.r.unit().powi(2) * 0.8;
                let (hz, a) = (d.r.between(1100.0, 3200.0), 0.4 * (-t / 0.35).exp() * d.r.between(0.3, 1.0));
                d.struck(t, &PLATE[..4], hz, 0.022, a);
            }
        }
        Effect::BreakGlass => {
            d.noise(0.0, 0.0005, 0.05, 2200.0, 12000.0, 1.0);
            d.struck(0.0, &PLATE, 1900.0 * v, 0.07, 0.5);
            for _ in 0..34 {
                let t = 0.015 + d.r.unit().powi(2) * 1.1;
                let (hz, a) = (d.r.between(2600.0, 7500.0), 0.33 * (-t / 0.4).exp() * d.r.between(0.2, 1.0));
                let fall = d.r.between(0.03, 0.1);
                d.struck(t, &PLATE[..3], hz, fall, a);
            }
        }
        Effect::BreakWood => {
            // The crack, splinters, then the boards come down.
            for i in 0..7 {
                let (t, a) = (i as f32 * 0.011 + d.r.unit() * 0.01, 1.0 / (1.0 + i as f32 * 0.5));
                d.noise(t, 0.0005, 0.007, 500.0, 6500.0, a);
            }
            d.struck(0.0, &BAR, 210.0 * v, 0.06, 0.8);
            for i in 0..5 {
                let (t, hz) = (0.16 + i as f32 * 0.09 + d.r.unit() * 0.07, d.r.between(240.0, 520.0));
                d.struck(t, &BAR, hz, 0.04, 0.55 * 0.72f32.powi(i));
            }
        }
        Effect::BreakMetal => {
            let hz = 190.0 * v;
            for (i, t) in [0.0, 0.21, 0.34, 0.43, 0.49].iter().enumerate() {
                let t = t + d.r.unit() * 0.02;
                let a = 0.8 * 0.62f32.powi(i as i32);
                d.struck(t, &[1.0, 1.52, 2.31, 3.17, 4.4, 5.9, 7.7], hz, 0.28, a);
                d.noise(t, 0.0008, 0.02, 500.0, 7000.0, a * 0.6);
            }
        }
        Effect::BreakBox => {
            d.noise(0.0, 0.002, 0.03, 150.0, 1300.0, 1.0);
            for _ in 0..12 {
                let t = d.r.unit() * 0.3;
                let a = d.r.between(0.1, 0.4) * (1.0 - t * 2.5);
                d.noise(t, 0.002, 0.012, 500.0, 3500.0 * v, a);
            }
        }
    }
    finish(d.x, 0.7)
}

/// Cuts the silent end off and sets the loudest point.
fn finish(mut x: Vec<f32>, peak: f32) -> Vec<f32> {
    let top = x.iter().fold(1e-6f32, |a, v| a.max(v.abs()));
    let end = x.iter().rposition(|v| v.abs() > top * 0.003).map_or(1, |i| i + 1);
    x.truncate(end);
    let n = x.len();
    let fade = (0.01 * RATE) as usize;
    for (i, v) in x.iter_mut().enumerate() {
        *v *= peak / top * ((n - i) as f32 / fade as f32).min(1.0);
    }
    x
}

/// Wind or waves, for as long as no recording of them is in the bank.
fn weather(kind: Kind) -> Vec<f32> {
    let mut r = Rng::new(kind as u64 + 70);
    let n = (18.0 * RATE) as usize;
    let mut x = Vec::with_capacity(n);
    let (mut a, mut b, mut deep) = (0.0f32, 0.0f32, 0.0f32);
    let (mut goal, mut gust) = (0.4f32, 0.4f32);
    for i in 0..n {
        let t = i as f32 / RATE;
        let w = r.unit() * 2.0 - 1.0;
        if kind == Kind::Waves {
            // A wave every six seconds or so: it swells, breaks and runs out.
            if i % 64 == 0 {
                let p = (t / 6.0 + 0.04 * (t * 0.9).sin()).fract();
                goal = if p < 0.35 { smooth(p / 0.35) } else { (-(p - 0.35) * 5.0).exp() };
            }
            gust += (goal - gust) * 0.0006;
            a += (w - a) * (0.03 + 0.4 * gust * gust);
            deep += (w - deep) * 0.012;
            x.push(a * (0.12 + 0.8 * gust) + deep * 0.9);
        } else {
            if i % 9000 == 0 {
                goal = r.between(0.12, 1.0);
            }
            gust += (goal - gust) * 0.00006;
            // A soft resonance that climbs with every gust.
            let f = TAU * (170.0 + 420.0 * gust) / RATE;
            a += f * b;
            b += f * (w * 0.6 - a - 0.55 * b);
            deep += (w - deep) * 0.01;
            x.push(a * (0.15 + gust) + deep * 0.5);
        }
    }
    let rms = (x.iter().map(|v| v * v).sum::<f32>() / n as f32).sqrt();
    // As loud as the recorded rain.
    x.iter_mut().for_each(|v| *v = (*v * 0.063 / rms).clamp(-0.9, 0.9));
    x
}

/// Adds everything that is made here to the recordings.
pub(crate) fn add_to(clips: &mut Vec<Clip>) {
    for kind in [Kind::Wind, Kind::Waves] {
        if clips.iter().all(|c| c.kind != kind) {
            clips.push(Clip::made("made_weather", kind, Shape::Loop, 0, weather(kind)));
        }
    }
    for e in Effect::ALL {
        for take in 0..3 {
            clips.push(Clip::made("made_effect", Kind::Made, Shape::Hit, e as u8, draw(e, take)));
        }
    }
}
