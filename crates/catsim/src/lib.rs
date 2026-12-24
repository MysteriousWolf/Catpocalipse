//! The rules of the game. No engine, no input devices, no sockets: a browser tab or a server can own it.
//!
//! Everything advances in fixed 60 Hz steps and gives bit-identical results on native and WebAssembly.
//! To keep that true: use [`math`] for trigonometry, never iterate a hash map, and draw every random
//! number from the world's own [`math::Rng`].

pub mod ability;
pub mod cat;
pub mod collision;
pub mod deeds;
pub mod design;
pub mod math;
pub mod mind;
pub mod missions;
pub mod movement;
pub mod names;
pub mod protocol;
pub mod room;
pub mod scent;
pub mod species;
pub mod town;
pub mod view;
pub mod world;

pub use movement::TICK;
pub use world::World;
