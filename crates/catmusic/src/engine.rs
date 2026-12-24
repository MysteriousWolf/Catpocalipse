//! Plays the composer's bars: hands notes to voices, mixes, adds rooms.

use crate::compose::*;
use crate::dsp::*;
use crate::fx::*;
use crate::state::{Control, State, Style};
use crate::voices::*;

/// How much computing the synthesiser may use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
    /// Phones: one guitar amplifier at double rate, smaller rooms, fewer voices.
    Low,
    /// Everything.
    High,
}

/// The composer writes on the grid; every note sounds this much later, so
/// that a player can also be early.
pub const LOOKAHEAD_MS: f32 = 20.0;

const GUITARS: usize = 3; // left, right, lead
const CLEAN: usize = 3; // string groups after the amplified ones
const BASS: usize = 4;

struct Shot {
    /// 0..=6: closed x3, open, ride x2, crash
    which: usize,
    at: usize,
    gain: f32,
    pan: f32,
    wait: usize,
    live: bool,
    choke: f32,
    tone: Pole,
}

pub struct Engine {
    sr: f32,
    hq: bool,
    control: Control,
    composer: Composer,
    bars: [(Events, f64, f64, usize); 2],
    turn: usize,
    /// Samples since the start, and where the next bar begins.
    now: f64,
    next_bar: f64,
    bar_start: f64,
    beat_len: f64,
    beats_done: i32,
    sting: (Events, f64, f64, usize),
    style: Style,
    patch: u8,
    seed: u32,

    saw: Saw,
    synths: Vec<SynthVoice>,
    strings: Vec<StringVoice>,
    drums: Vec<DrumVoice>,
    shots: Vec<Shot>,
    cymbals: Cymbals,
    amps: Vec<Amp>,
    bass_lp: Pole,
    clean_hp: Biquad,
    chorus: Chorus,
    echo: Echo,
    big: Option<Room<8>>,
    small: Option<Room<4>>,
    gate_room: Option<Room<4>>,
    gate: f32,
    gate_hold: i32,
    duck: f32,
    duck_to: f32,
    hush: f32,
    level: [f32; LAYERS],
    goal: [f32; LAYERS],
    step: [f32; LAYERS],
    bright: f32,
    grit: f32,
    space: f32,
    energy: f32,
    volume: f32,
    /// How far the music has stepped back, 0..1.
    aside: f32,
    master: f32,
    dc: [Biquad; 2],
    limiter: Limiter,
    out: [[f32; BLOCK]; 2],
    used: usize,
    /// Layers that may sound, one bit each.
    pub solo: u32,
}

const L: fn(Layer) -> usize = |l| l as usize;

fn adsr(a: f32, d: f32, s: f32, r: f32) -> Adsr {
    Adsr { a, d, s, r }
}

