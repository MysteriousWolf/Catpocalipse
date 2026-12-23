//! Things that make a sound: synthesiser voices, strings, drums.

use crate::dsp::*;
use crate::rng::Rng;

/// Voices recompute filters and slow movements this often, in samples.
pub const BLOCK: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source {
    /// Sawtooths side by side.
    Saw,
    /// Pulse of a given width, made from two sawtooths.
    Pulse(f32),
    /// Two sines, one bending the other: bells and electric piano.
    /// Frequency ratio and depth.
    Fm(f32, f32),
    /// Sawtooth through a mouth that says "meow".
    Meow,
}

/// A synthesiser sound.
#[derive(Clone, Copy, Debug)]
pub struct Patch {
    pub src: Source,
    /// Sawtooths or pulses per note, 1..=3, and their spread in cents.
    pub stack: usize,
    pub detune: f32,
    /// Sine an octave below.
    pub sub: f32,
    pub noise: f32,
    /// Filter: resting point in Hz, how far the envelope opens it in octaves,
    /// how much it follows the note, resonance.
    pub cut: f32,
    pub sweep: f32,
    pub track: f32,
    pub res: f32,
    /// Gentler and cheaper filter with two poles, for thick chords.
    pub soft: bool,
    pub amp: Adsr,
    pub filt: Adsr,
    /// Vibrato depth in cents, after a short wait.
    pub vibrato: f32,
    pub gain: f32,
}

#[derive(Clone)]
pub struct SynthVoice {
    p: Patch,
    pub layer: usize,
    phase: [u32; 3],
    sub: u32,
    key: f32,
    target: f32,
    glide: f32,
    vel: f32,
    amp: Env,
    last_amp: f32,
    filt: Env,
    lad: Ladder,
    mouth: [Svf; 3],
    gate: i64,
    wait: usize,
    age: u32,
    vib: f32,
    noise: Noise,
    /// Fades out the jump that taking over a sounding voice would make.
    last: f32,
    click: f32,
}

impl SynthVoice {
    pub fn new(p: Patch) -> Self {
        SynthVoice {
            p,
            layer: 0,
            phase: [0; 3],
            sub: 0,
            key: 60.0,
            target: 60.0,
            glide: 1.0,
            vel: 0.0,
            amp: Env::OFF,
            last_amp: 0.0,
            filt: Env::OFF,
            lad: Ladder::default(),
            mouth: [Svf::default(); 3],
            gate: 0,
            wait: 0,
            age: 0,
            vib: 0.0,
            noise: Noise(1),
            last: 0.0,
            click: 0.0,
        }
    }

    pub fn on(&self) -> bool {
        self.amp.on() || self.click.abs() > 1e-4
    }

    /// How little it would be missed: sounding voices in release first.
    pub fn worth(&self) -> f32 {
        if !self.amp.on() { 0.0 } else { self.amp.v * self.vel + if self.gate > 0 { 1.0 } else { 0.0 } }
    }

    pub fn is_playing(&self, layer: usize) -> bool {
        self.amp.on() && self.layer == layer
    }

    #[allow(clippy::too_many_arguments)]
    pub fn start(&mut self, p: &Patch, layer: usize, key: f32, vel: f32, gate: i64, wait: usize, seed: u32, sr: f32) {
        let rate = sr / BLOCK as f32;
        self.click += self.last;
        self.p = *p;
        self.layer = layer;
        self.key = key;
        self.target = key;
        self.glide = 1.0;
        self.vel = vel;
        self.gate = gate;
        self.wait = wait;
        self.age = 0;
        let mut r = Rng::new(seed as u64);
        self.phase = [r.next(), r.next(), r.next()];
        if p.stack == 1 {
            self.phase[0] = 0;
        }
        self.sub = 0;
        self.vib = r.unit();
        self.noise = Noise(seed | 1);
        self.amp = Env::OFF;
        self.filt = Env::OFF;
        self.last_amp = 0.0;
        self.amp.start(&p.amp, rate);
        self.filt.start(&p.filt, rate);
        self.lad = Ladder::default();
        self.mouth = [Svf::default(); 3];
        self.last = 0.0;
    }

    /// Slides to a new note without a new attack.
    pub fn slide(&mut self, key: f32, vel: f32, gate: i64, sr: f32) {
        self.target = key;
        self.glide = 1.0 - (-(BLOCK as f32) / (0.035 * sr)).exp();
        self.vel += (vel - self.vel) * 0.5;
        self.gate = gate;
        self.age = 0;
    }

