//! Scales, chords, how likely one chord is to follow another, and voice leading.

use crate::rng::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Ionian,
    Mixolydian,
    Dorian,
    Aeolian,
    Phrygian,
}

impl Mode {
    pub fn scale(self) -> [i32; 7] {
        match self {
            Mode::Ionian => [0, 2, 4, 5, 7, 9, 11],
            Mode::Mixolydian => [0, 2, 4, 5, 7, 9, 10],
            Mode::Dorian => [0, 2, 3, 5, 7, 9, 10],
            Mode::Aeolian => [0, 2, 3, 5, 7, 8, 10],
            Mode::Phrygian => [0, 1, 3, 5, 7, 8, 10],
        }
    }

    pub fn is_minor(self) -> bool {
        self.scale()[2] == 3
    }

    /// Bit mask of pitch classes relative to the tonic.
    pub fn mask(self) -> u16 {
        self.scale().iter().fold(0, |m, s| m | 1 << s)
    }

    /// The five notes that never sound wrong over the mode's common chords.
    pub fn pentatonic(self) -> u16 {
        let notes: [i32; 5] = if self.is_minor() { [0, 3, 5, 7, 10] } else { [0, 2, 4, 7, 9] };
        notes.iter().fold(0, |m, s| m | 1 << s)
    }
}

/// Chords outside the seven of the scale that rock and pop borrow all the time.
pub const FLAT_SEVEN: u8 = 7; // bVII in a major key
pub const MAJOR_FIVE: u8 = 8; // V major in a minor key
pub const MINOR_FOUR: u8 = 9; // iv in a major key

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colour {
    Triad,
    Seventh,
    Add9,
    Sus2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    /// Degree 0..=6, or one of the borrowed codes above.
    pub degree: u8,
    /// Semitones above the tonic, 0..=11.
    pub root: i32,
    /// Semitones above the root. `n` of them count.
    pub tones: [i32; 4],
    pub n: usize,
}

impl Chord {
    pub fn new(mode: Mode, degree: u8, colour: Colour) -> Chord {
        match degree {
            FLAT_SEVEN => return Chord { degree, root: 10, tones: [0, 4, 7, 12], n: 3 },
            MAJOR_FIVE => return Chord { degree, root: 7, tones: [0, 4, 7, 10], n: 4 },
            MINOR_FOUR => return Chord { degree, root: 5, tones: [0, 3, 7, 12], n: 3 },
            _ => {}
        }
        let s = mode.scale();
        let at = |i: usize| s[i % 7] + 12 * (i / 7) as i32;
        let d = degree as usize;
        let root = s[d];
        let rel = |i: usize| at(d + i) - root;
        let (tones, n) = match colour {
            Colour::Triad => ([0, rel(2), rel(4), 12], 3),
            Colour::Seventh => ([0, rel(2), rel(4), rel(6)], 4),
            Colour::Add9 => ([0, rel(2), rel(4), rel(1)], 4),
            Colour::Sus2 => ([0, rel(1), rel(4), 12], 3),
        };
        Chord { degree, root, tones, n }
    }

    pub fn borrowed(&self) -> bool {
        self.degree > 6
    }

    /// Pitch classes relative to the tonic.
    pub fn mask(&self) -> u16 {
        self.tones[..self.n].iter().fold(0, |m, t| m | 1 << ((self.root + t).rem_euclid(12)))
    }
}

/// How often each degree follows another (row = from). Set by hand to respect
/// what corpus studies of rock and chart music agree on: IV is the commonest
/// neighbour of I on both sides, and bVII is a normal chord. See docs/MUSIC.md.
pub const FOLLOW: [[u16; 7]; 7] = [
    // I  II III  IV   V  VI VII
    [6, 7, 5, 32, 20, 15, 15],
    [15, 2, 5, 22, 36, 8, 12],
    [10, 5, 2, 30, 8, 30, 15],
    [42, 6, 3, 4, 24, 10, 11],
    [31, 4, 4, 26, 4, 24, 7],
    [13, 8, 6, 34, 18, 3, 18],
    [36, 3, 8, 28, 5, 17, 3],
];

