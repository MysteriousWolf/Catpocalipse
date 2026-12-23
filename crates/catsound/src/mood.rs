//! What an animal says when it feels a certain way: which kinds of call, in
//! what order, and how each one is bent.
//!
//! What is taken from research (abstracts read through PubMed):
//! - Trills and squeaks were only heard in pleasant situations, never in bad
//!   ones: https://doi.org/10.3390/ani9110878
//! - Purrs run at 25 to 30 Hz (https://doi.org/10.1016/j.cub.2023.09.014) and
//!   tell cats apart better than meows, which vary far more with the situation:
//!   https://doi.org/10.1038/s41598-025-31536-7
//! - Barks: pitch and the pauses between them decide which feeling people hear
//!   (https://doi.org/10.1037/0735-7036.119.2.136); low ones sound aggressive
//!   (https://doi.org/10.1186/s12862-024-02198-2).
//!
//! The melodies and all other numbers are our own choice.

use crate::bank::{Bank, Kind, Shape};
use crate::rng::Rng;
use crate::voice::{Species, Voice};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    Calm,
    Friendly,
    Afraid,
    Angry,
    Sad,
    Playful,
}

impl Mood {
    pub const ALL: [Mood; 6] =
        [Mood::Calm, Mood::Friendly, Mood::Afraid, Mood::Angry, Mood::Sad, Mood::Playful];
}

/// One sound, ready for the audio side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Call {
    pub clip: u16,
    /// Seconds until it starts.
    pub wait: f32,
    pub gain: f32,
    /// Pitch at the start, in the middle and at the end, against the recording.
    pub pitch: [f32; 3],
    /// Body size as heard, against the recording: above 1 is smaller.
    pub body: f32,
    /// Length against the recording.
    pub stretch: f32,
    /// How far the recording's own melody swings: 1 as it is, 0 flat.
    pub lilt: f32,
    pub rough: f32,
    /// Dull to bright, in dB.
    pub tone: f32,
    /// Shiver of the voice, 0..1.
    pub tremble: f32,
    /// The rolling "rrr" of a trill, 0..1.
    pub roll: f32,
    /// Part of the recording to play, 0..1.
    pub part: [f32; 2],
    /// How much the player needs to hear it: ducks the music.
    pub weight: f32,
}

pub const MOST: usize = 8;

/// A whole utterance.
#[derive(Clone, Debug, Default)]
pub struct Plan {
    calls: [Option<Call>; MOST],
    kinds: [Option<Kind>; MOST],
    pub seconds: f32,
}

impl Plan {
    pub fn calls(&self) -> impl Iterator<Item = (Kind, Call)> + '_ {
        self.kinds.iter().zip(&self.calls).filter_map(|(k, c)| Some(((*k)?, (*c)?)))
    }
}

/// Remembers which recordings were used last.
#[derive(Clone, Copy, Debug, Default)]
pub struct Memory([u16; 6]);

impl Memory {
    fn note(&mut self, clip: u16) {
        self.0.rotate_right(1);
        self.0[0] = clip + 1;
    }
    fn age(&self, clip: usize) -> usize {
        self.0.iter().position(|&c| c as usize == clip + 1).unwrap_or(9)
    }
}

/// How one kind of call is meant, before chance and the animal's voice.
#[derive(Clone, Copy)]
struct Way {
    kind: Kind,
    pitch: [f32; 3],
    stretch: f32,
    gain: f32,
    rough: f32,
    tone: f32,
    tremble: f32,
    lilt: f32,
    /// Pause before it, in seconds.
    pause: f32,
}

const fn way(kind: Kind) -> Way {
    Way { kind, pitch: [1.0; 3], stretch: 1.0, gain: 1.0, rough: 0.0, tone: 0.0, tremble: 0.0, lilt: 1.0, pause: 0.0 }
}

struct Writer<'a> {
    bank: &'a Bank,
    voice: &'a Voice,
    rng: &'a mut Rng,
    memory: &'a mut Memory,
    plan: Plan,
    n: usize,
    weight: f32,
}