    /// Adds one block to `out`.
    pub fn render(&mut self, out: &mut [f32; BLOCK], saw: &Saw, bright: f32, sr: f32) {
        let start = std::mem::take(&mut self.wait).min(BLOCK);
        let n = BLOCK as i64;
        if self.gate <= n {
            self.amp.release();
            self.filt.release();
        }
        self.gate = (self.gate - n).max(0);
        self.age += 1;
        let t = self.age as f32 * BLOCK as f32 / sr;
        let p = &self.p;
        self.key += (self.target - self.key) * self.glide;

        self.vib = (self.vib + 5.3 * BLOCK as f32 / sr).fract();
        let depth = p.vibrato / 100.0 * ((t - 0.18) * 4.0).clamp(0.0, 1.0);
        let mut key = self.key + sine(self.vib) * depth;
        if p.src == Source::Meow {
            // Up into the note, then a long droop.
            key += -2.5 * (1.0 - t * 9.0).max(0.0) - 1.6 * ((t - 0.28) * 1.4).clamp(0.0, 1.0);
        }
        let hz = midi_hz(key);
        let env = self.filt.tick();
        let a0 = self.last_amp;
        let a1 = self.amp.tick() * self.vel * p.gain;
        self.last_amp = a1;
        // A late start inside the block rises over what is left of it.
        let da = (a1 - a0) / (BLOCK - start).max(1) as f32;

        let mut buf = [0.0f32; BLOCK];
        let inc = hz / sr;
        match p.src {
            Source::Saw | Source::Meow => {
                for (u, phase) in self.phase[..p.stack].iter_mut().enumerate() {
                    let cents = p.detune * (u as f32 - (p.stack - 1) as f32 / 2.0);
                    let f = inc * (1.0 + cents * 0.000_577_8);
                    let row = saw.row(Saw::level(f * sr));
                    let (mut ph, step) = (*phase, turns(f));
                    for x in &mut buf[start..] {
                        *x += read(row, ph);
                        ph = ph.wrapping_add(step);
                    }
                    *phase = ph;
                }
            }
            Source::Pulse(w) => {
                let w = turns(w);
                let row = saw.row(Saw::level(hz * 1.01));
                for (u, phase) in self.phase[..p.stack].iter_mut().enumerate() {
                    let cents = p.detune * (u as f32 - (p.stack - 1) as f32 / 2.0);
                    let f = inc * (1.0 + cents * 0.000_577_8);
                    let (mut ph, step) = (*phase, turns(f));
                    for x in &mut buf[start..] {
                        *x += read(row, ph) - read(row, ph.wrapping_add(w));
                        ph = ph.wrapping_add(step);
                    }
                    *phase = ph;
                }
            }
            Source::Fm(ratio, depth) => {
                // Turns of phase; fades with the filter envelope. High notes
                // get less, which keeps the side bands below Nyquist.
                let d = depth * env * (0.5 + 0.5 * self.vel) * (1.0 - hz / 5000.0).clamp(0.0, 1.0) / std::f32::consts::TAU;
                let (mut c, mut m) = (self.phase[0], self.phase[1]);
                for x in &mut buf[start..] {
                    let bend = (sine_at(m) * d * 4294967296.0) as i32 as u32;
                    *x = sine_at(c.wrapping_add(bend));
                    c = c.wrapping_add(turns(inc));
                    m = m.wrapping_add(turns(inc * ratio));
                }
                self.phase = [c, m, 0];
            }
        }
        if p.sub > 0.0 {
            let mut ph = self.sub;
            for x in &mut buf[start..] {
                *x += sine_at(ph) * p.sub;
                ph = ph.wrapping_add(turns(inc * 0.5));
            }
            self.sub = ph;
        }
        if p.noise > 0.0 {
            for x in &mut buf[start..] {
                *x += self.noise.next() * p.noise;
            }
        }
        match p.src {
            Source::Fm(..) => {}
            Source::Meow => {
                // Mouth shapes for m, i, a, u: first three resonances.
                const SHAPES: [[f32; 3]; 4] =
                    [[280.0, 900.0, 2200.0], [330.0, 2300.0, 3000.0], [850.0, 1500.0, 2700.0], [360.0, 750.0, 2300.0]];
                const AT: [f32; 4] = [0.0, 0.07, 0.22, 0.55];
                let mut f = SHAPES[3];
                for i in 0..3 {
                    if t < AT[i + 1] {
                        let k = ((t - AT[i]) / (AT[i + 1] - AT[i])).clamp(0.0, 1.0);
                        for j in 0..3 {
                            f[j] = SHAPES[i][j] + (SHAPES[i + 1][j] - SHAPES[i][j]) * k;
                        }
                        break;
                    }
                }
                for (m, f) in self.mouth.iter_mut().zip(f) {
                    m.set(f, 7.0, sr);
                }
                let [m0, m1, m2] = &mut self.mouth;
                for x in &mut buf[start..] {
                    let s = *x * 0.5;
                    *x = m0.run(s).1 * 0.35 + m1.run(s).1 * 0.28 + m2.run(s).1 * 0.12;
                }
            }
            _ => {
                let oct = p.sweep * env * (0.4 + 0.6 * self.vel) + p.track * (key - 60.0) / 12.0 + (bright - 0.5) * 1.6;
                let hz_cut = (p.cut * 2f32.powf(oct)).clamp(40.0, 16000.0);
                if p.soft {
                    // Shares the mouth's filter, which this sound does not use.
                    let f = &mut self.mouth[0];
                    f.set(hz_cut, 0.75 + p.res, sr);
                    for x in &mut buf[start..] {
                        *x = f.run(*x * 0.6).0;
                    }
                } else {
                    self.lad.set(hz_cut, p.res, sr);
                    for x in &mut buf[start..] {
                        *x = self.lad.run(*x * 0.6);
                    }
                }
            }
        }
        let mut a = a0;
        for x in &mut buf[start..] {
            a += da;
            *x *= a;
        }
        self.last = buf[BLOCK - 1];
        for (o, x) in out.iter_mut().zip(&buf) {
            self.click *= 0.985;
            *o += x + self.click;
        }
        if self.click.abs() < 1e-4 {
            self.click = 0.0;
        }
    }
}

