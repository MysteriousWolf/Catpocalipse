# Catpocalipse

An open-world crime game about cats, played completely straight. You are Jinx, a stray with bad luck, or a cat of your own. Eat, make friends and enemies, build a clan, mark territory, and fight for sixteen blocks of one neighbourhood.

**Play: https://mysteriouswolf.github.io/Catpocalipse/**

It needs a browser with WebGPU, such as a current Chrome, Edge or Safari, and a graphics card. The download is about 23 MB.

Written in Rust with [Bevy](https://bevyengine.org). The browser version is the same code, compiled to WebAssembly.

## Play

| | Keyboard and mouse | Gamepad |
|---|---|---|
| Walk, look | WASD, mouse | Sticks |
| Run | Shift | RT |
| Sneak | C or right click | LT |
| Leap, hold for more | Space | A |
| Swipe | Click or J | X |
| Eat, mark, pick up | E | Y |
| Slow blink, hiss, meow | F, Q, V | B, LB |
| Signature trick | R | RB |
| Be the other cat | X | D-pad left |
| Clan: come, stay, attack | 1, 2, 3 | D-pad up, down, right |
| Map, pause | Tab, Esc | Select, Start |

Hold V or LB for a wheel of sounds and orders. Phones get their own buttons. The full list is in the game under **Keys and buttons**.

The game runs entirely on your computer, and saves stay in your browser.

## Develop

You need stable Rust. On Linux also the headers for ALSA, udev, Wayland and xkbcommon.

```fish
cargo run --release -p game                  # play in a window
cargo test --workspace --exclude catbody
cargo test --release -p catbody              # skin in many poses, slow without --release
```

For the browser version, add the `wasm32-unknown-unknown` target and the `wasm-bindgen` program in the version named in `Cargo.lock`:

```fish
sh crates/game/web/build.sh site
```

| Path | What it holds |
|---|---|
| `crates/catsim` | The rules: movement, town, animals, clans, missions, story |
| `crates/catbody` | Skeletons, muscles, skin and movement of cats, dogs and foxes |
| `crates/catfur` | Fur, skin and eyes |
| `crates/catworld` | Town, plants, sky, weather, water |
| `crates/catsound`, `crates/catmusic` | Sounds and music |
| `crates/game` | The game itself, its web page and the server |
| `assets` | Baked bodies, scanned textures and recordings, with their [sources](assets/CREDITS.md) |

More: [design](docs/DESIGN.md), [story](docs/STORY.md), [code](docs/RUST.md), [anatomy and fur](docs/ANATOMY.md), [music](docs/MUSIC.md), [multiplayer](docs/MULTIPLAYER.md).

## Publish

`.github/workflows/pages.yml` tests every push to `main` and publishes it on GitHub Pages.
