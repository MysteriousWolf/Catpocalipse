//! Building blocks of the synthesiser. Nothing here allocates after `new`.

use std::f32::consts::{PI, TAU};

/// Too small to hear, big enough to keep decaying loops away from denormal
/// numbers, which are very slow where they cannot be switched off (WebAssembly).
pub const TINY: f32 = 1e-15;

pub fn midi_hz(key: f32) -> f32 {
    440.0 * 2f32.powf((key - 69.0) / 12.0)
}

/// Per-sample multiplier that falls by 60 dB in `t` seconds.
pub fn t60(t: f32, sr: f32) -> f32 {
    10f32.powf(-3.0 / (t.max(1e-4) * sr))
}

/// Cheap, smooth soft clipper with an exact, cheap integral.
#[inline]
pub fn soft(x: f32) -> f32 {
    x / (1.0 + x * x).sqrt()
}

const TABLE: usize = 2048;
const LEVELS: usize = 21;

/// Band-limited sawtooth, added up from sines once at start. One table per
/// half octave, each holding only the harmonics that fit below half the
/// sample rate, so that high notes do not alias.
pub struct Saw {
    data: Vec<f32>,
}

impl Saw {
    pub fn new(sr: f32) -> Saw {
        let mut data = vec![0.0f32; LEVELS * (TABLE + 1)];
        for l in 0..LEVELS {
            let top = 20.0 * 2f32.powf((l as f32 + 1.0) / 2.0);
            let h = ((0.46 * sr / top) as usize).clamp(1, TABLE / 4);
            let row = &mut data[l * (TABLE + 1)..][..TABLE + 1];
            for k in 1..=h {
                let w = std::f64::consts::TAU * k as f64 / TABLE as f64;
                let (mut s, mut c) = (0.0f64, 1.0f64);
                let (ds, dc) = w.sin_cos();
                let a = -2.0 / (std::f64::consts::PI * k as f64);
                for x in row.iter_mut() {
                    *x += (a * s) as f32;
                    (s, c) = (s * dc + c * ds, c * dc - s * ds);
                }
            }
        }
        Saw { data }
    }

    /// The table to use for a note of `hz`.
    pub fn level(hz: f32) -> usize {
        ((hz / 20.0).max(1.0).log2() * 2.0) as usize
    }

    #[inline]
    pub fn row(&self, level: usize) -> &[f32; TABLE + 1] {
        let l = level.min(LEVELS - 1) * (TABLE + 1);
        self.data[l..l + TABLE + 1].try_into().unwrap()
    }
}

/// A phase as a whole number: one turn is 2^32, so it wraps by itself and
/// needs neither rounding nor a branch.
pub fn turns(x: f32) -> u32 {
    (x as f64 * 4294967296.0) as i64 as u32
}

/// Reads a table at a phase.
#[inline]
pub fn read(row: &[f32; TABLE + 1], phase: u32) -> f32 {
    let i = (phase >> 21) as usize;
    let f = (phase & 0x1F_FFFF) as f32 * (1.0 / 2097152.0);
    row[i] + (row[i + 1] - row[i]) * f
}

/// Sine of a phase counted in turns, any value; error below 0.1 %.
#[inline]
pub fn sine(phase: f32) -> f32 {
    half_sine(phase - (phase + 0.5).floor())
}

/// Sine of a whole-number phase.
#[inline]
pub fn sine_at(phase: u32) -> f32 {
    half_sine(phase as i32 as f32 * (1.0 / 4294967296.0))
}

