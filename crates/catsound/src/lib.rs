//! Animal and world sounds for Catpocalipse: real recordings, bent while they
//! play, so that every animal has its own voice, no two calls are the same and
//! the mood can be heard.
//!
//! Some kinds of call were not found under a usable licence. Then the nearest
//! real recording is bent towards it, see `stand_in` in `mood.rs`; no call
//! of a cat or dog is made up from scratch. `tools/wanted.txt` lists what is still to be fetched.
//! A kind with no recording and no stand-in stays silent.
//!
//! What happens rather than speaks (blows, breaking pots, horns, wings, mice:
//! [`Effect`]) is synthesised in `made.rs`, and so are wind and waves until a
//! recording of them is in the bank.
//!
//! The game keeps [`Sounds`], the audio callback keeps [`Engine`]. They talk
//! through a queue that never blocks.
//!
//! ```
//! # #[cfg(feature = "embed")] {
//! use catsound::{Bank, Mood, Species, Spot, Voice};
//! let (mut engine, mut sounds) = catsound::new(48_000.0, Bank::builtin().into(), 1);
//! let jinx = Voice::new(Species::Cat, 1, 1.0, 1.0);
//! let said = sounds.say(1, &jinx, Mood::Friendly, 0.7, Spot { at: [0.5, 0.2, 1.0], wall: 0.0 });
//! println!("{:.1} s for the subtitle", said.seconds);
//! let mut out = [0.0f32; 512];
//! engine.fill(&mut out);
//! # }
//! ```

mod bank;
mod clips;
mod engine;
mod made;
mod mood;
mod queue;
mod rng;
mod space;
mod voice;
#[cfg(test)]
mod tests;

pub use bank::{BadSound, Bank, Clip, Kind, RATE, Shape};
pub use engine::{Bed, Engine};
pub use made::Effect;
pub use mood::{Call, Mood, Plan};
pub use queue::{Duck, Spot};
pub use voice::{Species, Voice};

use mood::Memory;
use queue::Message;
use rng::Rng;
use std::sync::Arc;

/// What a paw lands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    Hard,
    Gravel,
    Grass,
}

/// A broken number must never reach the filters, where it would stay.
fn number(x: f32, or: f32) -> f32 {
    if x.is_finite() { x.clamp(-1e6, 1e6) } else { or }
}
fn clean(s: Spot) -> Spot {
    Spot { at: s.at.map(|v| number(v, 0.0)), wall: number(s.wall, 0.0).clamp(0.0, 1.0) }
}
fn unit(x: f32, or: f32) -> f32 {
    number(x, or).clamp(0.0, 1.0)
}

/// Steps and other sounds that no animal can take back.
const NOBODY: u32 = u32::MAX;

/// Makes both halves. `seed` only decides the order of chance.
pub fn new(sample_rate: f32, bank: Arc<Bank>, seed: u64) -> (Engine, Sounds) {
    let (w, r) = queue::ring();
    let engine = Engine::new(sample_rate, bank.clone(), r, seed);
    (engine, Sounds { bank, ring: w, rng: Rng::new(seed), seen: [(0, 0, Memory::default()); 32], clock: 0 })
}

/// The game's side.
pub struct Sounds {
    bank: Arc<Bank>,
    ring: queue::Writer,
    rng: Rng,
    /// Animals that spoke lately: number, when, what.
    seen: [(u32, u32, Memory); 32],
    clock: u32,
}

impl Sounds {
    /// An animal says something. `who` is its number in the game: it is used to
    /// move or silence it later. What it was still saying is cut short.
    /// `much` is how strongly it feels, 0..1. Returns what will be heard and for
    /// how long, for subtitles and the mouth.
    pub fn say(&mut self, who: u32, voice: &Voice, mood: Mood, much: f32, spot: Spot) -> Plan {
        let spot = clean(spot);
        self.clock += 1;
        let i = match self.seen.iter().position(|s| s.0 == who && s.1 > 0) {
            Some(i) => i,
            None => (0..32).min_by_key(|&i| self.seen[i].1).unwrap_or(0),
        };
        let mut memory = if self.seen[i].0 == who { self.seen[i].2 } else { Memory::default() };
        let plan = mood::plan(&self.bank, voice, mood, much, &mut self.rng, &mut memory);
        self.seen[i] = (who, self.clock, memory);
        self.ring.send(Message::Hush { from: who });
        if matches!(mood, Mood::Angry | Mood::Afraid) {
            self.purr(who, voice, 0.0, spot);
        }
        for (_, call) in plan.calls() {
            self.ring.send(Message::Call { from: who, spot, call });
        }
        plan
    }

    /// Starts, deepens or ends a purr. 0 ends it, 1 is as deep as it goes.
    /// Call it again whenever the level changes; it glides.
    pub fn purr(&mut self, who: u32, voice: &Voice, level: f32, spot: Spot) {
        let n = self.bank.of(Kind::Purr).count();
        if n == 0 {
            return;
        }
        // Always the same recording for the same cat: purrs are what tells cats apart.
        let nth = Rng::new(voice.id as u64 ^ 0x9077).next() as usize % n;
        let clip = self.bank.of(Kind::Purr).nth(nth).map_or(0, |(i, _)| i) as u16;
        let level = unit(level, 0.0);
        self.ring.send(Message::Purr { from: who, spot: clean(spot), clip, level, speed: voice.purr, tone: voice.tone });
    }

