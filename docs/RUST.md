# Rust rewrite: how it fits together

Engine: Bevy 0.20 (wgpu). Targets: browser (WebAssembly + WebGPU) and native Linux and macOS from the same code.
The TypeScript game in `src/`, `server/` and `tools/` stays until the Rust one replaces it. Read it as the reference for behaviour; do not extend it.

| Crate | Owns | May depend on |
|---|---|---|
| `catbody` | Skeleton, muscle table, body baker (signed distance fields to skinned mesh), procedural animator. No engine types, only `glam` | nothing |
| `catsim` | The rules: movement, collision, town, AI, clans, missions, saves. Deterministic 60 Hz step, runs on a server | nothing |
| `catfur` | Bevy plugin: draws a cat from `catbody` output. Skin, muscles, GPU guide hairs, fur shading, eyes | `catbody`, `harness` |
| `catworld` | Bevy plugin: terrain, buildings, trees, grass, sky, weather, water, materials | `catsim` (town layout only), `harness` |
| `harness` | Starts any binary or example in a window, a canvas, or as a headless picture | nothing |
| `game` | Puts it together: input, camera, HUD, audio, network | all |

## Rules

- `catbody` and `catsim` never import Bevy. That keeps the server small and the tests fast.
- Coordinates: metres, Y up, a cat faces +Z in its own space, +X is its left. Colours in shaders are linear.
- Everything must work in browser WebGPU: no geometry, tessellation or mesh shaders, no 64-bit types, no more than 8 storage buffers per shader stage, no blocking or threads in web code.
- Heavy effects sit behind a quality level (0 phone, 1 laptop, 2 desktop).
- Textures: CC0 only, with the source and licence recorded in `assets/CREDITS.md`. One texel density (512 px per metre near the camera). Shared dirt, moss, wear and wetness layers so that surfaces belong together.
- Realistic, never uncanny. Gritty but no gore.
- Say in the docs what is measured, what is estimated and what is not tested.

## Checking work

Look at pictures of what you made. A crate with visuals has `examples/` built on `harness`:

    cargo run -p catfur --example cat -- --shot /tmp/cat.png --size 960x540 --t 1.5 --cam 0.9,0.35,0.6

Rendering here is software Vulkan (llvmpipe): slow, and no guide to real frame rates.

This machine has 4 cores and one shared `target/` folder. Build only your own crate (`-p`), and never run `cargo clean`.

The browser build is checked with `node tools/webshot.mjs <folder> out.png`. Known gaps there: Bevy turns off its SSAO and environment map generation.

`crates/catmusic` composes and plays the music live. It has no dependencies and never allocates while playing. See [MUSIC.md](MUSIC.md).
