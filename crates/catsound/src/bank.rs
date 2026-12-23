//! The recordings: decoded once at start, with their melody measured, so that
//! pitch, length and body size can be changed separately while playing.

use std::io::Cursor;

/// Sample rate of every recording.
pub const RATE: f32 = 32_000.0;
/// Space after each recording, so that reading a little past the end is fine.
const PAD: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Kind {
    Meow,
    /// A kitten's call.
    Mew,
    /// The short rolling greeting, also called a chirp.
    Trill,
    Purr,
    Hiss,
    Growl,
    /// The long wail of a cat fight.
    Yowl,
    /// The clicking at birds behind a window.
    Chatter,
    Bark,
    DogGrowl,
    Whine,
    Songbird,
    Pigeon,
    Gull,
    Crow,
    StepHard,
    StepGravel,
    StepGrass,
    Rain,
    Wind,
    Waves,
    Thunder,
    /// Not recorded: an [`crate::Effect`], whose number is in `Clip::who`.
    Made,
}

/// How a recording may be bent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// Has a melody: pitch, length and body size change separately.
    Voiced,
    /// Noise such as a hiss: length changes separately from colour.
    Noise,
    /// Short and sharp such as a bark or a step: played as it is, faster or slower.
    Hit,
    /// Goes on for ever: purrs and weather.
    Loop,
}

/// One place where a piece may be cut out. Pieces are one wave to each side.
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub at: f32,
    /// Length of one wave in samples.
    pub period: f32,
    pub voiced: bool,
}

pub struct Clip {
    pub name: &'static str,
    pub kind: Kind,
    pub shape: Shape,
    /// Recordings of the same animal share a number.
    pub who: u8,
    pub(crate) data: Vec<f32>,
    pub(crate) marks: Vec<Mark>,
    /// Typical wave length, 0 when there is no melody.
    pub(crate) period: f32,
}

impl Clip {
    pub fn seconds(&self) -> f32 {
        self.len() as f32 / RATE
    }
    pub fn len(&self) -> usize {
        self.data.len() - PAD
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// Typical pitch in Hz, 0 when there is no melody.
    pub fn hz(&self) -> f32 {
        if self.period > 0.0 { RATE / self.period } else { 0.0 }
    }
    /// Share of the recording in which a melody was found.
    pub fn voiced(&self) -> f32 {
        self.marks.iter().filter(|m| m.voiced).map(|m| m.period).sum::<f32>() / self.len().max(1) as f32
    }
    /// The melody as found: seconds and Hz for every wave.
    pub fn melody(&self) -> impl Iterator<Item = (f32, f32)> + '_ {
        self.marks.iter().filter(|m| m.voiced).map(|m| (m.at / RATE, RATE / m.period))
    }
    /// The recording itself, at [`RATE`].
    pub fn samples(&self) -> &[f32] {
        &self.data[..self.len()]
    }
}

/// What is known about a recording before it is decoded. The table is written
/// by `tools/mksound.py`.
pub struct Entry {
    pub name: &'static str,
    pub kind: Kind,
    pub shape: Shape,
    pub who: u8,
    #[cfg(feature = "embed")]
    pub(crate) ogg: &'static [u8],
}

pub struct Bank {
    pub clips: Vec<Clip>,
}

#[derive(Debug)]
pub struct BadSound(pub &'static str, pub String);

impl std::fmt::Display for BadSound {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "sound {}: {}", self.0, self.1)
    }
}
impl std::error::Error for BadSound {}

impl Bank {
    /// The recordings that are part of the program.
    #[cfg(feature = "embed")]
    pub fn builtin() -> Bank {
        let clips = crate::clips::CLIPS.iter().map(|e| Clip::new(e, e.ogg)).collect::<Result<_, _>>();
        let mut clips = clips.unwrap_or_else(|e| panic!("{e}"));
        crate::made::add_to(&mut clips);
        Bank { clips }
    }

    /// Reads the recordings through `get`, which is given a name such as
    /// `meow_a` and returns the bytes of `assets/sound/meow_a.ogg`. What `get`
    /// does not have stays silent. Synthesised effects are always there.
    pub fn load(mut get: impl FnMut(&str) -> Option<Vec<u8>>) -> Result<Bank, BadSound> {
        let mut clips = vec![];
        for e in crate::clips::CLIPS {
            if let Some(b) = get(e.name) {
                clips.push(Clip::new(e, &b)?);
            }
        }
        crate::made::add_to(&mut clips);
        Ok(Bank { clips })
    }

    pub fn of(&self, kind: Kind) -> impl Iterator<Item = (usize, &Clip)> {
        self.clips.iter().enumerate().filter(move |(_, c)| c.kind == kind)
    }
    pub fn has(&self, kind: Kind) -> bool {
        self.of(kind).next().is_some()
    }
}

impl Clip {
    fn new(e: &Entry, ogg: &[u8]) -> Result<Clip, BadSound> {
        let data = decode(ogg).map_err(|m| BadSound(e.name, m))?;
        Ok(Clip::from_samples(e, data))
    }

