# HammerBros
A couple of bros, a couple of hammers.

Two-player dungeon wave-survival brawler built in pure Rust with both a native `ggez` desktop client and a WebAssembly (`wasm-bindgen` + HTML5 Canvas2D) frontend sharing the exact same simulation, physics, waves, and unit tests.

* We're using ggez to build this game, more info can be found [here](https://github.com/ggez/ggez/tree/master/docs).
* Before committing to this package please run the default Rust formatter on the modified file (e.g. `rustfmt src/main.rs` or `cargo fmt`).

## Features
* **10 Escalating Co-op Waves:** Progress from Slime Cellar through the Wave 5 **Dread Ogre**, Goblin Rush, Iron Phalanx, Dungeon Swarm, Ogre Vanguard, and the Final Wave against **Twin Dread Ogres** (with telegraphed charge attacks and HP-threshold reinforcements).
* **Directional Hammer Combat:** 8-way swept-arc melee swings with knockback, cooldowns, single-hit-per-swing tracking, combo multipliers (`1x`–`4x`), impact particles, floating score popups, and screen shake.
* **1P + Bot Bro & Seamless 2P Drop-In:** Play solo alongside a supportive AI Bot Bro (deals 20% chip damage, peels enemies, and prioritizes reviving you; toggle with `B`), or let Player 2 jump straight in at full damage by pressing any Bro 2 key.
* **Automatic Mobile Touch Mode:** Dynamically detects touch/mobile surfaces (`(pointer: coarse)` / touch interaction), locks gameplay to **1P + Bot Bro** (disabling 2P local), and renders a multi-touch on-screen thumbstick + **SMASH** attack overlay (preview on desktop with `?controls=touch`).
* **Buddy Revive:** Stand within range of a downed bro for `1.4s` to revive them mid-wave; Game Over only triggers when both bros are downed.

## Controls

| Action | Bro 1 (Turquoise) | Bro 2 (Orange) | Global |
| --- | --- | --- | --- |
| Move (8-way / 360° touch) | `W` `A` `S` `D` or Virtual Thumbstick | `Arrow Keys` (Desktop) | — |
| Swing Hammer | `Space`, `F`, or `SMASH` Button | `Enter`, `Right Shift`, or `/` (Desktop) | — |
| Start Game | — | — | `Space`, `Enter`, or `Start` |
| Toggle Bot Bro (`1P+AI` / `2P`) | — | — | `B` (Desktop only; locked `1P+AI` on mobile) |
| Pause / Resume | — | — | `P`, `Esc`, or `Pause` |
| Instant Replay | — | — | `R` or `Restart` |

## Development & Builds

### Native Desktop (`ggez`)
On Ubuntu/Debian Linux, install the native audio and input development libraries first:
```bash
sudo apt-get install -y libudev-dev libasound2-dev
```

Run the desktop game, unit tests, and formatting checks:
```bash
cargo run
cargo test
cargo check --all-targets
cargo fmt -- --check
```

### WebAssembly (`wasm-bindgen` + Canvas2D)
Install the `wasm32-unknown-unknown` target and [`wasm-pack`](https://rustwasm.github.io/wasm-pack/installer/), then build:
```bash
rustup target add wasm32-unknown-unknown
./scripts/build-wasm.sh
```

Serve `web/` locally with any static HTTP server (for example, `python3 -m http.server 8080 --directory web`) and open `http://localhost:8080`.

## Embedding on a Website

### ES Module (React / Next.js / Vanilla JS)
Copy `web/embed.js` and the generated `web/pkg/` artifacts into your site's static assets and mount onto a `<canvas>`:
```js
import { mountHammerBros } from "/hammer-bros/embed.js";

const controller = await mountHammerBros({
    canvasId: "hammer-bros-canvas",
    wasmUrl: "/hammer-bros/pkg/hammer_bros_bg.wasm",
    soundEnabled: true,
    captureWindowKeys: true,
    onStateChange: (state) => {
        console.log(state.phase, state.wave, state.teamScore);
    },
});

// Clean up on component unmount:
controller.destroy();
```

### Responsive `<iframe>`
Alternatively, host the built `web/` folder and embed `index.html` directly:
```html
<iframe
    src="/hammer-bros/index.html"
    title="Hammer Bros"
    style="width: 100%; aspect-ratio: 5 / 3; border: 0;"
></iframe>
```