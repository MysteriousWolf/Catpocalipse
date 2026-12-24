//! Plays a scripted game and returns a fingerprint of the final state.
//! `tests/wasm.sh` compares the fingerprint of a WebAssembly build with a native one.

#[path = "../tests/common/script.rs"]
mod script;

#[unsafe(no_mangle)]
pub extern "C" fn state_hash(seed: u32, ticks: u32) -> u64 {
    script::play(seed, ticks).state_hash()
}