/// The sound of a part in a style. `v` is the song's own variation, 0..3.
pub(crate) fn patch(inst: Inst, style: Style, v: u8, meow: bool) -> Patch {
    let base = Patch {
        src: Source::Saw,
        stack: 1,
        detune: 0.0,
        sub: 0.0,
        noise: 0.0,
        cut: 1200.0,
        sweep: 1.0,
        track: 0.3,
        res: 0.1,
        soft: false,
        amp: adsr(0.004, 0.5, 0.7, 0.15),
        filt: adsr(0.002, 0.4, 0.2, 0.2),
        vibrato: 0.0,
        gain: 0.3,
    };
    if meow {
        return Patch {
            src: Source::Meow,
            stack: 2,
            detune: 9.0,
            amp: adsr(0.02, 0.6, 0.75, 0.18),
            vibrato: 22.0,
            gain: 0.4,
            ..base
        };
    }
    match (inst, style) {
        (Inst::Pad, Style::Synthwave) => Patch {
            stack: 3,
            detune: [13.0, 9.0, 16.0][v as usize],
            cut: 1300.0,
            sweep: 1.0,
            amp: adsr(0.35, 2.0, 0.85, 1.3),
            filt: adsr(0.9, 3.0, 0.5, 1.0),
            gain: 0.115,
            soft: true,
            ..base
        },
        (Inst::Pad, Style::Pop) => Patch {
            stack: 2,
            detune: 10.0,
            cut: 1500.0,
            sweep: 0.8,
            amp: adsr(0.18, 2.0, 0.8, 0.8),
            filt: adsr(0.5, 2.0, 0.5, 0.8),
            gain: 0.12,
            soft: true,
            ..base
        },
        // Rock keeps an organ in the corner.
        (Inst::Pad, Style::Rock) => Patch {
            src: Source::Pulse(0.5),
            stack: 1,
            sub: 0.5,
            cut: 1300.0,
            sweep: 0.2,
            amp: adsr(0.06, 1.0, 0.9, 0.35),
            vibrato: 7.0,
            gain: 0.1,
            soft: true,
            ..base
        },
        (Inst::Bass, Style::Synthwave) => Patch {
            src: if v == 1 { Source::Pulse(0.42) } else { Source::Saw },
            stack: 2,
            detune: 7.0,
            sub: 0.35,
            cut: 420.0,
            sweep: 3.0,
            res: 0.28,
            amp: adsr(0.002, 0.7, 0.6, 0.07),
            filt: adsr(0.001, 0.22, 0.12, 0.1),
            gain: 0.52,
            ..base
        },
        (Inst::Bass, _) => Patch {
            src: Source::Pulse(0.3),
            sub: 0.75,
            cut: 420.0,
            sweep: 2.4,
            res: 0.15,
            amp: adsr(0.003, 0.9, 0.7, 0.08),
            filt: adsr(0.001, 0.3, 0.2, 0.1),
            gain: 0.56,
            ..base
        },
        (Inst::Arp, Style::Pop) => Patch {
            src: Source::Fm(3.0, 1.6),
            amp: adsr(0.002, 0.5, 0.0, 0.25),
            filt: adsr(0.001, 0.25, 0.1, 0.2),
            gain: 0.17,
            ..base
        },
        (Inst::Arp, _) => Patch {
            src: if v == 2 { Source::Saw } else { Source::Pulse(0.25) },
            cut: 1500.0,
            sweep: 2.2,
            res: 0.35,
            amp: adsr(0.002, 0.35, 0.1, 0.15),
            filt: adsr(0.001, 0.22, 0.05, 0.1),
            gain: 0.17,
            ..base
        },
        (Inst::Stab, Style::Synthwave) => Patch {
            stack: 3,
            detune: 14.0,
            cut: 1500.0,
            sweep: 2.4,
            amp: adsr(0.006, 0.5, 0.4, 0.2),
            filt: adsr(0.012, 0.35, 0.2, 0.2),
            gain: 0.1,
            soft: true,
            ..base
        },
        // Electric piano.
        (Inst::Stab, _) => Patch {
            src: Source::Fm(1.0, 1.5),
            amp: adsr(0.003, 1.2, 0.2, 0.2),
            filt: adsr(0.001, 0.5, 0.25, 0.2),
            gain: 0.11,
            ..base
        },
        (Inst::Lead, Style::Synthwave) => Patch {
            src: if v == 1 { Source::Pulse(0.4) } else { Source::Saw },
            stack: 2,
            detune: 11.0,
            cut: 2700.0,
            sweep: 1.3,
            res: 0.12,
            amp: adsr(0.012, 0.8, 0.8, 0.22),
            filt: adsr(0.02, 0.7, 0.5, 0.3),
            vibrato: 16.0,
            gain: 0.27,
            ..base
        },
        (Inst::Lead, _) => Patch {
            src: Source::Pulse(0.5),
            stack: 2,
            detune: 6.0,
            cut: 3000.0,
            sweep: 1.2,
            amp: adsr(0.008, 0.6, 0.65, 0.16),
            filt: adsr(0.004, 0.4, 0.4, 0.2),
            vibrato: 12.0,
            gain: 0.24,
            ..base
        },
        (Inst::Bell, _) => Patch {
            src: Source::Fm(3.5, 1.8),
            amp: adsr(0.002, 2.6, 0.0, 1.2),
            filt: adsr(0.001, 1.0, 0.1, 0.6),
            gain: 0.17,
            ..base
        },
        (Inst::Pulse, _) => Patch {
            src: Source::Pulse(0.35),
            cut: 800.0,
            sweep: 1.8,
            res: 0.4,
            amp: adsr(0.002, 0.25, 0.2, 0.06),
            filt: adsr(0.001, 0.14, 0.1, 0.06),
            gain: 0.32,
            ..base
        },
        (Inst::Riser, _) => Patch {
            src: Source::Saw,
            noise: 0.9,
            cut: 350.0,
            sweep: 5.0,
            track: 0.0,
            res: 0.3,
            amp: adsr(3.6, 1.0, 1.0, 0.25),
            filt: adsr(3.8, 1.0, 1.0, 0.2),
            gain: 0.12,
            ..base
        },
        // Stingers: bright brass-like saws.
        _ => Patch {
            stack: 2,
            detune: 10.0,
            cut: 2400.0,
            sweep: 1.9,
            amp: adsr(0.004, 0.7, 0.55, 0.25),
            filt: adsr(0.006, 0.4, 0.3, 0.2),
            gain: 0.24,
            ..base
        },
    }
}