fn plain(d: u8) -> usize {
    match d {
        FLAT_SEVEN => 6,
        MAJOR_FIVE => 4,
        MINOR_FOUR => 3,
        d => d as usize,
    }
}

/// Mean surprise in bits of a looped progression under `FOLLOW`.
pub fn surprise(p: &[u8; 4]) -> f32 {
    let mut sum = 0.0;
    for i in 0..4 {
        let row = &FOLLOW[plain(p[i])];
        let total: u16 = row.iter().sum();
        sum -= (row[plain(p[(i + 1) % 4])] as f32 / total as f32).log2();
    }
    sum / 4.0
}

/// Degrees whose triad is diminished in this mode; not used as chords.
pub fn usable(mode: Mode, degree: u8) -> bool {
    degree > 6 || Chord::new(mode, degree, Colour::Triad).tones[2] == 7
}

/// A four-chord loop walked from the follow table, starting on the tonic.
pub fn walk(mode: Mode, rng: &mut Rng) -> [u8; 4] {
    let mut p = [0u8; 4];
    for i in 1..4 {
        let mut w = FOLLOW[p[i - 1] as usize];
        for (d, w) in w.iter_mut().enumerate() {
            if !usable(mode, d as u8) {
                *w = 0;
            }
        }
        p[i] = rng.weighted(&w) as u8;
    }
    p
}

pub const VOICES: usize = 4;

/// Four-note voicing of a chord that moves the voices as little as possible
/// from the previous one, inside `lo..=hi`.
pub fn voice_lead(prev: &[i32; VOICES], tonic: i32, chord: &Chord, lo: i32, hi: i32) -> [i32; VOICES] {
    let mut best = *prev;
    let mut best_cost = i32::MAX;
    // Pitch classes in rising order from the root; a triad doubles its root.
    let mut pcs = [0; VOICES];
    for (i, pc) in pcs.iter_mut().enumerate() {
        let t = if i < chord.n { chord.tones[i] } else { 12 };
        *pc = (tonic + chord.root + t).rem_euclid(12);
    }
    pcs.sort_unstable();
    for start in 0..VOICES {
        for bottom in lo..=(lo + 11) {
            if bottom.rem_euclid(12) != pcs[start] {
                continue;
            }
            for shift in 0..2 {
                for open in 0..2 {
                    let mut v = [bottom + 12 * shift; VOICES];
                    for k in 1..VOICES {
                        let pc = pcs[(start + k) % VOICES];
                        let mut up = (pc - v[k - 1]).rem_euclid(12);
                        if up == 0 {
                            up = 12;
                        }
                        v[k] = v[k - 1] + up;
                    }
                    if open == 1 {
                        // Raise the second voice an octave: wider, clearer.
                        v[1] += 12;
                        v.sort_unstable();
                    }
                    if v[VOICES - 1] > hi {
                        continue;
                    }
                    let mut cost = 0;
                    for k in 0..VOICES {
                        let d = (v[k] - prev[k]).abs();
                        cost += d * 4 + if d > 5 { d * 4 } else { 0 };
                    }
                    // Mud guard: small intervals low down sound unclear.
                    for k in 1..VOICES {
                        if v[k] < 55 && v[k] - v[k - 1] < 4 {
                            cost += 12;
                        }
                    }
                    cost += (v.iter().sum::<i32>() / 4 - (lo + hi) / 2).abs();
                    if cost < best_cost {
                        best_cost = cost;
                        best = v;
                    }
                }
            }
        }
    }
    best
}

/// Nearest pitch whose class is in `mask` (relative to `tonic`). Ties go in
/// the direction of `lean`.
pub fn snap(pitch: i32, tonic: i32, mask: u16, lean: i32) -> i32 {
    let ok = |p: i32| mask >> (p - tonic).rem_euclid(12) & 1 == 1;
    for d in 0..12 {
        let s = if lean >= 0 { d } else { -d };
        if ok(pitch + s) {
            return pitch + s;
        }
        if ok(pitch - s) {
            return pitch - s;
        }
    }
    pitch
}