#[inline]
fn half_sine(x: f32) -> f32 {
    // Bhaskara-like parabola pair, refined once.
    let y = 8.0 * x - 16.0 * x * x.abs();
    y * (0.775 + 0.225 * y.abs())
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Noise(pub u32);

impl Noise {
    #[inline]
    pub fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(196314165).wrapping_add(907633515);
        self.0 as i32 as f32 * (1.0 / 2147483648.0)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Stage {
    Off,
    Attack,
    Decay,
    Release,
}

/// Times in seconds.
#[derive(Clone, Copy, Debug)]
pub struct Adsr {
    pub a: f32,
    pub d: f32,
    pub s: f32,
    pub r: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Env {
    stage: Stage,
    pub v: f32,
    up: f32,
    dec: f32,
    rel: f32,
    sus: f32,
}

impl Env {
    pub const OFF: Env = Env { stage: Stage::Off, v: 0.0, up: 0.0, dec: 0.0, rel: 0.0, sus: 0.0 };

    /// `rate` is how often `tick` is called per second.
    pub fn start(&mut self, p: &Adsr, rate: f32) {
        self.stage = Stage::Attack;
        self.up = 1.0 / (p.a * rate).max(1.0);
        self.dec = t60(p.d, rate);
        self.rel = t60(p.r, rate);
        self.sus = p.s;
    }

    pub fn release(&mut self) {
        if self.stage != Stage::Off {
            self.stage = Stage::Release;
        }
    }

    pub fn on(&self) -> bool {
        self.stage != Stage::Off
    }

    #[inline]
    pub fn tick(&mut self) -> f32 {
        match self.stage {
            Stage::Off => self.v = 0.0,
            Stage::Attack => {
                self.v += self.up;
                if self.v >= 1.0 {
                    self.v = 1.0;
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => {
                self.v = self.sus + (self.v - self.sus) * self.dec;
                if self.sus <= 0.0 && self.v < 5e-4 {
                    self.stage = Stage::Off;
                }
            }
            Stage::Release => {
                self.v *= self.rel;
                if self.v < 5e-4 {
                    self.stage = Stage::Off;
                }
            }
        }
        self.v
    }
}

/// Four-pole low-pass in the manner of the transistor ladder, solved without
/// the usual one-sample delay in its feedback, so that it stays in tune and
/// stable when swept. Only the input sum saturates.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ladder {
    s: [f32; 4],
    g: f32,
    k: f32,
    clip: Clip,
}

impl Ladder {
    pub fn set(&mut self, hz: f32, res: f32, sr: f32) {
        let w = (PI * (hz / sr).clamp(0.0005, 0.42)).tan();
        self.g = w / (1.0 + w);
        self.k = res.clamp(0.0, 0.97) * 4.0;
    }

    #[inline]
    pub fn run(&mut self, x: f32) -> f32 {
        let g = self.g;
        let h = 1.0 - g;
        let s = &mut self.s;
        let fb = ((s[0] * g + s[1]) * g + s[2]) * g + s[3];
        let g2 = g * g;
        // Give back the bass that resonance takes away.
        let u = (x * (1.0 + 0.5 * self.k) - self.k * h * fb) / (1.0 + self.k * g2 * g2);
        let mut y = self.clip.run(u);
        for s in s.iter_mut() {
            let v = (y - *s) * g;
            y = v + *s;
            *s = y + v + TINY;
        }
        y
    }
}

/// Two-pole state-variable filter, trapezoidal: low, band and high together.
#[derive(Clone, Copy, Debug, Default)]
pub struct Svf {
    a: f32,
    b: f32,
    s1: f32,
    s2: f32,
    k: f32,
}

impl Svf {
    pub fn set(&mut self, hz: f32, q: f32, sr: f32) {
        let g = (PI * (hz / sr).clamp(0.0003, 0.45)).tan();
        self.k = 1.0 / q;
        self.a = 1.0 / (1.0 + g * (g + self.k));
        self.b = g;
    }

    /// (low, band, high)
    #[inline]
    pub fn run(&mut self, x: f32) -> (f32, f32, f32) {
        let g = self.b;
        let v3 = x - self.s2;
        let v1 = self.a * (self.s1 + g * v3);
        let v2 = self.s2 + g * v1;
        self.s1 = 2.0 * v1 - self.s1 + TINY;
        self.s2 = 2.0 * v2 - self.s2;
        (v2, v1, x - self.k * v1 - v2)
    }
}

/// Ordinary two-pole equaliser section.
#[derive(Clone, Copy, Debug, Default)]
pub struct Biquad {
    b: [f32; 3],
    a: [f32; 2],
    z: [f32; 2],
}

impl Biquad {
    fn from(b: [f32; 3], a: [f32; 3]) -> Biquad {
        let k = 1.0 / a[0];
        Biquad { b: b.map(|x| x * k), a: [a[1] * k, a[2] * k], z: [0.0; 2] }
    }

    pub fn low(hz: f32, q: f32, sr: f32) -> Biquad {
        let (s, c) = (TAU * hz / sr).sin_cos();
        let al = s / (2.0 * q);
        Biquad::from([(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0], [1.0 + al, -2.0 * c, 1.0 - al])
    }

    pub fn high(hz: f32, q: f32, sr: f32) -> Biquad {
        let (s, c) = (TAU * hz / sr).sin_cos();
        let al = s / (2.0 * q);
        Biquad::from([(1.0 + c) / 2.0, -1.0 - c, (1.0 + c) / 2.0], [1.0 + al, -2.0 * c, 1.0 - al])
    }

    pub fn peak(hz: f32, q: f32, db: f32, sr: f32) -> Biquad {
        let (s, c) = (TAU * hz / sr).sin_cos();
        let al = s / (2.0 * q);
        let a = 10f32.powf(db / 40.0);
        Biquad::from([1.0 + al * a, -2.0 * c, 1.0 - al * a], [1.0 + al / a, -2.0 * c, 1.0 - al / a])
    }

    #[inline]
    pub fn run(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1] + TINY;
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// One-pole low-pass.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pole {
    pub y: f32,
    k: f32,
}

impl Pole {
    pub fn new(hz: f32, sr: f32) -> Pole {
        Pole { y: 0.0, k: 1.0 - (-TAU * hz / sr).exp() }
    }
    pub fn set(&mut self, hz: f32, sr: f32) {
        self.k = 1.0 - (-TAU * hz / sr).exp();
    }
    #[inline]
    pub fn run(&mut self, x: f32) -> f32 {
        self.y += (x - self.y) * self.k + TINY;
        self.y
    }
}

/// Delay line with a power-of-two length.
pub struct Delay {
    buf: Box<[f32]>,
    w: usize,
}

impl Delay {
    pub fn new(at_least: usize) -> Delay {
        Delay { buf: vec![0.0; (at_least + 4).next_power_of_two()].into_boxed_slice(), w: 0 }
    }
    pub fn clear(&mut self) {
        self.buf.fill(0.0);
    }
    #[inline]
    pub fn push(&mut self, x: f32) {
        let m = self.buf.len() - 1;
        self.buf[self.w & m] = x;
        self.w = self.w.wrapping_add(1) & m;
    }
    /// The sample pushed `n` pushes ago; 1 is the latest.
    #[inline]
    pub fn at(&self, n: usize) -> f32 {
        let m = self.buf.len() - 1;
        self.buf[self.w.wrapping_sub(n) & m]
    }
    #[inline]
    pub fn lerp(&self, n: f32) -> f32 {
        let i = n as usize;
        let f = n - i as f32;
        let a = self.at(i);
        a + (self.at(i + 1) - a) * f
    }
    /// Third-order interpolation: keeps the treble of a string alive.
    #[inline]
    pub fn cubic(&self, n: f32) -> f32 {
        let i = n as usize;
        let d = n - i as f32 + 1.0;
        let (d1, d2, d3) = (d - 1.0, d - 2.0, d - 3.0);
        self.at(i - 1) * (-d1 * d2 * d3 / 6.0)
            + self.at(i) * (d * d2 * d3 / 2.0)
            + self.at(i + 1) * (-d * d1 * d3 / 2.0)
            + self.at(i + 2) * (d * d1 * d2 / 6.0)
    }
}

/// Raises and lowers the sample rate by `OVER` with a linear-phase filter.
pub const TAPS: usize = 16;

pub struct Over {
    n: usize,
    /// One row of filter taps per in-between sample.
    up: [[f32; TAPS]; 4],
    /// The whole filter, for the way down.
    down: [f32; TAPS * 4],
    hist: [f32; TAPS * 2],
    hw: usize,
    post: [f32; TAPS * 8],
    pw: usize,
}

impl Over {
    /// `n` is 2 or 4.
    pub fn new(n: usize) -> Over {
        let len = TAPS * n;
        let mut h = [0.0f32; TAPS * 4];
        // Kaiser-windowed sinc, stop band about 70 dB down. Cut-off just under
        // the old Nyquist: a guitar speaker has nothing up there anyway.
        let beta = 6.8f32;
        let bessel = |x: f32| {
            let (mut s, mut t) = (1.0f32, 1.0f32);
            for k in 1..20 {
                t *= (x / 2.0 / k as f32).powi(2);
                s += t;
            }
            s
        };
        let fc = 0.40 / n as f32;
        let mut sum = 0.0;
        for (i, h) in h[..len].iter_mut().enumerate() {
            let x = i as f32 - (len as f32 - 1.0) / 2.0;
            let r = 2.0 * x / (len as f32 - 1.0);
            let w = bessel(beta * (1.0 - r * r).max(0.0).sqrt()) / bessel(beta);
            let s = if x == 0.0 { 2.0 * fc } else { (TAU * fc * x).sin() / (PI * x) };
            *h = s * w;
            sum += *h;
        }
        for x in &mut h {
            *x /= sum;
        }
        let mut up = [[0.0; TAPS]; 4];
        for p in 0..n {
            for t in 0..TAPS {
                // Newest sample last, to match the history order.
                up[p][TAPS - 1 - t] = h[t * n + p] * n as f32;
            }
        }
        Over { n, up, down: h, hist: [0.0; TAPS * 2], hw: 0, post: [0.0; TAPS * 8], pw: 0 }
    }

    /// Runs `f` on every in-between sample of one input sample.
    #[inline]
    pub fn run(&mut self, x: f32, mut f: impl FnMut(f32) -> f32) -> f32 {
        // Both histories are written twice so that a straight slice exists.
        self.hist[self.hw] = x;
        self.hist[self.hw + TAPS] = x;
        self.hw = (self.hw + 1) % TAPS;
        let h: &[f32; TAPS] = self.hist[self.hw..self.hw + TAPS].try_into().unwrap();
        let len = TAPS * self.n;
        for p in 0..self.n {
            let y = f(dot(h, &self.up[p]));
            self.post[self.pw] = y;
            self.post[self.pw + len] = y;
            self.pw = (self.pw + 1) % len;
        }
        let s = &self.post[self.pw..self.pw + len];
        // The filter is symmetric, so order does not matter.
        let mut y = 0.0;
        for (a, b) in s.as_chunks::<TAPS>().0.iter().zip(self.down.as_chunks::<TAPS>().0) {
            y += dot(a, b);
        }
        y
    }
}

#[inline]
fn dot(a: &[f32; TAPS], b: &[f32; TAPS]) -> f32 {
    // Four sums side by side: the compiler turns this into vector code.
    let mut s = [0.0f32; 4];
    for i in 0..TAPS / 4 {
        for j in 0..4 {
            s[j] += a[i * 4 + j] * b[i * 4 + j];
        }
    }
    s[0] + s[1] + s[2] + s[3]
}

/// Soft clipper averaged over the step between two samples, which removes most
/// of the aliasing before any oversampling. For x/sqrt(1+x²) the average has a
/// closed form without the usual division by nearly zero.
#[derive(Clone, Copy, Debug, Default)]
pub struct Clip {
    x: f32,
    r: f32,
}

impl Clip {
    #[inline]
    pub fn run(&mut self, x: f32) -> f32 {
        let r = (1.0 + x * x).sqrt();
        let y = (x + self.x) / (r + self.r.max(1.0));
        self.x = x;
        self.r = r;
        y
    }
}
