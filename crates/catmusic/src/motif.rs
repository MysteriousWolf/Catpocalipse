//! Two-bar tunes that songs are built from and that characters and clans own.

use crate::rng::Rng;

pub const MAX_NOTES: usize = 16;

/// One note of a motif: where it starts and how long it lasts, in sixteenths,
/// and how many scale steps it lies above the motif's anchor note.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Step {
    pub at: u8,
    pub len: u8,
    pub step: i8,
}

/// A two-bar tune in scale steps. It has no key or chords of its own, so it
/// can be quoted in any song and still be in tune and recognisable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Motif {
    pub notes: [Step; MAX_NOTES],
    pub len: usize,
}

impl Motif {
    /// From `(start, length, step)` in sixteenths over two bars. Extra notes
    /// past 16 and notes outside the two bars are dropped.
    pub fn from_steps(steps: &[(u8, u8, i8)]) -> Motif {
        let mut m = Motif { notes: [Step::default(); MAX_NOTES], len: 0 };
        for &(at, len, step) in steps {
            if m.len < MAX_NOTES && at < 32 && len > 0 {
                m.notes[m.len] = Step { at, len: len.min(32 - at), step: step.clamp(-14, 14) };
                m.len += 1;
            }
        }
        m.notes[..m.len].sort_unstable_by_key(|n| n.at);
        m
    }

    pub fn steps(&self) -> &[Step] {
        &self.notes[..self.len]
    }

    /// A new tune by rule: repeated rhythm cells, mostly steps, at most a few
    /// leaps, each answered by a step back, and an overall arch.
    pub fn compose(rng: &mut Rng, density: f32) -> Motif {
        // Rhythm cells of half a bar. The second bar repeats the first bar's
        // opening cell, which is what makes a rhythm stick.
        const SPARSE: [&[u8]; 6] = [&[4, 4], &[6, 2], &[3, 5], &[8], &[3, 3, 2], &[2, 6]];
        const BUSY: [&[u8]; 6] = [&[3, 3, 2], &[2, 2, 4], &[2, 2, 2, 2], &[4, 2, 2], &[3, 1, 4], &[1, 1, 2, 4]];
        let cell = |rng: &mut Rng| if rng.chance(density) { rng.pick(&BUSY) } else { rng.pick(&SPARSE) };
        let first = cell(rng);
        let second = cell(rng);
        let last: &[u8] = if rng.chance(0.6) { &[8] } else { &[4, 4] };
        let mut cells = [first, second, first, last];
        // Two or three notes are a doorbell, not a tune.
        if cells.iter().map(|c| c.len()).sum::<usize>() < 7 {
            cells[1] = &[3, 3, 2];
            cells[3] = &[2, 2, 4];
        }

        let mut m = Motif { notes: [Step::default(); MAX_NOTES], len: 0 };
        let mut at = 0u8;
        let mut pos = 0i32;
        let mut owe = 0i32; // step owed after a leap
        for (c, cell) in cells.iter().enumerate() {
            for (i, &len) in cell.iter().enumerate() {
                // Leave a breath here and there, never on the first note.
                let rest = m.len > 0 && i > 0 && c != 3 && rng.chance(0.12);
                if m.len < MAX_NOTES && !rest {
                    m.notes[m.len] = Step { at, len, step: pos as i8 };
                    m.len += 1;
                    let up = if at < 14 { 0.62 } else { 0.34 };
                    let dir = if rng.chance(up) { 1 } else { -1 };
                    let size = [0, 1, 2, 3, 4][rng.weighted(&[13, 52, 22, 9, 4])];
                    let mv = if owe != 0 { owe } else { dir * size };
                    owe = if mv.abs() >= 3 { -mv.signum() } else { 0 };
                    pos = (pos + mv).clamp(-3, 6);
                }
                at += len;
            }
        }
        m
    }

    /// The tune that belongs to an id (a clan, a character). Always the same
    /// for the same id, whatever the song's seed.
    pub fn for_id(id: u32) -> Motif {
        let mut rng = Rng::new(0xCA7_0000_0000 ^ id as u64);
        Motif::compose(&mut rng, 0.65)
    }
}
