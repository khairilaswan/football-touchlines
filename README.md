# Football Universe

An original football world simulation for the desktop. You live one career inside a generated
English football pyramid, as an owner or a manager first, with more roles to come.
The bundled packs generate clubs, players, grounds and competitions around real towns and
regions (a real-name block is ready for release, see below). Real-world names and data can still be entered in the editor or imported as
world packs.

## What a world contains

From one seed the generator builds, identically every time:

| Area | Contents |
| --- | --- |
| Leagues | England: National Pyramid Divisions One to Four (20, 24, 24, 24 clubs) plus a 24-club background feeder league. Italy: Lega Peninsulare (20). Spain: Liga Soberana (20). Germany: Spitzenliga (18). France: Ligue Hexagonale (18). Each of the four has a background second division (20, 22, 18, 18 clubs) for promotion and relegation |
| Cups | England: Kingdom Cup (all clubs), Pyramid Cup (92 league clubs), Lower Divisions Trophy (Divisions 3 and 4), Season Shield. Abroad: a national cup (Coppa del Tricolore, Copa de la Corona, Adlerpokal, Coupe de la République) and a super cup for each nation. Continental: the Masters Cup and the Continental Trophy (16 clubs each, four groups of four, two-legged quarter-finals and semi-finals, a one-off final at a host nation's national stadium) and the Continental Supercup between their holders |
| Clubs | Name, nickname, kits, stadium (capacity, pitch size, surface, roof), owner, finances, rivals |
| People | About 6,900 senior players, 2,800 academy players, 410 free agents, 3,600 staff, 270 owners, 190 referees, agents and journalists |
| Players | 34 attributes, hidden traits (potential, consistency, injury proneness and more), looks, contracts, values |

Each bundled pack ships a `blocklist.json` of real clubs, grounds and well-known players. The
block is **off for now** so the game can be tested against real names: set
`BLOCK_REAL_NAMES` in `crates/fsw-core/src/names.rs` to `true` (and remove the `#[ignore]`s in
`tests/fictional.rs`) before the public release, and the generator will never produce a name
on those lists. Editing and JSON/CSV imports accept real names either way.

Continental places (`data/packs/england/continental.json`): the Masters Cup takes the top four in
England and the top three elsewhere; the Continental Trophy takes each nation's cup winner and the
next clubs in the table (four from England, three from each other nation). Masters Cup matches are on
Tuesdays and Trophy matches on Thursdays, in weeks without a domestic cup round. A world with England
alone has no continental competitions.

The top divisions of Italy, Spain, Germany and France are playable; their second divisions run in
the background without academies.

## Watching a match in 3D

In a live career match or a full match replay, open **2D · Tactical** beside the playback
controls. Pick **3D · Broadcast**, **3D · Touchline**, **3D · Behind goal** or **3D · Aerial**.
For a close look at a shot, try **3D · Touchline** at **0.5×** in a full match replay.
A second menu beside the 3D camera sets graphics quality. Choose **Low** or **Medium**
if playback stutters. **High** and **Ultra** add individual blades of grass in the
touchline view and moving roof shadows during daytime matches. Switch views at any
time, including while paused. The game remembers the camera and quality separately.
See [Match graphics and movement tests](docs/match-graphics.md) for the preset limits,
texture workflow and movement benchmark.
Three.js loads on demand, works offline and requires WebGL 2. If the graphics context is
unavailable or lost, the match continues in 2D.

For the built-in local engine, use **Options → AI → Use a model on this PC → Match day**
to choose the same model for career and live conversations or a smaller match model.
Open **Resources** beside the match camera to check memory, model activity and 3D
performance. See [Match day on a shared GPU](docs/match-resources.md) for the automatic
profiles and how to test them.

Both views use the Rust match clock, events and recorded positions through
`src/screens/career/live/matchFrame.ts`. The 3D view interpolates between samples and
animates the players from their movement and actions. Changing the camera cannot affect
the result. New recordings include player appearance and ground details. Older recordings
use generated defaults when those details are missing.

The 3D viewer fits a shared skeleton to each player’s saved build and proportions.
The player’s face, hair, skin, markings and kit are applied when they enter the match.
A starting set of 58 original keyframed clips blends movement, ball actions, goalkeeper
saves and reactions. Posture, running style and fatigue affect the stride and upper body.
The face, crowd and turf textures in `src/screens/career/live/three/maps` are generated
artwork bundled with the game. They load when you choose a 3D camera.

New matches record the ball position in centimetres at contact, before the engine
resolves possession. The renderer uses that point to aim a boot, head or glove. It
limits the reach of the limbs, so a wide interception can still leave a visible gap.
Each foot holds its ground during stance and releases on toe-off, a sharp turn or a
replay cut. Older footage uses the movement and events available in that save.

Live and saved matches share one condition track. Every ten frames it stores fitness
and remaining sprint reserve per slot, with the high bit of reserve marking overdraft.
The 2D indicators and 3D animations use the same sample. Substitutes wait for their
first sample before applying fatigue, so they never inherit the outgoing player's state.

To check the integration, run `bun test src`, `pnpm build` and the two Rust regression tests.

```sh
cargo test -p fsw-core --lib live_match_without_changes_matches_simulate
cargo test -p fsw-core --test life_feed_fixes a_played_match_saves_in_full_with_offside_lines
```

## Repository layout

| Path | What it is |
| --- | --- |
| `crates/fsw-core` | Rust simulation core: world model, generator, SQLite saves. No UI code |
| `crates/fsw-cli` | `fsw` command line tool to generate and check worlds |
| `src-tauri` | Tauri 2 desktop shell that exposes the core to the UI |
| `src` | React and TypeScript user interface |
| `data/packs/england` | The home world pack: towns, competitions, name pools, naming rules, blocklist. `pack.json` lists the nations abroad |
| `data/packs/{italy,spain,germany,france}` | One pack per nation abroad, same layout |
| `data/packs/tools` | `build_abroad.py` regenerates the four abroad packs (`python3 -B data/packs/tools/build_abroad.py`) |

## Running it (Windows, macOS or Linux)

1. Install [Rust](https://rustup.rs), [Node.js 20 or newer](https://nodejs.org) and pnpm (`npm install -g pnpm`).
2. Install the Tauri system prerequisites for your OS: <https://tauri.app/start/prerequisites/>
   (on Windows this is the Microsoft C++ Build Tools and WebView2, which Windows 11 already has).
3. From the repository folder:

```sh
pnpm install
pnpm tauri dev        # run the desktop app
pnpm tauri build      # build an installer
```

Command line tools:

```sh
cargo run -p fsw-cli -- generate --seed 2026 --out world.fsw   # build and save a world
cargo run -p fsw-cli -- generate --seed 2026 --json world.json # also dump it as JSON
cargo run -p fsw-cli -- inspect world.fsw                      # summarise and validate a save
cargo test -p fsw-core                                         # run the core tests
```

## Phase 0 gate

`crates/fsw-core/tests/gate.rs` checks that a 92-club world builds from a single seed, that
the same seed gives the same world, that 20 different seeds all pass validation, that player
quality falls down the pyramid, and that a world survives a save and load.