    /// The animal moved, or something came between it and the player.
    pub fn place(&mut self, who: u32, spot: Spot) {
        self.ring.send(Message::Move { from: who, spot: clean(spot) });
    }

    /// Cuts short what the animal is saying. A purr goes on.
    pub fn hush(&mut self, who: u32) {
        self.ring.send(Message::Hush { from: who });
    }

    /// Where the player's ears are. `look` is a direction on the ground (x, z);
    /// `inside` is 0 in the open and 1 in a room.
    pub fn listen(&mut self, at: [f32; 3], look: [f32; 2], inside: f32) {
        let look = look.map(|v| number(v, 0.0));
        let n = (look[0] * look[0] + look[1] * look[1]).sqrt();
        let look = if n > 1e-6 { [look[0] / n, look[1] / n] } else { [0.0, 1.0] };
        self.ring.send(Message::Listen { at: at.map(|v| number(v, 0.0)), look, inside: unit(inside, 0.0) });
    }

    /// One paw touches the ground. `press` is 0 for sneaking and 1 for landing
    /// after a jump; `size` as in [`Voice::new`].
    pub fn step(&mut self, ground: Ground, press: f32, size: f32, spot: Spot) {
        let kind = match ground {
            Ground::Hard => Kind::StepHard,
            Ground::Gravel => Kind::StepGravel,
            Ground::Grass => Kind::StepGrass,
        };
        let press = unit(press, 0.5);
        let size = number(size, 1.0);
        let high = (1.35 - 0.3 * press) / size.clamp(0.3, 3.0).powf(0.3);
        // Paws are soft: dull and quiet unless the cat lands hard.
        let (gain, tone) = (0.10 + 0.5 * press * press, -9.0 + 7.0 * press);
        if kind == Kind::StepGrass && !self.bank.has(kind) {
            // No recording of grass yet: gravel, much quieter and duller.
            return self.once(Kind::StepGravel, gain * 0.5, high * 0.9, tone - 8.0, spot);
        }
        self.once(kind, gain, high, tone, spot);
    }

    /// Something happens. `much` is how hard, 0..1; `size` is that of the animal
    /// or thing, 1 for a normal one, bigger is deeper.
    pub fn effect(&mut self, effect: Effect, much: f32, size: f32, spot: Spot) {
        let much = unit(much, 0.5);
        let high = number(size, 1.0).clamp(0.3, 3.0).powf(-0.35) * (0.94 + 0.12 * much);
        let gain = effect.level().0 * (0.3 + 0.7 * much);
        self.pick(Kind::Made, Some(effect as u8), gain, high, -7.0 + 8.0 * much, spot);
    }

    /// Four paws come down after a jump, at `speed` metres per second.
    pub fn land(&mut self, ground: Ground, speed: f32, size: f32, spot: Spot) {
        let hard = unit(number(speed, 2.0) / 9.0, 0.3);
        self.step(ground, 0.35 + 0.65 * hard, size, spot);
        self.effect(Effect::Thud, hard, size, spot);
    }

    /// A clap of thunder, `far` metres away. Start it that much later than the
    /// flash: sound needs 3 seconds for a kilometre.
    pub fn thunder(&mut self, far: f32) {
        let f = unit(far / 3000.0, 1.0);
        self.once(Kind::Thunder, 1.0 - 0.75 * f, 1.0 - 0.2 * f, -12.0 * f, Spot { at: [0.0, 1.0, 0.0], wall: 0.0 });
    }

    fn once(&mut self, kind: Kind, gain: f32, pitch: f32, tone: f32, spot: Spot) {
        self.pick(kind, None, gain, pitch, tone, spot);
    }

    /// Plays any one of the recordings of a kind, or only those numbered `who`.
    fn pick(&mut self, kind: Kind, who: Option<u8>, gain: f32, pitch: f32, tone: f32, spot: Spot) {
        let fits = |c: &(usize, &Clip)| who.is_none_or(|w| c.1.who == w);
        let n = self.bank.of(kind).filter(fits).count();
        if n == 0 {
            return;
        }
        let nth = self.rng.next() as usize % n;
        let Some((clip, _)) = self.bank.of(kind).filter(fits).nth(nth) else { return };
        let r = &mut self.rng;
        let call = Call {
            clip: clip as u16,
            wait: 0.0,
            gain: gain * r.between(0.75, 1.15),
            pitch: [pitch * r.between(0.9, 1.12); 3],
            body: 1.0,
            stretch: 1.0,
            lilt: 1.0,
            rough: 0.0,
            tone: tone + r.bell() * 1.5,
            tremble: 0.0,
            roll: 0.0,
            part: [0.0, 1.0],
            weight: 0.0,
        };
        self.ring.send(Message::Call { from: NOBODY, spot: clean(spot), call });
    }

    /// Weather around the player, 0..1. Glides.
    pub fn bed(&mut self, bed: Bed, level: f32) {
        let level = unit(level, 0.0);
        self.ring.send(Message::Bed { bed: bed as u32, level });
    }

    /// How far the music should step back, to be read once per audio callback:
    /// `music_control.duck(duck.get())`.
    pub fn duck(&self) -> Duck {
        self.ring.duck()
    }

    pub fn bank(&self) -> &Bank {
        &self.bank
    }
}
