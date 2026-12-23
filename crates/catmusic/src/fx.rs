//! What happens to the sound after the instruments: amplifiers, rooms, the
//! final level.

use crate::dsp::*;
use crate::voices::BLOCK;

/// Two-stage valve-like guitar amplifier and speaker cabinet.
pub struct Amp {
    over: Over,
    pre: [Biquad; 2],
    clip: [Clip; 2],
    mid_dc: Pole,
    mid_lp: Pole,
    cab: [Biquad; 5],
    pub gain: f32,
    pub level: f32,
    bias: f32,
}

impl Amp {
    pub fn new(sr: f32, over: usize, lead: bool) -> Amp {
        let hi = sr * over as f32;
        let tight = if lead { 180.0 } else { 110.0 };
        Amp {
            over: Over::new(over),
            // Less bass and more middle going in, or the distortion turns to mud.
            pre: [Biquad::high(tight, 0.7, sr), Biquad::peak(850.0, 0.7, 5.0, sr)],
            clip: [Clip::default(); 2],
            mid_dc: Pole::new(35.0, hi),
            mid_lp: Pole::new(7500.0, hi),
            // A closed box with 12-inch speakers: nothing below 80 Hz, a thump
            // at 120, a dip, bite at 2.6 kHz, and a steep fall above 5 kHz.
            cab: [
                Biquad::high(82.0, 0.8, sr),
                Biquad::peak(120.0, 1.2, 3.0, sr),
                Biquad::peak(480.0, 0.9, if lead { -1.0 } else { -4.0 }, sr),
                Biquad::peak(2600.0, 1.1, 5.0, sr),
                Biquad::low(4800.0, 0.9, sr),
            ],
            gain: 8.0,
            level: 1.0,
            bias: 0.18,
        }
    }

    pub fn run(&mut self, buf: &mut [f32; BLOCK]) {
        let (g, bias) = (self.gain, self.bias);
        for x in buf.iter_mut() {
            let y = self.pre[0].run(*x);
            let y = self.pre[1].run(y);
            let [c0, c1] = &mut self.clip;
            let (dc, lp) = (&mut self.mid_dc, &mut self.mid_lp);
            let y = self.over.run(y, |x| {
                let a = c0.run(x * g + bias);
                let a = a - dc.run(a);
                c1.run(lp.run(a) * 2.6)
            });
            let mut y = y;
            for c in &mut self.cab {
                y = c.run(y);
            }
            *x = y * self.level;
        }
    }
}

/// Stereo chorus: two slowly moving echoes, one per side.
pub struct Chorus {
    line: Delay,
    lfo: [f32; 2],
    sr: f32,
}

impl Chorus {
    pub fn new(sr: f32) -> Chorus {
        Chorus { line: Delay::new((sr * 0.03) as usize), lfo: [0.0, 0.31], sr }
    }

    /// Adds `x` and its two copies to `l` and `r`.
    pub fn run(&mut self, x: &[f32; BLOCK], l: &mut [f32; BLOCK], r: &mut [f32; BLOCK], depth: f32) {
        let mut d = [0.0; 2];
        let mut dd = [0.0; 2];
        for i in 0..2 {
            let at = |p: f32| (0.0085 + 0.0032 * sine(p)) * self.sr;
            let step = [0.51, 0.67][i] / self.sr * BLOCK as f32;
            d[i] = at(self.lfo[i]);
            self.lfo[i] = (self.lfo[i] + step).fract();
            dd[i] = (at(self.lfo[i]) - d[i]) / BLOCK as f32;
        }
        for i in 0..BLOCK {
            self.line.push(x[i]);
            let a = self.line.lerp(d[0]);
            let b = self.line.lerp(d[1]);
            l[i] += x[i] * 0.7 + a * depth;
            r[i] += x[i] * 0.7 + b * depth;
            d[0] += dd[0];
            d[1] += dd[1];
        }
    }
}

/// Echo that alternates between the sides, in time with the music.
pub struct Echo {
    l: Delay,
    r: Delay,
    lp: [Pole; 2],
    hp: [Pole; 2],
    time: f32,
    sr: f32,
}

impl Echo {
    pub fn new(sr: f32) -> Echo {
        Echo {
            l: Delay::new(sr as usize),
            r: Delay::new(sr as usize),
            lp: [Pole::new(3800.0, sr); 2],
            hp: [Pole::new(220.0, sr); 2],
            time: 0.4 * sr,
            sr,
        }
    }

    pub fn run(&mut self, x: &[f32; BLOCK], l: &mut [f32; BLOCK], r: &mut [f32; BLOCK], seconds: f32) {
        let want = (seconds * self.sr).min(self.sr * 0.98);
        for i in 0..BLOCK {
            // Tempo only changes between songs; slide there like tape.
            self.time += (want - self.time) * 0.0002;
            let a = self.l.lerp(self.time);
            let b = self.r.lerp(self.time);
            let fb = self.lp[0].run(b);
            let fb = fb - self.hp[0].run(fb);
            let on = self.lp[1].run(a);
            let on = on - self.hp[1].run(on);
            self.l.push(x[i] + fb * 0.42);
            self.r.push(on * 0.8);
            l[i] += a;
            r[i] += b;
        }
    }
}