/// How a string is played.
#[derive(Clone, Copy, Debug)]
pub struct Pluck {
    /// Seconds to fall by 60 dB.
    pub ring: f32,
    /// 0 bright .. 0.5 dull: how much treble each round trip loses.
    pub damp: f32,
    /// Where it is struck, as a part of its length.
    pub place: f32,
    /// Hardness of the pick: cut-off of the strike in Hz.
    pub hard: f32,
}

/// A plucked string: a loop of delay as long as one period, losing a little
/// treble each time round (Karplus-Strong, with the usual tuning, pick
/// position and pick hardness additions).
pub struct StringVoice {
    line: Delay,
    sr: f32,
    len: f32,
    target: f32,
    glide: f32,
    g: f32,
    damp: f32,
    ring: f32,
    y1: f32,
    pub group: usize,
    gate: i64,
    wait: usize,
    level: f32,
    quiet: u32,
    vib: f32,
    pub wobble: f32,
    age: f32,
    last: f32,
    click: f32,
}

impl StringVoice {
    pub fn new(sr: f32) -> Self {
        StringVoice {
            line: Delay::new((sr / 27.0) as usize + 8),
            sr,
            len: 100.0,
            target: 100.0,
            glide: 0.0,
            g: 0.0,
            damp: 0.2,
            ring: 1.0,
            y1: 0.0,
            group: 0,
            gate: 0,
            wait: 0,
            level: 0.0,
            quiet: 0,
            vib: 0.0,
            wobble: 0.0,
            age: 0.0,
            last: 0.0,
            click: 0.0,
        }
    }

    pub fn on(&self) -> bool {
        self.level > 0.0 || self.click.abs() > 1e-4
    }
    pub fn worth(&self) -> f32 {
        if self.level <= 0.0 { 0.0 } else { self.level + if self.gate > 0 { 1.0 } else { 0.0 } }
    }
    pub fn is_playing(&self, group: usize) -> bool {
        self.level > 0.0 && self.group == group
    }

    /// Loop length for a pitch, less what the damping filter itself delays.
    fn length(&self, hz: f32, damp: f32) -> f32 {
        let w = std::f32::consts::TAU * hz / self.sr;
        self.sr / hz - (damp * w.sin()).atan2(1.0 - damp + damp * w.cos()) / w
    }

