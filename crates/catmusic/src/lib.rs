//! Live music for the game: composed by rules, played by a synthesiser, no
//! recordings. See `docs/MUSIC.md`.
//!
//! ```
//! use catmusic::{Music, Quality, State, Stinger, Style};
//!
//! let start = State { style: Style::Rock, intensity: 0.4, ..State::default() };
//! let (mut music, control) = Music::new(48_000.0, 7, Quality::Low, start);
//!
//! // Audio callback: interleaved stereo, any length.
//! let mut buffer = [0.0f32; 1024];
//! music.fill(&mut buffer);
//!
//! // Game loop, any thread, whenever something changes.
//! control.intensity(0.9);
//! control.stinger(Stinger::Victory);
//! ```

mod compose;
mod dsp;
mod engine;
mod fx;
pub mod measure;
mod motif;
mod rng;
mod state;
mod voices;

pub mod theory;

pub use compose::{Bar, Composer, Event, Events, GLIDE, Inst, LAYERS, Layer, MEOW, MUTE, Section};
pub use engine::{LOOKAHEAD_MS, Quality};
pub use motif::{Motif, Step};
pub use state::{Control, District, State, Stinger, Style};

/// The band. Lives on the audio side.
pub struct Music(Box<engine::Engine>);

impl Music {
    /// Builds tables and cymbals (tens of milliseconds), so call it while
    /// loading. `sample_rate` is 44 100 or 48 000. The same seed and the same
    /// control changes at the same moments give the same music.
    pub fn new(sample_rate: f32, seed: u64, quality: Quality, start: State) -> (Music, Control) {
        assert!((22_050.0..=48_000.0).contains(&sample_rate), "sample rate {sample_rate} is not supported");
        let control = Control::new(start);
        (Music(Box::new(engine::Engine::new(sample_rate, seed, quality, control.clone()))), control)
    }

    /// Writes interleaved stereo. Never allocates, locks or blocks. An odd
    /// last sample is left as it was.
    pub fn fill(&mut self, out: &mut [f32]) {
        self.0.fill(out);
    }

    /// Gives a clan or character a hand-written leitmotif; up to 32 of them,
    /// before the music is handed to the audio side. Ids without one get a
    /// tune made up from the id. Returns false if it was not taken.
    pub fn teach(&mut self, id: u32, tune: Motif) -> bool {
        self.0.teach(id, tune)
    }

    /// Plays only these layers. For checking the mix; notes that already
    /// sound ring out.
    pub fn solo(&mut self, layers: &[Layer]) {
        self.0.solo = layers.iter().fold(0, |m, &l| m | 1 << l as u32);
    }

    /// The bar being played: key, chords, section. For lights and debugging.
    pub fn bar(&self) -> &Bar {
        self.0.bar()
    }
}

#[cfg(test)]
mod tests;
