# Catpocalipse

An open-world browser game about a stray cat. Eat, befriend other strays, build a clan, mark territory, and fight three rival gangs for sixteen blocks of one neighbourhood.

Everything is generated: the cat's anatomy, fur, coats, town, textures and sounds come from code. There are no downloaded models, images or audio.

## Play

| | Keyboard and mouse | Touch | Gamepad |
|---|---|---|---|
| Move, look | WASD, mouse | Left thumb, right thumb | Sticks |
| Sprint | Shift | Push past the ring | RT |
| Stalk | C or right click | Stalk | LT / B |
| Leap (hold for height) | Space | Leap | A |
| Swipe, knock things over | Click or J | Swipe | RB |
| Eat, mark, pick up, give | E | Use | X |
| Slow blink, hiss, meow | F, Q, V | Blink, Hiss | Y, LB, R3 |
| Clan: follow, hold, attack | 1, 2, 3 | On-screen | |
| Map, pause | Tab, Esc | On-screen | Back, Start |

Leap at bark, timber or ivy to climb it. Brick is a scramble; metal and glass cannot be climbed. Clan cats that fall in a war can be lost for good.

Your world, missions and saves run entirely in your browser and are stored in `localStorage`. `viewer.html` is an anatomy viewer with fur, skin, x-ray and skeleton modes.

## Develop

```fish
npm install
npm run dev        # http://localhost:5173
npm test
npm run build      # typecheck and bundle to dist/
npm run bake       # rebuild public/cat.bin and skeleton.bin after changing anatomy (about 45 s; add -- --fast to skip the skeleton)
```

| Path | What it holds |
|---|---|
| `src/sim` | The rules: movement, collision, town, AI, gangs, wars, missions. No DOM or three.js, fixed 60 Hz step |
| `src/net` | One `Host` interface with a local and a remote implementation |
| `src/cat` | Skeleton, procedural animator, fur shaders, coat genetics |
| `src/client` | Rendering, input, HUD, audio |
| `server` | Authoritative WebSocket server around the same `src/sim` |
| `tools` | Mesh baker, screenshot and play-through scripts |

`?q=0`, `1` or `2` forces a graphics preset, and `?fps` shows the frame rate.

## Publish on GitHub Pages

`.github/workflows/pages.yml` tests, builds and deploys every push to `main`. It needs one setting first: **Settings, Pages, Source: GitHub Actions**.

## Multiplayer

See [docs/MULTIPLAYER.md](docs/MULTIPLAYER.md). Anatomy and fur sources are in [docs/ANATOMY.md](docs/ANATOMY.md).