const KITS: [Kit; 3] = [
    // Rock: a real-sized drum with a beater.
    Kit { kick_hz: 56.0, kick_drop: 2.6, kick_len: 0.34, click: 0.55, snare_hz: 196.0, snare_len: 0.24, snap: 0.75, drive: 1.5 },
    // Synthwave: short and thick, the room does the rest.
    Kit { kick_hz: 50.0, kick_drop: 3.4, kick_len: 0.4, click: 0.35, snare_hz: 178.0, snare_len: 0.2, snap: 0.8, drive: 1.8 },
    // Pop: round and clean.
    Kit { kick_hz: 52.0, kick_drop: 4.0, kick_len: 0.36, click: 0.25, snare_hz: 215.0, snare_len: 0.17, snap: 0.7, drive: 1.3 },
];

/// Mixing desk: level of every layer in dB, set from measured loudness
/// (`examples/stems.rs`). Order as in `Layer`.
const MIX: [[f32; LAYERS]; 3] = [
    // beat hats bass pad arp stab clean gtrL gtrR lead bell danger comment
    [-2.0, 8.0, -6.5, 0.5, 0.0, 0.0, -8.0, -6.0, -6.0, -5.5, 3.0, 4.0, 0.0],
    [-2.0, 9.0, 1.0, -2.0, 10.0, 4.0, 0.0, 0.0, 0.0, 1.0, 3.0, 4.0, 0.0],
    [-1.0, 9.0, -1.5, 1.0, 4.0, 0.0, -3.0, 0.0, 0.0, 1.0, 4.0, 4.0, 0.0],
];
/// Brings the styles to the same loudness.
const MASTER: [f32; 3] = [0.77, 0.80, 0.78];

impl Engine {
    pub fn new(sr: f32, seed: u64, quality: Quality, control: Control) -> Engine {
        let hq = quality == Quality::High;
        let st = control.state();
        let over = if hq { 4 } else { 2 };
        let voice = SynthVoice::new(patch(Inst::Pad, Style::Pop, 0, false));
        let shot = || Shot {
            which: 0,
            at: 0,
            gain: 0.0,
            pan: 0.0,
            wait: 0,
            live: false,
            choke: 1.0,
            tone: Pole::new(9000.0, sr),
        };
        Engine {
            sr,
            hq,
            composer: Composer::new(seed),
            bars: std::array::from_fn(|_| (Events::new(), 0.0, 1.0, 0)),
            turn: 0,
            now: 0.0,
            next_bar: 0.0,
            bar_start: 0.0,
            beat_len: sr as f64 * 0.6,
            beats_done: 0,
            sting: (Events::new(), 0.0, 1.0, 0),
            style: st.style,
            patch: 0,
            seed: seed as u32 | 1,
            saw: Saw::new(sr),
            synths: vec![voice; if hq { 26 } else { 16 }],
            strings: (0..if hq { 18 } else { 11 }).map(|_| StringVoice::new(sr)).collect(),
            drums: vec![DrumVoice::new(sr); 7],
            shots: (0..8).map(|_| shot()).collect(),
            cymbals: Cymbals::new(sr, 77),
            amps: vec![Amp::new(sr, over, false), Amp::new(sr, over, false), Amp::new(sr, over, true)],
            bass_lp: Pole::new(1900.0, sr),
            clean_hp: Biquad::high(150.0, 0.7, sr),
            chorus: Chorus::new(sr),
            echo: Echo::new(sr),
            big: hq.then(|| Room::new(sr, 1.0, 1.8, 5200.0)),
            small: (!hq).then(|| Room::new(sr, 0.9, 1.5, 4500.0)),
            gate_room: hq.then(|| Room::new(sr, 0.42, 1.6, 7500.0)),
            gate: 0.0,
            gate_hold: 0,
            duck: 0.0,
            duck_to: 0.0,
            hush: 0.0,
            level: [0.0; LAYERS],
            goal: [0.0; LAYERS],
            step: [0.0; LAYERS],
            bright: st.district.bright,
            grit: st.district.grit,
            space: st.district.space,
            energy: 0.0,
            volume: st.volume,
            aside: 0.0,
            master: MASTER[st.style as usize],
            dc: [Biquad::high(24.0, 0.7, sr); 2],
            limiter: Limiter::new(sr),
            out: [[0.0; BLOCK]; 2],
            used: BLOCK,
            solo: u32::MAX,
            control,
        }
    }