    fn loss(&self, hz: f32, damp: f32, ring: f32) -> f32 {
        let w = std::f32::consts::TAU * hz / self.sr;
        // What the filter takes from the fundamental is made up for, so
        // `ring` means what it says; never above the edge of stability.
        let h = ((1.0 - damp + damp * w.cos()).powi(2) + (damp * w.sin()).powi(2)).sqrt();
        (10f32.powf(-3.0 / (hz * ring)) / h).min(0.99995)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn start(&mut self, p: &Pluck, group: usize, key: f32, vel: f32, gate: i64, wait: usize, seed: u32) {
        self.click += self.last;
        let sr = self.sr;
        let hz = midi_hz(key);
        self.damp = p.damp;
        self.ring = p.ring;
        self.len = self.length(hz, p.damp);
        self.target = self.len;
        self.glide = 1.0;
        self.g = self.loss(hz, p.damp, p.ring);
        self.group = group;
        self.gate = gate;
        self.wait = wait;
        self.quiet = 0;
        self.age = 0.0;
        self.y1 = 0.0;
        self.last = 0.0;

        // One period of strike: a triangular pull (what a pick does to a
        // string) roughened with noise, softened by velocity and hardness.
        let n = self.len as usize + 3;
        let mut noise = Noise(seed | 1);
        self.vib = (seed & 255) as f32 / 256.0;
        let mut soften = Pole::new((p.hard * (0.35 + 0.65 * vel)).min(sr * 0.4), sr);
        let period = sr / hz;
        let mut sum = 0.0;
        let mut power = 0.0;
        // Start the filter one period early so that it has settled.
        let shape = |i: usize, noise: &mut Noise| {
            let x = (i as f32 / period).fract();
            let edge = if x < p.place { x / p.place } else { (1.0 - x) / (1.0 - p.place) };
            // Difference of the pull: a step at the pick, which is bright.
            let step = if x < p.place { 1.0 - p.place } else { -p.place };
            edge * 0.3 - 0.15 + step * 0.9 + noise.next() * 0.35
        };
        for i in 0..n {
            soften.run(shape(i, &mut noise));
        }
        self.line.clear();
        for i in 0..n {
            let x = soften.run(shape(i, &mut noise));
            sum += x;
            power += x * x;
            self.line.push(x);
        }
        let mean = sum / n as f32;
        let rms = (power / n as f32 - mean * mean).max(1e-6).sqrt();
        let k = vel * 0.25 / rms;
        // Second pass in place: remove DC, set the level.
        for _ in 0..n {
            let x = self.line.at(n);
            self.line.push((x - mean) * k);
        }
        self.level = vel;
    }

    /// Bends to a new note (hammer-on, slide).
    pub fn slide(&mut self, key: f32, gate: i64) {
        let hz = midi_hz(key);
        self.target = self.length(hz, self.damp);
        self.glide = 1.0 - (-1.0 / (0.018 * self.sr)).exp();
        self.g = self.loss(hz, self.damp, self.ring);
        self.gate = gate;
    }

    pub fn render(&mut self, out: &mut [f32; BLOCK]) {
        let start = std::mem::take(&mut self.wait).min(BLOCK);
        self.age += BLOCK as f32 / self.sr;
        if self.gate > 0 {
            self.gate -= BLOCK as i64;
            if self.gate <= 0 {
                // A hand laid on the string.
                self.g = self.g.min(0.93);
                self.damp = self.damp.max(0.3);
            }
        }
        let mut bend = 1.0;
        if self.wobble > 0.0 {
            self.vib = (self.vib + 5.6 * BLOCK as f32 / self.sr).fract();
            bend += sine(self.vib) * self.wobble * ((self.age - 0.2) * 3.0).clamp(0.0, 1.0);
        }
        let mut peak = 0.0f32;
        for (i, o) in out.iter_mut().enumerate() {
            self.click *= 0.985;
            if i >= start && self.level > 0.0 {
                self.len += (self.target - self.len) * self.glide;
                let y = self.line.cubic(self.len * bend);
                let f = (1.0 - self.damp) * y + self.damp * self.y1;
                self.y1 = y;
                self.line.push(f * self.g + TINY);
                peak = peak.max(y.abs());
                self.last = y;
                *o += y;
            }
            *o += self.click;
        }
        if self.click.abs() < 1e-4 {
            self.click = 0.0;
        }
        if peak < 2e-4 {
            self.quiet += 1;
            // Two periods of the lowest note without a sound.
            if self.quiet as usize * BLOCK > 3000 {
                self.level = 0.0;
                self.last = 0.0;
            }
        } else {
            self.quiet = 0;
            self.level = peak;
        }
    }
}

/// How the drum kit of a style is tuned.
#[derive(Clone, Copy, Debug)]
pub struct Kit {
    pub kick_hz: f32,
    pub kick_drop: f32,
    pub kick_len: f32,
    pub click: f32,
    pub snare_hz: f32,
    pub snare_len: f32,
    pub snap: f32,
    pub drive: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    Kick,
    Snare,
    Clap,
    Tom,
}

/// Skinned drums, played live so that every hit differs a little.
#[derive(Clone)]
pub struct DrumVoice {
    hit: Hit,
    phase: [f32; 2],
    hz: f32,
    drop: f32,
    bend: f32,
    bend_k: f32,
    body: f32,
    body_k: f32,
    air: f32,
    air_k: f32,
    vel: f32,
    snap: f32,
    drive: f32,
    noise: Noise,
    f: [Svf; 2],
    t: usize,
    wait: usize,
    live: bool,
    sr: f32,
}

impl DrumVoice {
    pub fn new(sr: f32) -> Self {
        DrumVoice {
            hit: Hit::Kick,
            phase: [0.0; 2],
            hz: 50.0,
            drop: 0.0,
            bend: 0.0,
            bend_k: 0.0,
            body: 0.0,
            body_k: 0.0,
            air: 0.0,
            air_k: 0.0,
            vel: 0.0,
            snap: 0.0,
            drive: 1.0,
            noise: Noise(1),
            f: [Svf::default(); 2],
            t: 0,
            wait: 0,
            live: false,
            sr,
        }
    }
    pub fn on(&self) -> bool {
        self.live
    }
    pub fn hit(&self) -> Hit {
        self.hit
    }
    pub fn worth(&self) -> f32 {
        if self.live { self.vel * self.body.max(self.air) } else { 0.0 }
    }