/// What to use when a kind of call was never recorded: the nearest real one,
/// bent towards it. The table is short on purpose.
fn stand_in(bank: &Bank, kind: Kind) -> Kind {
    let next = |k: Kind| match k {
        Kind::Mew | Kind::Trill | Kind::Yowl | Kind::Chatter => Kind::Meow,
        // A dog's growl through a smaller throat is the closest thing there is.
        Kind::Growl => Kind::DogGrowl,
        Kind::Whine => Kind::Mew,
        k => k,
    };
    let mut k = kind;
    for _ in 0..4 {
        if bank.has(k) {
            return k;
        }
        k = next(k);
    }
    k
}

impl Writer<'_> {
    fn choose(&mut self, kind: Kind) -> Option<usize> {
        // An animal keeps to the recordings of one animal for most of what it
        // says, and never says the same recording twice in a row.
        let whos: u32 = self.bank.of(kind).fold(0, |a, (_, c)| a | 1 << c.who);
        let nth = Rng::new(self.voice.id as u64 ^ (kind as u64) << 33).next() % whos.count_ones().max(1);
        let mine = (0..32).filter(|b| whos >> b & 1 == 1).nth(nth as usize).unwrap_or(0) as u8;
        let worth = |i: usize, who: u8, m: &Memory| {
            let near = if who == mine { 6.0 } else { 1.0 };
            near * match m.age(i) {
                0 => 0.001,
                1 => 0.25,
                2 => 0.6,
                _ => 1.0,
            }
        };
        let sum: f32 = self.bank.of(kind).map(|(i, c)| worth(i, c.who, self.memory)).sum();
        let mut at = self.rng.unit() * sum;
        let mut last = None;
        for (i, c) in self.bank.of(kind) {
            last = Some(i);
            at -= worth(i, c.who, self.memory);
            if at <= 0.0 {
                break;
            }
        }
        last
    }

    fn say(&mut self, w: Way) {
        if self.n == MOST {
            return;
        }
        let v = *self.voice;
        // Kittens mew where a grown cat meows.
        let kind = match w.kind {
            Kind::Meow if v.is_kitten() => Kind::Mew,
            k => k,
        };
        let mut real = stand_in(self.bank, kind);
        // One recording is too few to stay fresh, so half the time a meow is
        // bent into the same shape instead.
        if real == kind
            && matches!(kind, Kind::Trill | Kind::Mew)
            && self.bank.of(kind).count() < 3
            && self.bank.has(Kind::Meow)
            && self.rng.chance(0.5)
        {
            real = Kind::Meow;
        }
        let Some(clip) = self.choose(real) else { return };
        self.memory.note(clip as u16);
        let c = &self.bank.clips[clip];
        let r = &mut *self.rng;
        let mut p = w.pitch;
        // The recording of a kitten already sounds like one.
        let young = if real == Kind::Mew { 1.0 - v.age.min(1.0) } else { 0.0 };
        let shift = 2f32.powf(r.bell() * 0.13 - young * 0.75);
        for p in &mut p {
            *p *= v.pitch * shift * 2f32.powf(r.bell() * 0.09);
        }
        let mut body = v.body * 2f32.powf(r.bell() * 0.03 - young * 0.42);
        let mut stretch = w.stretch / v.pace * 2f32.powf(r.bell() * 0.3);
        let (mut roll, mut part, gain) = (0.0, [0.0, 1.0], w.gain);
        if real != kind {
            match kind {
                // The start of a meow, short, rolling and rising.
                Kind::Trill => {
                    roll = 0.8;
                    stretch *= 0.6;
                    part = [0.05, 0.75];
                    p = [p[0] * 0.85, p[1], p[2] * 1.15];
                }
                Kind::Yowl => {
                    stretch *= 1.9;
                    p = [p[0] * 0.8, p[1] * 0.92, p[2] * 0.75];
                }
                Kind::Chatter => {
                    stretch *= 0.3;
                    part = [0.1, 0.5];
                }
                Kind::Growl => body *= 1.35,
                _ => {}
            }
        }
        // Noise keeps to small changes: a hiss has no pitch, only a colour.
        if c.shape == Shape::Noise {
            body *= (p[1] * 0.5 + 0.5).clamp(0.75, 1.35) / v.body.powf(0.4);
        }
        // Only so much can be bent before it stops sounding real.
        for p in &mut p {
            *p = p.clamp(0.5, 2.1);
        }
        let stretch = if c.shape == Shape::Hit { 1.0 } else { stretch.clamp(0.4, 2.4) };
        let mut wait = self.plan.seconds + w.pause * r.between(0.75, 1.3);
        if self.n == 0 {
            wait = r.between(0.0, 0.04);
        }
        let call = Call {
            clip: clip as u16,
            wait,
            gain: gain * 10f32.powf(r.bell() * 1.5 / 20.0),
            pitch: p,
            body: body.clamp(0.6, 1.7),
            stretch,
            lilt: (w.lilt * v.lilt * r.between(0.85, 1.2)).clamp(0.0, 2.0),
            rough: (w.rough + v.rough * (1.0 - w.rough)).clamp(0.0, 1.0),
            tone: w.tone + v.tone + r.bell() * 1.5,
            tremble: w.tremble,
            roll,
            part,
            weight: self.weight,
        };
        let speed = if c.shape == Shape::Hit { p[1] * call.body } else { 1.0 };
        let secs = c.seconds() * (part[1] - part[0]) * stretch / speed;
        self.plan.seconds = wait + secs;
        self.plan.calls[self.n] = Some(call);
        self.plan.kinds[self.n] = Some(kind);
        self.n += 1;
    }
}