    pub fn fill(&mut self, out: &mut [f32]) {
        for frame in out.as_chunks_mut::<2>().0 {
            if self.used == BLOCK {
                self.block();
                self.used = 0;
            }
            frame[0] = self.out[0][self.used];
            frame[1] = self.out[1][self.used];
            self.used += 1;
        }
    }

    pub fn teach(&mut self, id: u32, tune: crate::Motif) -> bool {
        self.composer.teach(id, tune)
    }

    pub fn bar(&self) -> &Bar {
        self.composer.current()
    }

    fn compose(&mut self, st: &State) {
        let start = self.next_bar;
        let bar = self.composer.next_bar(st);
        self.beat_len = self.sr as f64 * 60.0 / bar.tempo as f64;
        self.style = bar.style;
        self.patch = bar.patch;
        self.energy = bar.energy;
        self.turn ^= 1;
        let slot = &mut self.bars[self.turn];
        slot.0.clone_from(&bar.events);
        slot.1 = start;
        slot.2 = self.beat_len;
        slot.3 = 0;
        let len = self.beat_len * 4.0;
        // The first bar of all starts at its level; after that, layers take a
        // whole bar to come and go.
        let first = start == 0.0;
        for i in 0..LAYERS {
            self.goal[i] = bar.layers[i] * 10f32.powf(MIX[bar.style as usize][i] / 20.0);
            if first {
                self.level[i] = self.goal[i];
            }
            self.step[i] = (self.goal[i] - self.level[i]) / (len / BLOCK as f64) as f32;
        }
        self.bar_start = start;
        self.beats_done = 0;
        self.next_bar = start + len;
    }

    fn block(&mut self) {
        let st = self.control.state();
        let end = self.now + BLOCK as f64;
        while self.next_bar < end {
            self.compose(&st);
        }
        // Stingers wait for the next beat.
        let beat = ((end - self.bar_start) / self.beat_len).ceil() as i32;
        if beat > self.beats_done {
            let b = beat - 1;
            self.beats_done = beat;
            if self.sting.3 >= self.sting.0.as_slice().len()
                && let Some(s) = self.control.take_stinger()
            {
                self.composer.stinger(s, b as f32, &st, &mut self.sting.0);
                self.sting.1 = self.bar_start + b as f64 * self.beat_len;
                self.sting.2 = self.beat_len;
                self.sting.3 = 0;
                self.hush = 1.0;
            }
        }
        // Start every note that falls into this block.
        let ahead = LOOKAHEAD_MS as f64 / 1000.0 * self.sr as f64;
        for q in 0..3 {
            loop {
                let slot = if q < 2 { &mut self.bars[q] } else { &mut self.sting };
                let Some(&e) = slot.0.as_slice().get(slot.3) else { break };
                let t = slot.1 + e.beat as f64 * slot.2 + e.off_ms as f64 / 1000.0 * self.sr as f64 + ahead;
                if t >= end {
                    break;
                }
                slot.3 += 1;
                let gate = (e.dur as f64 * slot.2) as i64;
                let wait = (t - self.now).max(0.0) as usize;
                self.note(&e, gate.max(64), wait.min(BLOCK - 1));
            }
        }
        self.mix(&st);
        self.now = end;
    }

