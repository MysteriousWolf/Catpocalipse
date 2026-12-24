//! Exports for measuring speed in WebAssembly:
//!
//!     cargo build -p catmusic --release --example wasm_bench --target wasm32-unknown-unknown
//!     node crates/catmusic/examples/wasm_bench.mjs target/wasm32-unknown-unknown/release/examples/wasm_bench.wasm

use catmusic::{Music, Quality, State, Style};

static mut MUSIC: Option<Music> = None;

#[unsafe(no_mangle)]
pub extern "C" fn start(style: u32, high: u32) {
    let style = [Style::Rock, Style::Synthwave, Style::Pop][style as usize % 3];
    let quality = if high == 1 { Quality::High } else { Quality::Low };
    let st = State { style, intensity: 0.9, ..State::default() };
    // One thread, one caller: nothing else touches this.
    unsafe { MUSIC = Some(Music::new(48_000.0, 3, quality, st).0) };
}

/// Plays `blocks` times 128 frames and returns the last sample.
#[unsafe(no_mangle)]
pub extern "C" fn play(blocks: u32) -> f32 {
    let mut buf = [0.0f32; 256];
    let slot = &raw mut MUSIC;
    let music = unsafe { (*slot).as_mut() }.expect("call start first");
    for _ in 0..blocks {
        music.fill(&mut buf);
    }
    buf[255]
}