/// Decides what `voice` says. `much` is how strongly it feels, 0..1.
pub fn plan(bank: &Bank, voice: &Voice, mood: Mood, much: f32, rng: &mut Rng, memory: &mut Memory) -> Plan {
    let x = if much.is_finite() { much.clamp(0.0, 1.0) } else { 0.5 };
    let weight = match mood {
        Mood::Angry | Mood::Afraid => 0.35 + 0.65 * x,
        Mood::Sad => 0.3 + 0.4 * x,
        _ => 0.2 + 0.3 * x,
    };
    let mut w = Writer { bank, voice, rng, memory, plan: Plan::default(), n: 0, weight };
    match voice.species {
        Species::Cat => cat(&mut w, mood, x),
        Species::Dog => dog(&mut w, mood, x),
        Species::Songbird => bird(&mut w, Kind::Songbird, mood, x),
        Species::Pigeon => bird(&mut w, Kind::Pigeon, mood, x),
        Species::Gull => bird(&mut w, Kind::Gull, mood, x),
        Species::Crow => bird(&mut w, Kind::Crow, mood, x),
    }
    w.plan
}

fn cat(w: &mut Writer, mood: Mood, x: f32) {
    use Kind::*;
    let meow = way(Meow);
    match mood {
        // Short, low, half asleep. Falls a little.
        Mood::Calm => {
            if w.rng.chance(0.35) {
                w.say(Way { gain: 0.4 + 0.2 * x, stretch: 0.9, tone: -2.0, ..way(Trill) });
            } else {
                w.say(Way {
                    pitch: [0.92, 0.95, 0.85],
                    stretch: 0.75 + 0.15 * x,
                    gain: 0.42 + 0.2 * x,
                    tone: -3.0,
                    lilt: 0.8,
                    ..meow
                });
            }
        }
        // Rolling greeting, then a meow that goes up like a question.
        Mood::Friendly => {
            if w.rng.chance(0.55 + 0.4 * x) {
                w.say(Way { pitch: [0.95, 1.0, 1.1], gain: 0.6 + 0.2 * x, ..way(Trill) });
            }
            if w.n == 0 || w.rng.chance(0.35 + 0.5 * x) {
                w.say(Way {
                    pitch: [0.96, 1.06, 1.16 + 0.12 * x],
                    stretch: 0.85,
                    gain: 0.6 + 0.25 * x,
                    tone: 1.0,
                    pause: 0.16,
                    ..meow
                });
            }
            if x > 0.75 && w.rng.chance(0.4) {
                w.say(Way { pitch: [1.0, 1.1, 1.25], gain: 0.7, stretch: 0.8, pause: 0.3, ..way(Trill) });
            }
        }
        // A little fear is small, high, shaking calls; much fear is a low
        // growl that bursts into hisses.
        Mood::Afraid => {
            if x < 0.45 {
                for i in 0..1 + w.rng.chance(0.5 + x) as usize {
                    w.say(Way {
                        pitch: [1.12, 1.2, 1.02],
                        stretch: 0.7,
                        gain: 0.45 + 0.3 * x,
                        tone: -1.0,
                        tremble: 0.5 + x,
                        pause: 0.35 + 0.2 * i as f32,
                        ..meow
                    });
                }
            } else {
                if w.rng.chance(0.75) {
                    w.say(Way { pitch: [1.05, 1.1, 1.15], stretch: 0.8, gain: 0.45 + 0.2 * x, tremble: 0.3, ..way(Growl) });
                }
                w.say(Way { pitch: [1.08; 3], stretch: 0.7 + 0.4 * x, gain: 0.7 + 0.3 * x, tone: 1.0, pause: 0.02, ..way(Hiss) });
                if x > 0.8 && w.rng.chance(0.6) {
                    w.say(Way { pitch: [1.15; 3], stretch: 0.55, gain: 0.95, tone: 2.0, pause: 0.25, ..way(Hiss) });
                }
            }
        }
        // A growl warns, a hiss threatens, a wail means it is about to start.
        Mood::Angry => {
            if x < 0.35 {
                w.say(Way { pitch: [0.95, 0.95, 0.9], gain: 0.5 + 0.5 * x, stretch: 1.0 + x, ..way(Growl) });
            } else if x < 0.65 {
                w.say(Way { pitch: [0.9, 0.95, 1.05], gain: 0.7, stretch: 1.1, rough: 0.3, ..way(Growl) });
                w.say(Way { gain: 0.9, tone: 1.0, pause: 0.04, ..way(Hiss) });
            } else {
                if w.rng.chance(0.4) {
                    w.say(Way { pitch: [0.9, 1.0, 1.1], gain: 0.8, stretch: 0.8, rough: 0.4, ..way(Growl) });
                }
                w.say(Way {
                    pitch: [0.85, 1.05 + 0.15 * x, 0.9],
                    stretch: 0.9 + 0.5 * x,
                    gain: 0.8 + 0.2 * x,
                    rough: 0.35 + 0.5 * x,
                    tone: 2.0,
                    lilt: 1.3,
                    pause: 0.05,
                    ..way(Yowl)
                });
                if w.rng.chance(x) {
                    w.say(Way { gain: 1.0, stretch: 0.7, tone: 2.0, pause: 0.05, ..way(Hiss) });
                }
            }
        }
        // Long and falling, with room after it.
        Mood::Sad => {
            w.say(Way {
                pitch: [1.0, 0.93, 0.76 - 0.06 * x],
                stretch: 1.35 + 0.4 * x,
                gain: 0.5 + 0.2 * x,
                tone: -3.0,
                tremble: 0.15 + 0.3 * x,
                lilt: 0.7,
                ..meow
            });
            if x > 0.5 && w.rng.chance(0.6) {
                w.say(Way {
                    pitch: [0.92, 0.85, 0.7],
                    stretch: 1.1,
                    gain: 0.4,
                    tone: -4.0,
                    tremble: 0.3,
                    lilt: 0.6,
                    pause: 0.7,
                    ..meow
                });
            }
        }
        // Quick, high, jumping about.
        Mood::Playful => {
            let n = 1 + (x * 2.0 + w.rng.unit()) as usize;
            for i in 0..n.min(4) {
                let up = w.rng.between(1.0, 1.3);
                let pause = w.rng.between(0.06, 0.3);
                let kind = match w.rng.unit() {
                    u if u < 0.5 => Trill,
                    u if u < 0.62 && x > 0.4 => Chatter,
                    _ => Meow,
                };
                w.say(Way {
                    pitch: [up * 0.95, up * 1.1, up * if i % 2 == 0 { 1.25 } else { 1.0 }],
                    stretch: 0.6,
                    gain: 0.6 + 0.2 * x,
                    tone: 1.5,
                    lilt: 1.4,
                    pause,
                    ..way(kind)
                });
            }
        }
    }
}