/// Reverb: `N` echoes of different length that all feed each other
/// (feedback delay network with a Householder matrix).
pub struct Room<const N: usize> {
    lines: [Delay; N],
    len: [usize; N],
    g: [f32; N],
    damp: [Pole; N],
    smear: [(Delay, usize); 4],
    wob: f32,
    sr: f32,
}

impl<const N: usize> Room<N> {
    pub fn new(sr: f32, size: f32, seconds: f32, dull_hz: f32) -> Room<N> {
        // Primes, so that echoes of different lines rarely coincide.
        const P: [usize; 8] = [1433, 2797, 1867, 2399, 1601, 2617, 2053, 2251];
        let k = size * sr / 48000.0;
        let len = std::array::from_fn(|i| (P[i % 8] as f32 * k) as usize);
        let mut r = Room {
            lines: std::array::from_fn(|i| Delay::new(len[i] + 16)),
            len,
            g: [0.0; N],
            damp: [Pole::new(dull_hz, sr); N],
            smear: [241usize, 383, 557, 701].map(|n| {
                let n = (n as f32 * k.min(1.0)) as usize + 1;
                (Delay::new(n), n)
            }),
            wob: 0.0,
            sr,
        };
        r.seconds(seconds);
        r
    }

    pub fn seconds(&mut self, t: f32) {
        for i in 0..N {
            self.g[i] = 10f32.powf(-3.0 * self.len[i] as f32 / (self.sr * t));
        }
    }

    pub fn run(&mut self, inl: &[f32; BLOCK], inr: &[f32; BLOCK], l: &mut [f32; BLOCK], r: &mut [f32; BLOCK]) {
        self.wob = (self.wob + 0.37 * BLOCK as f32 / self.sr).fract();
        let wob = 6.0 + 5.0 * sine(self.wob);
        for i in 0..BLOCK {
            let mut x = [inl[i], inr[i]];
            // Smear clicks into a wash before they enter.
            for (k, (d, n)) in self.smear.iter_mut().enumerate() {
                let x = &mut x[k & 1];
                let y = d.at(*n);
                let v = *x + y * 0.62;
                d.push(v);
                *x = y - v * 0.62;
            }
            let mut v = [0.0f32; N];
            for k in 0..N {
                // One line drifts slightly, which hides the metallic ring.
                let y = if k == 1 { self.lines[k].lerp(self.len[k] as f32 + wob) } else { self.lines[k].at(self.len[k]) };
                v[k] = self.damp[k].run(y) * self.g[k];
            }
            let sum: f32 = v.iter().sum::<f32>() * 2.0 / N as f32;
            let (mut a, mut b) = (0.0, 0.0);
            for k in 0..N {
                self.lines[k].push(x[k & 1] + v[k] - sum + TINY);
                let s = if k & 2 == 0 { v[k] } else { -v[k] };
                if k & 1 == 0 { a += s } else { b += s }
            }
            l[i] += a;
            r[i] += b;
        }
    }
}

/// Keeps peaks under a ceiling. Looks a few blocks ahead, so gain has moved
/// before the peak arrives and nothing is ever cut off.
pub struct Limiter {
    /// Audio waiting its turn, and the gain each block needs.
    wait: [[[f32; BLOCK]; 2]; AHEAD],
    need: [f32; AHEAD],
    at: usize,
    gain: f32,
    release: f32,
    pub ceiling: f32,
}
const AHEAD: usize = 6;

impl Limiter {
    pub fn new(sr: f32) -> Limiter {
        Limiter {
            wait: [[[0.0; BLOCK]; 2]; AHEAD],
            need: [1.0; AHEAD],
            at: 0,
            gain: 1.0,
            release: 1.0 - (-(BLOCK as f32) / (0.12 * sr)).exp(),
            ceiling: 0.84,
        }
    }

    pub fn run(&mut self, l: &mut [f32; BLOCK], r: &mut [f32; BLOCK]) {
        let peak = l.iter().chain(r.iter()).fold(0.0f32, |m, x| m.max(x.abs()));
        self.wait[self.at] = [*l, *r];
        self.need[self.at] = if peak > self.ceiling { self.ceiling / peak } else { 1.0 };
        self.at = (self.at + 1) % AHEAD;
        // `at` is now the oldest block: the one that leaves.
        let need = |k: usize| self.need[(self.at + k) % AHEAD];
        let mut goal = need(0).min(need(1));
        for k in 2..AHEAD {
            // Later blocks pull a little already.
            goal = goal.min(1.0 - (1.0 - need(k)) * (1.0 - (k - 1) as f32 / (AHEAD - 1) as f32));
        }
        let end = goal.min(self.gain + (1.0 - self.gain) * self.release);
        let step = (end - self.gain) / BLOCK as f32;
        let [a, b] = &self.wait[self.at];
        for i in 0..BLOCK {
            let g = self.gain + step * (i + 1) as f32;
            l[i] = a[i] * g;
            r[i] = b[i] * g;
        }
        self.gain = end;
    }
}