    fn note(&mut self, e: &Event, gate: i64, wait: usize) {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let seed = self.seed ^ self.seed >> 15;
        let layer = L(e.inst.layer());
        let style = self.style;
        let key = e.key as f32;
        // Do not spend voices on what is faded out.
        if self.level[layer].max(self.goal[layer]) < 0.004 || self.solo >> layer & 1 == 0 {
            return;
        }
        match e.inst {
            Inst::Kick | Inst::Snare | Inst::Clap | Inst::Tom => {
                let hit = match e.inst {
                    Inst::Kick => Hit::Kick,
                    Inst::Snare => Hit::Snare,
                    Inst::Clap => Hit::Clap,
                    _ => Hit::Tom,
                };
                if hit == Hit::Kick {
                    self.duck_to = 1.0;
                } else if e.vel > 0.3 {
                    self.gate_hold = (0.19 * self.sr) as i32 / BLOCK as i32;
                }
                let v = quietest(&self.drums, |d| d.worth());
                self.drums[v].start(hit, &KITS[style as usize], e.key, e.vel, wait, seed);
            }
            Inst::HatClosed | Inst::HatOpen | Inst::Ride | Inst::Crash => {
                let (which, gain, pan) = match e.inst {
                    Inst::HatClosed => ((seed % 3) as usize, 0.30, 0.25),
                    Inst::HatOpen => (3, 0.24, 0.25),
                    Inst::Ride => (4 + (seed & 1) as usize, 0.24, -0.35),
                    _ => (6, 0.36, if seed & 1 == 0 { 0.4 } else { -0.4 }),
                };
                // Closing the hi-hat silences the open one.
                if which < 3 {
                    for s in self.shots.iter_mut().filter(|s| s.live && s.which == 3) {
                        s.choke = t60(0.05, self.sr);
                    }
                }
                let v = quietest(&self.shots, |s| if s.live { s.gain * (1.0 - s.at as f32 / (self.sr * 2.4)) } else { 0.0 });
                let sr = self.sr;
                let s = &mut self.shots[v];
                *s = Shot { which, at: 0, gain: gain * e.vel, pan, wait, live: true, choke: 1.0, tone: s.tone };
                s.tone.set((3500.0 + 12000.0 * e.vel).min(sr * 0.4), sr);
                s.tone.y = 0.0;
            }
            Inst::GuitarL | Inst::GuitarR | Inst::Clean => self.pluck(e, gate, wait, seed),
            Inst::Lead if style == Style::Rock => self.pluck(e, gate, wait, seed),
            Inst::Bass if style == Style::Rock => self.pluck(e, gate, wait, seed),
            _ => {
                if e.flags & GLIDE != 0
                    && let Some(v) = self.synths.iter_mut().find(|v| v.is_playing(layer))
                {
                    v.slide(key, e.vel, gate, self.sr);
                    return;
                }
                let mono = matches!(e.inst, Inst::Lead | Inst::Bass);
                let mut p = patch(e.inst, style, self.patch, e.flags & MEOW != 0);
                if !self.hq && matches!(e.inst, Inst::Pad | Inst::Stab) {
                    // The chorus alone has to make it wide.
                    p.gain *= (p.stack as f32).sqrt();
                    p.stack = 1;
                    p.amp.r *= 0.7;
                }
                let i = match self.synths.iter().position(|v| mono && v.is_playing(layer)) {
                    Some(i) => i,
                    None => quietest(&self.synths, |v| v.worth()),
                };
                self.synths[i].start(&p, layer, key, e.vel, gate, wait, seed, self.sr);
            }
        }
    }