fn dog(w: &mut Writer, mood: Mood, x: f32) {
    use Kind::*;
    // Many barks: `n` of them, this far apart.
    let barks = |w: &mut Writer, n: usize, pitch: f32, gain: f32, rough: f32, apart: f32| {
        for i in 0..n {
            let p = pitch * 2f32.powf(w.rng.bell() * 0.12);
            // Pauses come in groups of two or three, as real barking does.
            let gap = if i % 3 == 2 { apart * 2.2 } else { apart };
            let gain = gain * w.rng.between(0.8, 1.0);
            w.say(Way { pitch: [p; 3], gain, rough, pause: gap, ..way(Bark) });
        }
    };
    match mood {
        Mood::Calm => {
            if w.rng.chance(0.5) {
                w.say(Way { gain: 0.3, stretch: 0.8, tone: -3.0, ..way(Whine) });
            } else {
                barks(w, 1, 0.95, 0.45, 0.0, 0.3);
            }
        }
        Mood::Friendly => barks(w, 1 + (x * 2.5) as usize, 1.12, 0.6 + 0.2 * x, 0.0, 0.3),
        Mood::Playful => {
            if w.rng.chance(0.4) {
                w.say(Way { gain: 0.4, stretch: 0.7, pitch: [1.0, 1.1, 1.25], ..way(Whine) });
            }
            barks(w, 2 + (x * 3.0) as usize, 1.25, 0.7, 0.0, 0.16)
        }
        Mood::Afraid => {
            w.say(Way { gain: 0.4 + 0.3 * x, tremble: 0.6, pitch: [1.1, 1.15, 1.0], ..way(Whine) });
            if x > 0.5 {
                barks(w, 1 + (x * 2.0) as usize, 1.3, 0.75, 0.0, 0.45);
            }
        }
        Mood::Sad => {
            w.say(Way { gain: 0.45 + 0.2 * x, stretch: 1.4, pitch: [1.0, 0.95, 0.8], tone: -2.0, ..way(Whine) });
            if x > 0.4 {
                w.say(Way { gain: 0.4, stretch: 1.2, pitch: [0.95, 0.9, 0.75], tone: -3.0, pause: 0.6, ..way(Whine) });
            }
        }
        Mood::Angry => {
            if x < 0.8 || w.rng.chance(0.5) {
                w.say(Way { gain: 0.6 + 0.3 * x, stretch: 0.9 + 0.5 * (1.0 - x), pitch: [0.92; 3], ..way(DogGrowl) });
            }
            if x > 0.35 {
                barks(w, 2 + (x * 4.0) as usize, 0.86, 0.8 + 0.2 * x, 0.2 + 0.4 * x, 0.12);
            }
        }
    }
}

fn bird(w: &mut Writer, kind: Kind, mood: Mood, x: f32) {
    let (up, gain) = match mood {
        Mood::Afraid | Mood::Angry => (1.08, 0.7 + 0.3 * x),
        Mood::Sad | Mood::Calm => (0.96, 0.45),
        _ => (1.0, 0.55 + 0.2 * x),
    };
    let n = if matches!(mood, Mood::Afraid | Mood::Angry) { 1 + (x * 2.0) as usize } else { 1 };
    for _ in 0..n {
        w.say(Way { pitch: [up; 3], gain, pause: 0.25, ..way(kind) });
    }
    w.plan.calls.iter_mut().flatten().for_each(|c| c.weight *= 0.2);
}
