//! What the game tells the music, and the lock-free handle it uses.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Rock,
    Synthwave,
    Pop,
}

/// Short musical comments on what just happened. They start on the next beat,
/// in the current key and chord.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stinger {
    /// Picked something up, small win.
    Found,
    /// Mission done.
    Victory,
    /// Mission failed, fell in the bin.
    Fail,
    /// Someone has seen you.
    Spotted,
    /// A cat's comment on events: a synthesiser that says meow.
    Meow,
    /// Plays the current leitmotif.
    Leitmotif,
}

const STINGERS: [Stinger; 6] =
    [Stinger::Found, Stinger::Victory, Stinger::Fail, Stinger::Spotted, Stinger::Meow, Stinger::Leitmotif];

/// How a district colours the music. Districts are not fixed yet, so this is
/// a set of dials and not a list of names.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct District {
    /// Picks key and patterns, so that a district keeps its own sound.
    pub id: u8,
    /// 0 dull and warm .. 1 bright.
    pub bright: f32,
    /// 0 clean .. 1 dirty (more distortion).
    pub grit: f32,
    /// 0 dry alley .. 1 huge and echoing.
    pub space: f32,
}

impl District {
    pub const PLAIN: District = District { id: 0, bright: 0.5, grit: 0.5, space: 0.4 };
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    pub style: Style,
    /// 0 calm .. 1 everything at once.
    pub intensity: f32,
    /// -1 sad or dark .. 1 happy.
    pub mood: f32,
    /// 0 safe .. 1 being chased by a dog.
    pub danger: f32,
    pub district: District,
    /// 0 noon .. 1 midnight.
    pub night: f32,
    /// Whose tune the song is built on. 0 means nobody's.
    pub leitmotif: u32,
    pub volume: f32,
}

impl Default for State {
    fn default() -> Self {
        State {
            style: Style::Synthwave,
            intensity: 0.5,
            mood: 0.2,
            danger: 0.0,
            district: District::PLAIN,
            night: 0.3,
            leitmotif: 0,
            volume: 1.0,
        }
    }
}

/// Every value sits in its own atomic. The audio side may see one change a
/// block earlier than another, which is harmless: it only acts on them at the
/// next bar anyway.
#[derive(Default)]
pub(crate) struct Shared {
    style: AtomicU32,
    intensity: AtomicU32,
    mood: AtomicU32,
    danger: AtomicU32,
    district: AtomicU32,
    night: AtomicU32,
    leitmotif: AtomicU32,
    volume: AtomicU32,
    duck: AtomicU32,
    /// One bit per stinger, taken by the audio side.
    stingers: AtomicU32,
}

fn unit(x: f32, lo: f32, hi: f32, or: f32) -> f32 {
    if x.is_finite() { x.clamp(lo, hi) } else { or }
}

/// The game's handle. Cheap to clone, never blocks, usable from any thread.
#[derive(Clone)]
pub struct Control(pub(crate) Arc<Shared>);

impl Control {
    pub(crate) fn new(s: State) -> Control {
        let c = Control(Arc::new(Shared::default()));
        c.set(s);
        c
    }

    /// Sends everything at once. Values out of range are pulled into it.
    pub fn set(&self, s: State) {
        self.style(s.style);
        self.intensity(s.intensity);
        self.mood(s.mood);
        self.danger(s.danger);
        self.district(s.district);
        self.night(s.night);
        self.leitmotif(s.leitmotif);
        self.volume(s.volume);
    }

    pub fn style(&self, s: Style) {
        self.0.style.store(s as u32, Relaxed);
    }
    pub fn intensity(&self, x: f32) {
        self.0.intensity.store(unit(x, 0.0, 1.0, 0.5).to_bits(), Relaxed);
    }
    pub fn mood(&self, x: f32) {
        self.0.mood.store(unit(x, -1.0, 1.0, 0.0).to_bits(), Relaxed);
    }
    pub fn danger(&self, x: f32) {
        self.0.danger.store(unit(x, 0.0, 1.0, 0.0).to_bits(), Relaxed);
    }
    pub fn night(&self, x: f32) {
        self.0.night.store(unit(x, 0.0, 1.0, 0.0).to_bits(), Relaxed);
    }
    pub fn volume(&self, x: f32) {
        self.0.volume.store(unit(x, 0.0, 1.0, 1.0).to_bits(), Relaxed);
    }
    /// Steps back for something the player must hear, such as an animal's call:
    /// 0 not at all, 1 by 7 dB. Quick to go down, slow to come back. Not part of
    /// [`State`], because it comes from the sound mixer and not from the game.
    pub fn duck(&self, x: f32) {
        self.0.duck.store(unit(x, 0.0, 1.0, 0.0).to_bits(), Relaxed);
    }
    pub(crate) fn ducked(&self) -> f32 {
        f32::from_bits(self.0.duck.load(Relaxed))
    }
    pub fn leitmotif(&self, id: u32) {
        self.0.leitmotif.store(id, Relaxed);
    }
    pub fn district(&self, d: District) {
        let q = |x: f32| (unit(x, 0.0, 1.0, 0.5) * 255.0) as u32;
        let packed = (d.id as u32) << 24 | q(d.bright) << 16 | q(d.grit) << 8 | q(d.space);
        self.0.district.store(packed, Relaxed);
    }
    pub fn stinger(&self, s: Stinger) {
        self.0.stingers.fetch_or(1 << s as u32, Relaxed);
    }

    /// What the music will read next.
    pub fn state(&self) -> State {
        let s = &self.0;
        let f = |a: &AtomicU32| f32::from_bits(a.load(Relaxed));
        let d = s.district.load(Relaxed);
        let q = |shift: u32| (d >> shift & 255) as f32 / 255.0;
        State {
            style: match s.style.load(Relaxed) {
                0 => Style::Rock,
                1 => Style::Synthwave,
                _ => Style::Pop,
            },
            intensity: f(&s.intensity),
            mood: f(&s.mood),
            danger: f(&s.danger),
            district: District { id: (d >> 24) as u8, bright: q(16), grit: q(8), space: q(0) },
            night: f(&s.night),
            leitmotif: s.leitmotif.load(Relaxed),
            volume: f(&s.volume),
        }
    }

    /// Takes one waiting stinger, if any.
    pub(crate) fn take_stinger(&self) -> Option<Stinger> {
        let bits = self.0.stingers.load(Relaxed);
        if bits == 0 {
            return None;
        }
        let i = bits.trailing_zeros();
        self.0.stingers.fetch_and(!(1 << i), Relaxed);
        STINGERS.get(i as usize).copied()
    }
}