    fn pluck(&mut self, e: &Event, gate: i64, wait: usize, seed: u32) {
        let (group, p, wobble) = match e.inst {
            Inst::GuitarL | Inst::GuitarR => {
                // Phones get one guitarist.
                if !self.hq && e.inst == Inst::GuitarR {
                    return;
                }
                let g = (e.inst == Inst::GuitarR) as usize;
                let p = if e.flags & MUTE != 0 {
                    Pluck { ring: 0.32, damp: 0.34, place: 0.14, hard: 3200.0 }
                } else {
                    Pluck { ring: 4.5, damp: 0.12, place: 0.17, hard: 5500.0 }
                };
                (g, p, 0.0)
            }
            Inst::Lead => (2, Pluck { ring: 7.0, damp: 0.1, place: 0.2, hard: 6000.0 }, 0.0065),
            Inst::Clean => {
                let ring = if e.flags & MUTE != 0 { 0.4 } else { 3.2 };
                (CLEAN, Pluck { ring, damp: 0.13, place: 0.21, hard: 7000.0 }, 0.0)
            }
            _ => (BASS, Pluck { ring: 3.5, damp: 0.28, place: 0.13, hard: 2600.0 }, 0.0),
        };
        let mono = matches!(group, 2 | BASS);
        let own = self.strings.iter().position(|v| mono && v.is_playing(group));
        if let Some(i) = own
            && e.flags & GLIDE != 0
        {
            self.strings[i].slide(e.key as f32, gate);
            return;
        }
        let i = own.unwrap_or_else(|| quietest(&self.strings, |v| v.worth()));
        self.strings[i].wobble = wobble;
        self.strings[i].start(&p, group, e.key as f32, e.vel, gate, wait, seed);
    }