    pub(crate) fn made(name: &'static str, kind: Kind, shape: Shape, who: u8, mut data: Vec<f32>) -> Clip {
        data.resize(data.len() + PAD, 0.0);
        Clip { name, kind, shape, who, data, marks: vec![], period: 0.0 }
    }

    pub(crate) fn from_samples(e: &Entry, mut data: Vec<f32>) -> Clip {
        let marks = match e.shape {
            Shape::Voiced => marks(&data, range(e.kind)),
            Shape::Noise => even(0.0, data.len() as f32, 0.030 * RATE).collect(),
            _ => vec![],
        };
        let mut p: Vec<f32> = marks.iter().filter(|m| m.voiced).map(|m| m.period).collect();
        p.sort_by(f32::total_cmp);
        let period = p.get(p.len() / 2).copied().unwrap_or(0.0);
        data.resize(data.len() + PAD, 0.0);
        Clip { name: e.name, kind: e.kind, shape: e.shape, who: e.who, data, marks, period }
    }
}

fn decode(ogg: &[u8]) -> Result<Vec<f32>, String> {
    let mut r = lewton::inside_ogg::OggStreamReader::new(Cursor::new(ogg)).map_err(|e| e.to_string())?;
    if r.ident_hdr.audio_channels != 1 || r.ident_hdr.audio_sample_rate != RATE as u32 {
        return Err(format!("{} channels at {} Hz", r.ident_hdr.audio_channels, r.ident_hdr.audio_sample_rate));
    }
    let mut out = vec![];
    while let Some(p) = r.read_dec_packet_generic::<Vec<Vec<f32>>>().map_err(|e| e.to_string())? {
        out.extend_from_slice(&p[0]);
    }
    if out.is_empty() { Err("empty".into()) } else { Ok(out) }
}

/// Lowest and highest pitch to look for, in Hz.
fn range(k: Kind) -> (f32, f32) {
    match k {
        Kind::Whine => (250.0, 2400.0),
        Kind::Mew => (400.0, 2600.0),
        Kind::Yowl => (180.0, 1400.0),
        Kind::Chatter => (700.0, 2400.0),
        // One recorded cat goes down to 200 Hz.
        Kind::Meow => (170.0, 1500.0),
        _ => (250.0, 1500.0),
    }
}

fn even(from: f32, to: f32, step: f32) -> impl Iterator<Item = Mark> {
    let n = ((to - from) / step).max(0.0) as usize;
    (0..n).map(move |i| Mark { at: from + i as f32 * step, period: step, voiced: false })
}

/// Likeness of the wave at `a` and `b` over `n` samples, -1..1.
fn alike(x: &[f32], a: usize, b: usize, n: usize) -> f32 {
    if a.max(b) + n > x.len() {
        return 0.0;
    }
    let (mut ab, mut aa, mut bb) = (0.0f32, 1e-7f32, 1e-7f32);
    for (p, q) in x[a..a + n].iter().zip(&x[b..b + n]) {
        ab += p * q;
        aa += p * p;
        bb += q * q;
    }
    ab / (aa * bb).sqrt()
}

/// Top of the parabola through three neighbours, as an offset -0.5..0.5.
fn top(a: f32, b: f32, c: f32) -> f32 {
    let d = a - 2.0 * b + c;
    if d < -1e-9 { (0.5 * (a - c) / d).clamp(-0.5, 0.5) } else { 0.0 }
}

const HOP: usize = 160; // 5 ms