    pub fn start(&mut self, hit: Hit, kit: &Kit, key: i32, vel: f32, wait: usize, seed: u32) {
        let sr = self.sr;
        let vary = 1.0 + Noise(seed | 1).next() * 0.012;
        self.hit = hit;
        self.phase = [0.0; 2];
        self.bend = 1.0;
        self.body = 1.0;
        self.air = 1.0;
        self.vel = vel;
        self.noise = Noise(seed.wrapping_mul(2654435761) | 1);
        self.f = [Svf::default(); 2];
        self.t = 0;
        self.wait = wait;
        self.live = true;
        self.drive = kit.drive;
        match hit {
            Hit::Kick => {
                self.hz = kit.kick_hz * vary;
                self.drop = kit.kick_drop;
                self.bend_k = t60(0.16, sr);
                self.body_k = t60(kit.kick_len, sr);
                self.air_k = t60(0.03, sr);
                self.snap = kit.click;
                self.f[0].set(3200.0, 0.8, sr);
            }
            Hit::Snare => {
                self.hz = kit.snare_hz * vary;
                self.drop = 0.45;
                self.bend_k = t60(0.08, sr);
                self.body_k = t60(0.22, sr);
                self.air_k = t60(kit.snare_len * (0.6 + 0.4 * vel), sr);
                self.snap = kit.snap;
                self.f[0].set(1700.0 + 1500.0 * vel, 0.6, sr);
                self.f[1].set(320.0, 0.7, sr);
            }
            Hit::Clap => {
                self.air_k = t60(0.26, sr);
                self.f[0].set(1250.0 * vary, 1.6, sr);
                self.f[1].set(500.0, 0.7, sr);
            }
            Hit::Tom => {
                self.hz = midi_hz(key as f32) * 0.5 * vary * 1.35;
                self.drop = 0.7;
                self.bend_k = t60(0.22, sr);
                self.body_k = t60(0.55, sr);
                self.air_k = t60(0.09, sr);
                self.snap = 0.35;
                self.f[0].set(1400.0, 0.7, sr);
            }
        }
    }