    fn mix(&mut self, st: &State) {
        type B = [f32; BLOCK];
        const Z: B = [0.0; BLOCK];
        let sr = self.sr;
        let slow = 1.0 - (-(BLOCK as f32) / (0.4 * sr)).exp();
        self.bright += (st.district.bright * 0.6 + 0.2 - st.night * 0.22 + self.energy * 0.22 - self.bright) * slow;
        self.grit += (st.district.grit - self.grit) * slow;
        self.space += (st.district.space - self.space) * slow;
        self.volume += (st.volume - self.volume) * slow * 6.0;

        // Layer volumes at the start and end of the block.
        let was = self.level;
        for i in 0..LAYERS {
            let (s, g) = (self.step[i], self.goal[i]);
            self.level[i] = if s >= 0.0 { (self.level[i] + s).min(g) } else { (self.level[i] + s).max(g) };
        }
        let now = self.level;
        let ramp = |i: usize, k: usize| was[i] + (now[i] - was[i]) * (k as f32 / BLOCK as f32);

        // Side chain: the kick pushes sustained sounds down for a moment.
        let duck_was = self.duck;
        self.duck += (self.duck_to - self.duck) * if self.duck_to > 0.0 { 0.5 } else { 0.0 };
        if self.duck_to > 0.0 {
            if self.duck > 0.95 {
                self.duck_to = 0.0;
            }
        } else {
            self.duck *= t60(0.55, sr / BLOCK as f32);
        }
        let depth = [0.1, 0.42, 0.5][self.style as usize];
        let duck = |k: usize| 1.0 - depth * (duck_was + (self.duck - duck_was) * k as f32 / BLOCK as f32);
        self.hush = if self.sting.3 < self.sting.0.as_slice().len() { 1.0 } else { self.hush * 0.997 };
        let hush = 1.0 - 0.55 * self.hush;

        let (mut l, mut r) = (Z, Z);
        // Sends: room, gated room, echo.
        let (mut rl, mut rr, mut gated, mut echo) = (Z, Z, Z, Z);

        // --- Synthesiser voices, gathered by layer.
        let mut lay = [Z; LAYERS];
        for v in self.synths.iter_mut().filter(|v| v.on()) {
            v.render(&mut lay[v.layer], &self.saw, self.bright, sr);
        }
        // --- Strings, gathered by what they are plugged into.
        let mut plug = [Z; 5];
        let mut alive = [false; 5];
        for v in self.strings.iter_mut().filter(|v| v.on()) {
            alive[v.group] = true;
            v.render(&mut plug[v.group]);
        }

        // Pads and stabs go through the chorus.
        let mut wide = Z;
        let (pad, stab, clean) = (L(Layer::Pad), L(Layer::Stab), L(Layer::Clean));
        for k in 0..BLOCK {
            let c = self.clean_hp.run(plug[CLEAN][k]);
            let x = (lay[pad][k] * ramp(pad, k) + lay[stab][k] * ramp(stab, k)) * duck(k);
            let c = soft(c * 1.4) * 0.62 * ramp(clean, k);
            wide[k] = x + c;
            echo[k] += c * 0.22;
        }
        let (mut wl, mut wr) = (Z, Z);
        self.chorus.run(&wide, &mut wl, &mut wr, 0.62);
        let air = 0.18 + 0.3 * self.space;
        for k in 0..BLOCK {
            l[k] += wl[k];
            r[k] += wr[k];
            rl[k] += wl[k] * air;
            rr[k] += wr[k] * air;
        }

        // Bass: straight down the middle, dry.
        let b = L(Layer::Bass);
        for k in 0..BLOCK {
            let s = soft(self.bass_lp.run(plug[BASS][k]) * 2.2) * 0.62;
            let x = (s + lay[b][k]) * ramp(b, k) * (0.4 + 0.6 * duck(k));
            l[k] += x;
            r[k] += x;
        }

        // Guitars through their amplifiers. Left and right are two players.
        for g in 0..GUITARS {
            let i = [L(Layer::GuitarL), L(Layer::GuitarR), L(Layer::Lead)][g];
            if !alive[g] || self.style != Style::Rock && now[i] <= 0.0 {
                continue;
            }
            let a = &mut self.amps[g];
            a.gain = if g == 2 { 13.0 + 8.0 * self.grit } else { 7.0 + 16.0 * self.grit };
            // Louder is not the point of more gain.
            a.level = if g == 2 { 0.21 } else { 0.2 };
            a.run(&mut plug[g]);
            let (pl, pr) = match (g, self.hq) {
                (0, true) => (0.95, 0.12),
                (1, _) => (0.12, 0.95),
                (0, false) => (0.8, 0.8),
                _ => (0.75, 0.68),
            };
            let (wet, ech) = if g == 2 { (air * 0.7, 0.3) } else { (air * 0.35, 0.0) };
            for k in 0..BLOCK {
                let x = plug[g][k] * ramp(i, k) * if g == 2 { hush } else { 1.0 };
                l[k] += x * pl;
                r[k] += x * pr;
                rl[k] += x * pl * wet;
                rr[k] += x * pr * wet;
                echo[k] += x * ech;
            }
        }

        // Everything else that is a synthesiser: volume, side, room, echo.
        for (layer, pan, wet, ech, pump) in [
            (Layer::Lead, 0.04, 0.8, 0.32, 0.3),
            (Layer::Arp, -0.3, 0.6, 0.3, 0.8),
            (Layer::Bell, 0.35, 1.5, 0.4, 0.4),
            (Layer::Danger, 0.0, 0.3, 0.06, 0.3),
            (Layer::Comment, 0.0, 0.8, 0.2, 0.0),
        ] {
            let i = L(layer);
            if now[i].max(was[i]) <= 0.0 {
                continue;
            }
            let h = if layer == Layer::Lead { hush } else { 1.0 };
            let (pl, pr) = ((1.0f32 - pan).min(1.0), (1.0f32 + pan).min(1.0));
            for k in 0..BLOCK {
                let x = lay[i][k] * ramp(i, k) * h * (1.0 - pump * (1.0 - duck(k)));
                l[k] += x * pl;
                r[k] += x * pr;
                rl[k] += x * pl * wet * air;
                rr[k] += x * pr * wet * air;
                echo[k] += x * ech;
            }
        }

        // --- Drums.
        let beat = L(Layer::Beat);
        let big_snare = [0.3, 0.85, 0.35][self.style as usize];
        for d in self.drums.iter_mut().filter(|d| d.on()) {
            let hit = d.hit();
            let kick = hit == Hit::Kick;
            let mut x = Z;
            d.render(&mut x);
            let g = match hit {
                Hit::Kick => 0.62,
                Hit::Tom => 0.27,
                _ => 0.44,
            };
            for k in 0..BLOCK {
                let y = x[k] * ramp(beat, k) * g;
                l[k] += y;
                r[k] += y;
                if !kick {
                    gated[k] += y * big_snare;
                    rl[k] += y * air * 0.35;
                    rr[k] += y * air * 0.35;
                }
            }
        }
        let hats = L(Layer::Hats);
        for s in self.shots.iter_mut().filter(|s| s.live) {
            let c = &self.cymbals;
            let data: &[f32] = match s.which {
                0..=2 => &c.closed[s.which],
                3 => &c.open,
                4 | 5 => &c.ride[s.which - 4],
                _ => &c.crash,
            };
            let i = if s.which == 6 { beat } else { hats };
            let (pl, pr) = ((1.0 - s.pan).min(1.0), (1.0 + s.pan).min(1.0));
            for k in std::mem::take(&mut s.wait)..BLOCK {
                let Some(&x) = data.get(s.at) else {
                    s.live = false;
                    break;
                };
                s.at += 1;
                s.gain *= s.choke;
                let y = s.tone.run(x) * s.gain * ramp(i, k);
                l[k] += y * pl;
                r[k] += y * pr;
                rl[k] += y * pl * air * 0.25;
                rr[k] += y * pr * air * 0.25;
            }
        }

        // --- Rooms.
        if let Some(room) = &mut self.gate_room {
            // The eighties: a huge room whose door slams shut.
            let (mut gl, mut gr) = (Z, Z);
            room.run(&gated, &gated, &mut gl, &mut gr);
            self.gate_hold -= 1;
            let to = if self.gate_hold > 0 { 1.0 } else { 0.0 };
            let was = self.gate;
            self.gate += (to - self.gate) * if to > 0.0 { 0.6 } else { 0.09 };
            for k in 0..BLOCK {
                let g = (was + (self.gate - was) * k as f32 / BLOCK as f32) * 0.62;
                l[k] += gl[k] * g;
                r[k] += gr[k] * g;
            }
        } else {
            for k in 0..BLOCK {
                rl[k] += gated[k] * 0.4;
                rr[k] += gated[k] * 0.4;
            }
        }
        let (mut el, mut er) = (Z, Z);
        self.echo.run(&echo, &mut el, &mut er, (self.beat_len * 0.75) as f32 / sr);
        for k in 0..BLOCK {
            l[k] += el[k];
            r[k] += er[k];
            rl[k] += el[k] * 0.25;
            rr[k] += er[k] * 0.25;
        }
        let secs = 1.1 + 1.9 * self.space + 0.4 * st.night;
        let (mut hl, mut hr) = (Z, Z);
        if let Some(room) = &mut self.big {
            room.seconds(secs);
            room.run(&rl, &rr, &mut hl, &mut hr);
        }
        if let Some(room) = &mut self.small {
            room.seconds(secs * 0.8);
            room.run(&rl, &rr, &mut hl, &mut hr);
        }
        self.master += (MASTER[self.style as usize] - self.master) * slow;
        let make_up = self.master;
        for k in 0..BLOCK {
            let d = 0.5 + 0.5 * duck(k);
            l[k] = self.dc[0].run(l[k] + hl[k] * 0.5 * d) * make_up;
            r[k] = self.dc[1].run(r[k] + hr[k] * 0.5 * d) * make_up;
        }
        self.limiter.run(&mut l, &mut r);
        // Volume comes last so that turning it down does not change the sound.
        let step = |d: f32| 10f32.powf(d * -7.0 / 20.0);
        let from = step(self.aside);
        let aim = self.control.ducked();
        let t = if aim > self.aside { 0.05 } else { 0.5 };
        self.aside += (aim - self.aside) * (1.0 - (-(BLOCK as f32) / (t * sr)).exp());
        let by = (step(self.aside) - from) / BLOCK as f32;
        for k in 0..BLOCK {
            let g = self.volume * (from + by * k as f32);
            l[k] *= g;
            r[k] *= g;
        }
        self.out = [l, r];
    }
}

fn quietest<T>(xs: &[T], worth: impl Fn(&T) -> f32) -> usize {
    let mut best = 0;
    let mut least = f32::MAX;
    for (i, x) in xs.iter().enumerate() {
        let w = worth(x);
        if w < least {
            least = w;
            best = i;
        }
    }
    best
}
