//! Exports for measuring speed in WebAssembly:
//!
//!     cargo build -p catsound --release --example wasm_bench --target wasm32-unknown-unknown
//!     node crates/catsound/examples/wasm_bench.mjs target/wasm32-unknown-unknown/release/examples/wasm_bench.wasm

use catsound::{Bank, Bed, Engine, Mood, Sounds, Species, Spot, Voice};

static mut ALL: Option<(Engine, Sounds)> = None;

/// Decodes and measures every recording. Returns how many there are.
#[unsafe(no_mangle)]
pub extern "C" fn start() -> u32 {
    let (e, s) = catsound::new(48_000.0, Bank::builtin().into(), 1);
    let n = s.bank().clips.len();
    // One thread, one caller: nothing else touches this.
    unsafe { ALL = Some((e, s)) };
    n as u32
}

/// A busy street: `cats` animals talking, three purring, rain and wind.
#[unsafe(no_mangle)]
pub extern "C" fn play(blocks: u32, cats: u32) -> f32 {
    let mut buf = [0.0f32; 256];
    let slot = &raw mut ALL;
    let (e, s) = unsafe { (*slot).as_mut() }.expect("call start first");
    for i in 0..blocks {
        if i % 200 == 0 {
            for id in 0..cats {
                let v = Voice::new(Species::Cat, id, 1.0, 1.0);
                let spot = Spot { at: [id as f32 - 3.0, 0.2, 2.0], wall: 0.0 };
                s.say(id, &v, Mood::ALL[(id as usize + i as usize / 200) % 6], 0.8, spot);
                if id < 3 {
                    s.purr(id, &v, 0.8, spot);
                }
            }
            s.bed(Bed::Rain, 0.7);
            s.bed(Bed::Wind, 0.7);
        }
        e.fill(&mut buf);
    }
    buf[255]
}