/// Length of one wave every 5 ms; 0 where there is no melody. Several guesses
/// are kept for each moment and the smoothest path through them wins, which
/// avoids most jumps by an octave.
pub(crate) fn melody(x: &[f32], (lo, hi): (f32, f32)) -> Vec<f32> {
    const N: usize = 5;
    // Half the rate is plenty for finding the pitch.
    let h: Vec<f32> = x.chunks(2).map(|c| c.iter().sum::<f32>() * 0.5).collect();
    let (short, long) = ((RATE / 2.0 / hi) as usize, (RATE / 2.0 / lo) as usize + 1);
    let win = long * 2;
    let loud = x.iter().fold(0.0f32, |a, v| a.max(v.abs()));
    let frames = x.len() / HOP;
    // For every moment: wave length and cost of each guess. Guess 0 is "none".
    let mut cand = vec![[(0.0f32, 0.55f32); N]; frames];
    let mut score = vec![0.0f32; long + 2];
    for (f, c) in cand.iter_mut().enumerate() {
        let mid = f * HOP / 2;
        let a = mid.saturating_sub((win + long) / 2);
        let peak = h[a..(a + win).min(h.len())].iter().fold(0.0f32, |a, v| a.max(v.abs()));
        for g in &mut c[1..] {
            *g = (0.0, 9.0);
        }
        if peak < loud * 0.02 {
            continue;
        }
        for (l, s) in score.iter_mut().enumerate().skip(short - 1) {
            *s = alike(&h, a, a + l, win);
        }
        for l in short..=long {
            let s = score[l];
            if s > 0.3 && s >= score[l - 1] && s > score[l + 1] {
                // Longer waves fit just as well when the true one repeats, so
                // they pay a little.
                let cost = 1.0 - s + 0.12 * l as f32 / long as f32;
                let worst = (1..N).max_by(|&i, &j| c[i].1.total_cmp(&c[j].1)).unwrap();
                if cost < c[worst].1 {
                    c[worst] = ((l as f32 + top(score[l - 1], s, score[l + 1])) * 2.0, cost);
                }
            }
        }
    }
    let step = |a: f32, b: f32| match (a > 0.0, b > 0.0) {
        (true, true) => (a / b).log2().abs() * 1.6,
        (false, false) => 0.0,
        _ => 0.25,
    };
    let mut from = vec![[0u8; N]; frames];
    let mut sum = cand.first().map_or([0.0; N], |c| c.map(|g| g.1));
    for f in 1..frames {
        let mut next = [0.0; N];
        for j in 0..N {
            let (mut best, mut by) = (f32::MAX, 0);
            for i in 0..N {
                let v = sum[i] + step(cand[f - 1][i].0, cand[f][j].0);
                if v < best {
                    (best, by) = (v, i);
                }
            }
            next[j] = best + cand[f][j].1;
            from[f][j] = by as u8;
        }
        sum = next;
    }
    let mut at = (0..N).min_by(|&i, &j| sum[i].total_cmp(&sum[j])).unwrap();
    let mut out = vec![0.0; frames];
    for f in (0..frames).rev() {
        out[f] = cand[f][at].0;
        at = from[f][at] as usize;
    }
    out
}

/// Puts one mark on every wave of a melodic recording, always at the same
/// point of the wave, and even marks where there is only noise.
fn marks(x: &[f32], range: (f32, f32)) -> Vec<Mark> {
    let m = melody(x, range);
    let per = |at: f32| m.get((at / HOP as f32) as usize).copied().unwrap_or(0.0);
    let mut out: Vec<Mark> = vec![];
    let mut at = 0.0f32;
    while (at as usize) < x.len() {
        let p = per(at);
        if p == 0.0 {
            out.push(Mark { at, period: 0.006 * RATE, voiced: false });
            at += 0.006 * RATE;
            continue;
        }
        // Slide by up to a sixth of a wave to where it matches the last one.
        let mut here = at;
        if let Some(l) = out.last().filter(|l| l.voiced) {
            let n = p as usize;
            let a = (l.at as usize).saturating_sub(n / 2);
            let frac = l.at - l.at.floor();
            let reach = (p / 6.0).ceil() as usize;
            let mid = (l.at + p).round() as usize - (l.at as usize - a);
            let s: Vec<f32> = (0..=2 * reach).map(|i| alike(x, a, (mid + i).saturating_sub(reach), n)).collect();
            let i = (0..s.len()).max_by(|&i, &j| s[i].total_cmp(&s[j])).unwrap();
            if i > 0 && i + 1 < s.len() {
                let gap = (mid + i) as f32 - reach as f32 + top(s[i - 1], s[i], s[i + 1]) - a as f32;
                here = l.at.floor() + frac + gap;
            }
        }
        out.push(Mark { at: here, period: p, voiced: true });
        at = here + p;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_follows_a_gliding_note() {
        // 400 to 800 Hz over a second with four harmonics and some noise.
        let mut r = crate::rng::Rng::new(3);
        let mut ph = 0.0f32;
        let x: Vec<f32> = (0..32_000)
            .map(|i| {
                ph += (400.0 + 400.0 * i as f32 / 32_000.0) / RATE;
                (1..5).map(|h| (std::f32::consts::TAU * ph * h as f32).sin() / h as f32).sum::<f32>() * 0.3
                    + r.bell() * 0.05
            })
            .collect();
        let m = marks(&x, (250.0, 1500.0));
        let v: Vec<_> = m.iter().filter(|m| m.voiced).collect();
        assert!(v.len() > 550 && v.len() < 620, "{}", v.len());
        for w in v.windows(2).skip(5) {
            let hz = 400.0 + 400.0 * w[0].at / 32_000.0;
            let got = RATE / (w[1].at - w[0].at);
            assert!(w[1].at > 31_000.0 || (got / hz - 1.0).abs() < 0.03, "{got} for {hz} at {}", w[0].at);
        }
    }

    #[test]
    fn noise_has_no_melody() {
        let mut r = crate::rng::Rng::new(9);
        let x: Vec<f32> = (0..16_000).map(|_| r.bell() * 0.4).collect();
        let m = melody(&x, (250.0, 1500.0));
        let found = m.iter().filter(|p| **p > 0.0).count();
        assert!(found * 10 < m.len(), "{found} of {}", m.len());
    }
}