    pub fn render(&mut self, out: &mut [f32; BLOCK]) {
        let start = std::mem::take(&mut self.wait).min(BLOCK);
        let sr = self.sr;
        let v = self.vel;
        for o in &mut out[start..] {
            let w = self.noise.next();
            let x = match self.hit {
                Hit::Kick | Hit::Tom => {
                    let f = self.hz * (1.0 + self.drop * self.bend) / sr;
                    self.phase[0] = (self.phase[0] + f).fract();
                    let body = soft(sine(self.phase[0]) * self.body * self.drive) * 1.1;
                    body + self.f[0].run(w).1 * self.air * self.snap
                }
                Hit::Snare => {
                    let f = self.hz * (1.0 + self.drop * self.bend) / sr;
                    self.phase[0] = (self.phase[0] + f).fract();
                    self.phase[1] = (self.phase[1] + f * 1.78).fract();
                    let body = (sine(self.phase[0]) * 0.7 + sine(self.phase[1]) * 0.35) * self.body;
                    let (_, band, high) = self.f[0].run(w);
                    let wires = self.f[1].run(band * 0.7 + high * 0.5).2 * self.air;
                    soft((body * (1.0 - self.snap * 0.5) + wires * self.snap * 1.6) * self.drive) * 0.8
                }
                Hit::Clap => {
                    // Three quick hands, then the room.
                    let ms = self.t as f32 * 1000.0 / sr;
                    let hands = if ms < 27.0 { 1.0 - (ms % 9.0) / 9.0 } else { self.air };
                    if ms < 27.0 {
                        self.air = 1.0;
                    }
                    let band = self.f[0].run(w).1;
                    self.f[1].run(band).2 * hands * 1.3
                }
            };
            self.bend *= self.bend_k;
            self.body *= self.body_k;
            self.air *= self.air_k;
            self.t += 1;
            *o += x * v;
        }
        if self.t > 2000 && self.body.max(self.air) < 1e-3 || self.t as f32 > sr * 2.0 {
            self.live = false;
        }
        if self.hit == Hit::Clap && self.air < 1e-3 {
            self.live = false;
        }
    }
}

/// Cymbals take hundreds of partials. They are computed once at start, from
/// sines and noise, and then replayed.
pub struct Cymbals {
    pub closed: [Vec<f32>; 3],
    pub open: Vec<f32>,
    pub ride: [Vec<f32>; 2],
    pub crash: Vec<f32>,
}

impl Cymbals {
    pub fn new(sr: f32, seed: u64) -> Cymbals {
        let mut r = Rng::new(seed);
        // Partials are stretched evenly in pitch; high ones die first.
        let mut metal = |lo: f32, hi: f32, partials: usize, len: f32, ring: f32, wash: f32| -> Vec<f32> {
            let n = (len * sr) as usize;
            let mut out = vec![0.0f32; n];
            for i in 0..partials {
                let x = (i as f32 + r.unit()) / partials as f32;
                let f = lo * (hi / lo).powf(x);
                if f > sr * 0.45 {
                    continue;
                }
                let w = std::f32::consts::TAU * f / sr;
                let (ds, dc) = w.sin_cos();
                let k = t60(ring * (1.25 - 0.9 * x) * (0.6 + 0.8 * r.unit()), sr);
                let a = (0.4 + r.unit()) * (1.0 - 0.35 * (2.0 * x - 1.0).abs());
                let (mut s, mut c) = (0.0f32, a);
                for y in &mut out {
                    *y += s;
                    (s, c) = ((s * dc + c * ds) * k, (c * dc - s * ds) * k);
                }
            }
            let mut noise = Noise(r.next() | 1);
            let mut hp = [Svf::default(); 2];
            hp[0].set(lo.max(5200.0), 0.7, sr);
            hp[1].set((lo * 0.8).max(300.0), 0.7, sr);
            let k = t60(ring * 0.55, sr);
            let mut a = wash * (partials as f32).sqrt();
            for y in &mut out {
                let hiss = hp[0].run(noise.next()).2 * a;
                *y = hp[1].run(*y + hiss).2;
                a *= k;
            }
            // Even level, short fades at both ends.
            let peak = out.iter().fold(1e-6f32, |m, x| m.max(x.abs()));
            for (i, y) in out.iter_mut().enumerate() {
                let tail = ((n - i) as f32 / (0.02 * sr)).min(1.0);
                *y *= tail * (i as f32 / 12.0).min(1.0) / peak;
            }
            out
        };
        Cymbals {
            closed: [
                metal(5200.0, 15500.0, 36, 0.12, 0.09, 0.8),
                metal(5000.0, 15000.0, 36, 0.12, 0.075, 0.9),
                metal(5400.0, 16000.0, 36, 0.14, 0.11, 0.8),
            ],
            open: metal(4600.0, 15500.0, 48, 0.6, 0.65, 0.7),
            ride: [metal(900.0, 13000.0, 48, 1.3, 1.6, 0.25), metal(950.0, 13500.0, 48, 1.3, 1.5, 0.25)],
            crash: metal(420.0, 15000.0, 110, 2.4, 2.4, 0.8),
        }
    }
}
