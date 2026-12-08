# Lumen

A small fantasy console written in Rust. Games ("carts") are WebAssembly
modules. The cart chooses its resolution and colour model, and can change
both at any time:

* **Indexed**: 8 bits per pixel through an editable 256-colour palette, with
  draw-time remapping (`pal`), transparency keys (`palt`), palette cycling, and
  ordered dithering.
* **RGBA**: 32 bits per pixel with alpha, additive and multiply blending, and
  true-colour gradients.

![shapes](docs/shapes.png)

| RGBA blend modes | Indexed dithering and palette cycling |
|---|---|
| ![](docs/colour-rgba.png) | ![](docs/colour-indexed.png) |

| Sprites, 1/8/32 bpp images, flips, rotation | `plasma`: per-pixel framebuffer + additive glows |
|---|---|
| ![](docs/images.png) | ![](docs/plasma.png) |

![dodge](docs/dodge.png)

## Features

* **Carts are plain `.wasm` files** (or `.wat` text, loaded as-is). You can
  write them in any language that targets wasm32: Rust (SDK included), C
  (header included), Zig, AssemblyScript, or hand-written WAT.
* **Any resolution from 16x16 to 1280x720**, switchable at runtime. Presets
  are in `lumen_sdk::res`. The window scales with letterboxing, and the mouse
  is mapped back to screen pixels.
* **Drawing:** pixels, lines, rects, rounded rects, circles, ellipses,
  triangles, and polygons (outline and filled), gradients, 4x4 fill patterns,
  clip, camera, and two built-in fonts (8x8 and 3x5) with integer scaling.
* **Images:** blit from cart memory at 1/2/4/8 bpp (palette indices) or
  32 bpp (RGBA), with sub-rects, scaling, flip X/Y and 90° rotation. Sprite
  sheets, tilemaps, and direct framebuffer read/write for software renderers.
* **Sound:** a four-channel chip. Each channel plays a wavetable (1–64
  samples) or LFSR noise, through an ADSR envelope and a resonant
  low/high/band/notch filter, with stereo pan. The oscillators are
  band-limited (BLEP), so high notes don't alias.
* **Input:** a 10-button virtual pad, raw keyboard, and mouse (position,
  buttons, presses and releases, wheel, a hideable pointer, and a pointer grab
  with raw motion for mouse-look).
* **Emulator comforts:** pause and frame step, fast forward, four save-state
  slots per cart, and screen shaders (sharp pixels, scanlines, LCD grid, CRT).
* **Backends chosen at compile time:** an OpenGL window (miniquad) that scales
  on the GPU and runs the shaders as GLSL, and a software window (minifb).
* **Sandboxing:** the wasmi interpreter with a per-callback instruction budget,
  so a runaway loop halts the cart instead of hanging the console. Every
  memory access is bounds-checked. When a cart crashes, the console shows the
  error and the cart's last log lines on screen.
* **Developer workflow:** hot reload when the cart file changes (or press F5),
  PNG screenshots (F12), a perf overlay (F10), persistent save data, a
  headless mode for CI (scripted buttons and mouse, WAV capture), and a
  drawing benchmark.

## Quick start

```sh
# Host. Sound needs the ALSA headers on Linux (libasound2-dev / alsa-lib-devel).
# The window needs X11 or Wayland and OpenGL 2.1+ at runtime.
cargo build --release

# Example carts (needs the wasm target once: rustup target add wasm32-unknown-unknown)
carts/build.sh

# Opens the cart browser on the current folder
target/release/lumen

# Or run a cart directly / browse another folder
target/release/lumen carts/out/showcase.wasm
target/release/lumen carts/out/dodge.wasm
target/release/lumen carts/out/sixfold.wasm
target/release/lumen carts/out/plasma.wasm
target/release/lumen carts/out/loopbox.wasm
target/release/lumen carts/out/relay.wasm
target/release/lumen carts/out/glean.wasm
target/release/lumen carts/wat/bounce.wat
```

### Backends and build features

| Feature | Default | What it adds |
|---|---|---|
| `gl` | yes | OpenGL window via miniquad. The screen is a texture on one quad, scaled on the GPU, with GLSL shaders and fullscreen (F11). |
| `minifb` | no | Software window via minifb. Scaling happens on the CPU; shaders run on the CPU at an integer scale of 3–4. |
| `audio` | yes | Sound output via cpal. |

Build any combination. With more than one window backend, `--backend gl` or
`--backend minifb` picks one (the default is the first in the table). For
example:

```sh
cargo build --release --no-default-features --features minifb        # software only, silent
cargo build --release --features minifb                              # both windows, with sound
cargo build --release --no-default-features                          # headless only
```

The console core does not know which backend runs it. A backend only turns
key, mouse and window events into a `HostInput`, and shows the screen that
`Frontend` hands back (`host/src/frontend.rs`). A new backend, such as SDL or
a web canvas, is one file of about 200 lines.

### Shaders

`--shader NAME` picks one at startup, and F9 cycles through them.

![shaders](docs/shaders.png)

| Shader | Look | gl | minifb |
|---|---|---|---|
| `nearest` | Square pixels, nearest-neighbour | ✓ | ✓ (default) |
| `sharp` | Square pixels with one-pixel anti-aliased edges, so uneven scales stay even | ✓ (default) | |
| `scanlines` | Dark gaps between rows; bright rows bloom wider | ✓ | ✓ |
| `lcd` | Visible pixel grid with a faint backlight | ✓ | ✓ |
| `crt` | Curved glass, Gaussian scanlines, aperture grille, vignette | ✓ | ✓ (no curvature) |

### Pause, fast forward and save states

| Action | Keys |
|---|---|
| Pause / resume | Ctrl+P or Pause |
| Step one frame (pauses first) | Ctrl+N |
| Fast forward ×4 | hold ` (backquote) |
| Save state to the current slot | F6 |
| Load state from the current slot | F7 |
| Next slot (1–4) | F8 |

A save state holds the cart's whole linear memory, every mutable wasm global,
the screen and draw state, input, the random seed and clock, and the sound
chip. Lumen reaches globals the cart doesn't export by adding them to the
module's export section when it loads the cart. States are files next to the cart
(`game.state1` … `game.state4`), keyed to a hash of the cart binary, so a
state from another build of the cart is refused rather than loaded wrong.
While fast-forwarding, sound plays one frame in four, so the pitch stays the
same.

### Cart browser

Started without a cart file, lumen opens a browser that lists every `.wasm`
and `.wat` file under the current folder, or under the folder you pass, grouped
by folder. It looks up to four levels deep, skipping hidden folders, `target`
and `node_modules`. The highlighted cart shows a live preview, with its
resolution and colour mode. Previews are made by running each cart for two
seconds in the background, with saving turned off.

Arrow keys choose a cart; Z or Enter plays it, and so does a double-click or a
click on the preview. F5 rescans the folder, and Esc in the list quits.

Esc in a cart opens the list over it, with the cart paused and dimmed
behind it, so a stray Esc costs nothing: Esc again (or choosing the cart,
tagged PAUSED) carries on where it stopped. Choosing another cart closes the
paused one. While the list is open over a cart, Ctrl+Q quits.

![cart browser over a paused cart](docs/overlay.png)

![cart browser](docs/browser.png)

Headless (no window), for example in CI:

```sh
lumen carts/out/showcase.wasm --headless --frames 120 --hold RIGHT \
      --screenshot shot.png --shot-scale 3
```

`--at N:BUTTONS` (or `--at N-M:BUTTONS`, repeatable) presses buttons on
specific frames, so a headless run can step through menus or replay a recorded
input sequence. `--mouse N[-M]:X,Y[:LRM]` places the pointer (and holds mouse
buttons) on given frames, `--mouse-move N[-M]:DX,DY` moves it by DX,DY on
each of those frames (what a cart with a grabbed pointer reads), and
`--key N[-M]:KEYS` holds keyboard keys (`--key 10-90:W,SHIFT`). `--wav FILE`
records the sound.

```sh
lumen carts/out/sixfold.wasm --headless --frames 200 --at 10:A --at 60:RIGHT \
      --screenshot select.png --shot-scale 2
```

Without a cart, a headless run drives the browser instead (it waits for every
preview first, so screenshots are repeatable). Pressing A there launches the
highlighted cart, so one run can go from the browser into a game.

Exit status is non-zero if the cart traps.

### Controls

| Pad | Keys | | Host | Keys |
|---|---|---|---|---|
| D-pad | arrows | | Reload cart, or rescan | F5 |
| A / B | Z or Space / X | | Save / load state, next slot | F6 / F7 / F8 |
| X / Y | A / S | | Next shader | F9 |
| Start / Select | Enter / Tab | | Perf overlay | F10 |
| | | | Fullscreen (gl) | F11 |
| | | | Screenshot | F12 |
| | | | Pause / step | Ctrl+P / Ctrl+N |
| | | | Fast forward | hold ` |
| | | | Release a grabbed mouse, then open the browser over the cart (Esc again resumes) | Esc |
| | | | Quit | Ctrl+Q |

Carts see F1–F4; F5–F12, Pause and ` belong to the host.

## LOOPBOX: the mouse and sound demo

`carts/loopbox` is a four-track step sequencer played with the mouse, one
track per sound channel. Lead, bass and pad are wavetables through filters.
The drum track switches its channel between noise (hats, snare) and a swept
sine (kick).

![loopbox](docs/loopbox.png)

* Click or drag in the grid to place notes; right-drag erases. The wheel over
  a note moves it up or down the scale.
* Drag a knob vertically, or use the wheel on it, to change cutoff, resonance,
  volume or tempo.
* Click a track to edit it, and its box to mute it. The WAVE and FILTER
  buttons cycle the track's waveform and filter type.
* Space plays and stops, 1–4 pick a track, and C clears it. The pattern is
  saved as you edit.

It hides the host pointer with `cursor(0)` and draws its own.

## SIXFOLD: the example platformer

`carts/sixfold` is a complete game: a platformer with six playable characters,
each with a different way of moving. It has six stages on an island world map,
four kinds of enemy, four powerups, five gems per stage, checkpoints, best
times, and a save file.

| | |
|---|---|
| ![](docs/sixfold-title.png) | ![](docs/sixfold-select.png) |
| ![](docs/sixfold-map.png) | ![](docs/sixfold-foundry.png) |
| ![](docs/sixfold-glacier.png) | ![](docs/sixfold-citadel.png) |
| ![](docs/sixfold-cavern.png) | ![](docs/sixfold-skyway.png) |

The stages are MEADOW, CAVERN, SKYWAY, FOUNDRY, GLACIER and CITADEL. Each one
unlocks the next. On the **world map** the arrow keys walk the runner along the
paths between islands. The card at the bottom shows the stage's gems, best
time and a minimap. Z plays the stage and X goes back to the runner select.
Clearing a stage walks you to the next island. The pause menu has a WORLD MAP
item. Saves from the three-stage version carry over.

| Runner | Move (X) | Feel |
|---|---|---|
| **HOP**, the double jumper | Press jump again in mid-air | Highest jump, quick |
| **WISP**, the glider | Hold jump while falling to float | Floaty, low gravity |
| **CLINK**, the wall climber | Hug walls: UP climbs, DOWN slides, jump kicks off | Grippy |
| **ZIP**, the dasher | X + direction: 8-way dash, once per airtime | Fastest runner, heavy |
| **TUMBLE**, the gravity flipper | X on a surface: walk on the ceiling | Steady |
| **HOOK**, the grappler | Hold X: rope to the ceiling, swing, UP/DOWN reel, jump lets go | Swingy |

Every runner has a variable-height jump (on Z), coyote time, and jump
buffering. Down + jump drops through wooden platforms. The character select
screen plays a live demo of each runner's move, using the real game physics.

| Enemy | |
|---|---|
| **Walker** (red shell) | Patrols its floor. Turns at walls, ledges, spikes and four tiles from home. Jump on it |
| **Spiky** | A walker you can't stomp: go over it, dash through it (ZIP) or use a star |
| **Bat** | Swoops back and forth in the air. Jump on it |
| **Turret** | Faces one way. Fires a slow shot every 100 frames at a runner in front of it and in range. Jump on it |

Touching an enemy from the side kills you, unless you have a shield.
Stomping one bounces you up (higher if you hold jump). Enemies and powerups
reset when you respawn at a checkpoint. The clear card counts FOES knocked
out.

| Powerup | |
|---|---|
| **Shield** (bubble) | Absorbs one hit from an enemy, a shot or spikes |
| **Orb** | Touch it in mid-air to restore your air move (double jump, dash, ...). Grows back |
| **Boots** | 10 seconds of faster running |
| **Star** | 7 seconds of invincibility. Touching an enemy knocks it out, and spikes just bounce you |

New obstacles:
* **Crumbling blocks** shake and fall a moment after you stand on them, then
  grow back.
* **Conveyor belts** carry you left or right.
* **Ice** is slippery: slow to speed up and slow to stop.
* **Moving platforms** go back and forth along a track, sideways or up and
  down, and carry whoever is on them.

The HUD shows the active powerups, with a bar for the time left.

**Level design rule:** every runner can finish every stage using only run and
jump, getting past every enemy without a powerup. The specials reach the gems:
each gem is placed for one or two particular runners, so collecting all 30
takes several characters.

The game rules (`sim.rs`) are plain Rust with no console calls, so they also
build natively and are tested:

```sh
cd carts && cargo test -p sixfold --release --target x86_64-unknown-linux-gnu
```

The tests:
* measure each runner's jump height;
* run a simple bot through every stage with every runner, with zero deaths
  allowed. The bot runs right and jumps at walls, gaps, spikes, enemies and
  shots. It backs off from a foe that is too close and waits for a spiky to
  walk away;
* replay a scripted input proof that some runner can reach each of the 30 gems;
* check each enemy, powerup and obstacle: stomps, shields, spikies vs. stars
  and dashes, orbs, crumbling, belts, ice, platforms, turrets, boots, and the
  reset on death;
* check that each character select demo actually shows that runner's move.

Every move, pickup, death and menu choice has a sound effect: a short pitch
sweep or arpeggio on the chip (`sfx.rs`).

Run the ignored `bot_replay` test with `BOT=level,char` to export the bot's
run as `--at` arguments, then replay it through the real cart.
When the bot gets stuck, `WHY=3 cargo test ... why -- --nocapture` replays it
on stage 3 (counting from 0) with every runner, and prints each runner's last
40 positions before every death.

## RELAY: the example shooter

`carts/relay` is a first-person shooter: clear three decks of a silent space
station, from the docking ring down to the core, and take the lift at the
end of each. It's a raycaster, built only from the console's own calls.

![relay](docs/relay.png)

| Keys | |
|---|---|
| Mouse | Look (the pointer is grabbed; Esc lets go and pauses) |
| WASD, Shift | Move and strafe, run |
| Left click, Ctrl or Space | Fire |
| 1 2 3, wheel, Q | Pick a weapon: pulse pistol, scattergun, arc rifle |
| Tab | Map |
| Arrows, Page Up/Down | Turn and look without a mouse |

The pause screen (Esc) sets mouse speed and inverted look; they're saved.

Enemies: **drones** float, keep their distance and shoot slow plasma bolts;
**crawlers** rush you; the **Warden** guards the core and fires spreads of
three. Enemies wake when they see you or hear a shot, then hunt you down a
flow field (a breadth-first search over the map from your position). Their
sounds are panned and faded by where they are.

How it draws, each frame:
* One ray per screen column (DDA on the grid). Each wall column is a single
  `blit_ex` of a 1-pixel-wide slice of a 64x64 texture, scaled to height.
* Floor and ceiling are textured per pixel into a frame buffer (16.16 fixed
  point across each row), sent with `fb_write` before the walls go on top.
  Rows that walls cover entirely are skipped.
* Enemies, pickups and shots are billboards drawn column by column, each
  column checked against the walls' depth.
* Distance fog uses 16 pre-darkened copies of every texture and sprite, baked
  at start-up, so nothing blends per pixel. Lights and the lift pad fade less.
* Every texture and sprite is painted by code at start-up (`art.rs`): no
  image files.

A frame costs about 1.7 ms of host time. The map, ray casting, collision and
flow field (`world.rs`) build natively and are tested: every deck parses,
every open cell and the lift can be reached, rays report perpendicular
distance (no fisheye), and sliding never enters a wall.

```sh
cd carts && cargo test -p relay --target x86_64-unknown-linux-gnu
```

## GLEAN: the example roguelike

`carts/glean` is an action roguelike about piling up power. Fight down
through fifteen rooms in three acts, a boss at the end of each. Every room
you clear leaves a cache: a new skill, a rune to bolt onto one you have, or a
rank. Every level is a boon. Runes stack without limit, and elites drop
shards that add one more at random, so a run is the build you end up with.
Past each cache two gates say what lies behind them, bosses guard relics
that bend the whole build, and you choose who goes down and how hard it is.

| | |
|---|---|
| ![](docs/glean.png) | ![](docs/glean-cache.png) |
| ![](docs/glean-boss.png) | ![](docs/glean-build.png) |
| ![](docs/glean-gates.png) | ![](docs/glean-relic.png) |

| Keys | |
|---|---|
| WASD or arrows | Move |
| Left / right mouse, Q, E | Cast skills 1–4, aimed at the pointer |
| Z X C V | The same four, aimed for you at the nearest foe |
| Space or Shift | Dodge: a short dash that nothing can hurt |
| F | Auto-cast everything |
| Tab | The build sheet (pauses) |
| Left / right, up / down on the title | Who goes down, and the tier |
| B, on the title | Watch a bot play a run |

You hold up to four of the twelve skills:

| Skill | |
|---|---|
| **BOLT** | A quick shot |
| **LANCE** | A beam through every foe in a line |
| **CHAIN** | Lightning that hops between foes |
| **MINE** | Waits where you drop it |
| **NOVA** | A ring of force around you |
| **ORBIT** | Blades that circle you for a while |
| **METEOR** | A heavy strike after a short fall |
| **RUSH** | A dash through foes |
| **GLAIVE** | A blade that flies out and comes back, hitting both ways |
| **TOTEM** | A post that shoots on its own for a while |
| **VORTEX** | A pool that drags foes in and grinds them |
| **SCATTER** | A cone of pellets, best up close |

A rune belongs to one skill, and each of the eighteen means something on
every skill it fits:

| Rune | On the skill it is set in |
|---|---|
| **BRUTAL**, **HASTE**, **SWELL** | More damage (but slower), faster cooldown, bigger |
| **FORK** | More of it: +2 bolts, beams or blades, +1 arc, mine, meteor or ring, a trail of blasts behind a rush |
| **ECHO** | It casts itself again at half damage |
| **LINK** | Its hits cast your *next* skill where they land, free |
| **EMBER**, **FROST**, **VOLT** | Hits burn, slow, or make the foe take more damage from everything |
| **BURST**, **LEECH** | Foes it kills explode, or heal you |
| **PIERCE**, **SEEK**, **SPLIT** | For shots and blasts: pass through, home in, end in a spray of shards |
| **REAP**, **SHARP** | +60% to foes near death, +12% chance to crit |
| **SURGE** | Every fourth cast hits double |
| **HOARD** | +3% damage for every rune on the skill, itself included |

They compound. A forked, echoing BOLT linked to a NOVA with BURST sets off
rings where its bolts land, and what the rings kill goes off too. Links
go two deep and each has a short cooldown, so a ring of skills that all link
to each other stops.

Each boss gives up one of ten relics, which are one of a kind and change the
rules rather than the numbers: CHORUS repeats a cast in five for free,
KINDLING has burning foes pass the fire on as they die, CONDUIT arcs hits
on shocked foes to another, GLASS trades half your health for half again the
damage, PRISM puts a free Fork on every skill, and so on.

Past each cache there are two gates, and each says what is behind it:

| Gate | |
|---|---|
| **FIGHT** | The usual three waves and a cache |
| **HORDE** | Many more foes, all small; the cache gives two picks |
| **HUNT** | A few elites and nothing else; every one drops a shard |
| **SPRING** | No fight: 30% of your health back and a boon, but no cache |

Before a run you choose who goes down:

| | |
|---|---|
| **WANDERER** | No edge and no flaw |
| **OX** | 150 health and thorns, but 10% slower |
| **FLINT** | 12% quicker on foot and on cooldowns, with 70 health |
| **PACKRAT** | Starts with two skills; caches hold two cards, not three |

Winning opens the next of five tiers (up / down on the title): each gives
foes 20% more health and 12% more damage, and makes elites more common.

The rooms are generated: a walled box with mirrored clumps of pillars, the
middle, the entrance and the gate kept clear, and every gap at least two
tiles wide. Enemies find you around the pillars down a flow field. Grubs
and mites swarm, darts line up a lunge (the line shows first), spitters and
weavers keep their distance and shoot, splitters come apart, brutes and
bombers mark the ground before they go off. Hoppers leap to where you
stood, hives sit still and hatch mites until they are dug out, lancers
track you with a thin line that locks before it fires, and wraiths come
straight through the pillars. After the third boss you can keep the build
and go on down with no end.

The rules (`sim.rs`) make no console calls, so they build natively and are
tested:

```sh
cd carts && cargo test -p glean --release --target x86_64-unknown-linux-gnu
```

The tests:
* generate about 2400 rooms and check that each is mirrored, has no sealed pocket
  and no gap one tile wide;
* check that every rune changes every skill it fits, and each one's effect
  (bolt counts, pierced rows, seeking, shards, statuses, echoes);
* check that a link fires where the hit lands, costs no cooldown, and that
  a ring of links ends;
* give all four skills six of every rune and check that nothing overflows;
* check the gates (two, different, never two springs running), each kind of
  room, the relics, the classes and tiers, and that the newer skills and
  foes do what they say: a glaive hits out and back, a lancer's beam misses
  whoever dodges through it, a hive runs dry;
* play forty whole runs with a bot (`bot.rs`: back away, sidestep, hold
  every button, pick cards at random). It has to reach the first boss on
  most seeds and must not win them all, and the same seed has to give the
  same run. Shorter batches play each class, and the Wanderer three tiers
  up. It is the same bot the title screen's demo shows.

Everything on screen is drawn with the console's primitives: the room is
painted once into an RGBA image and blitted, and the glows, rings and beams
are additive fills on top. A busy frame costs about 0.4 ms of host time.

## Writing a cart in Rust

```toml
# Cargo.toml
[lib]
crate-type = ["cdylib"]

[dependencies]
lumen-sdk = { path = "../lumen/sdk" }
```

```rust
use lumen_sdk::*;

struct Game { x: i32 }

impl Cart for Game {
    fn init() -> Self {
        set_mode(320, 180, Mode::Indexed);   // or Mode::Rgba, any size
        Game { x: 160 }
    }
    fn update(&mut self) {
        if btn(LEFT)  { self.x -= 2 }
        if btn(RIGHT) { self.x += 2 }
    }
    fn draw(&mut self) {
        cls(col::NAVY);
        circfill(self.x, 90, 12, col::ORANGE);
        text!(4, 4, col::WHITE, "x = {}", self.x);
    }
}

cart!(Game);
```

```sh
cargo build --release --target wasm32-unknown-unknown
```

The SDK also has:
* `art::<N>("...")`, which turns hex pixel art into palette indices at compile time
* `text!`/`log!`, which format text without allocating
* `Image`, a helper for blits and sprite sheets
* `rgba`/`hex` colour helpers
* `math::sin`/`cos`, which work without libm
* a panic hook that sends panic messages to the error screen

The SDK is `no_std` if you turn off its `std` feature.

Other languages: `sdk/lumen.h` (with `carts/c/hello.c`) and
`carts/wat/bounce.wat` show the same ABI from C and raw WAT.

## Cart ABI

A cart exports `memory`, plus `update` and/or `draw`. Two more exports are
optional: `init`, which runs once, and `_initialize`, which runs before `init`.
Every frame the console calls `update()` and then `draw()` at the target FPS
(default 60). Imports come from module `"lumen"`. All parameters are `i32`
unless noted. Pointers are offsets into the cart's memory.

**Colour values** are `u32`. In indexed mode only the low byte counts (a
palette index). In RGBA mode the value is `0xRRGGBBAA`, composited with the
current blend mode.

### System
| Function | Notes |
|---|---|
| `set_mode(w, h, mode) -> i32` | `mode` 0 = indexed, 1 = RGBA. Size from 16x16 to 1280x720. Clears the screen and resets draw state. Returns -1 if rejected. |
| `width()`, `height()`, `color_mode()` | |
| `set_fps(fps)` | 1–240 |
| `time() -> f64`, `frame() -> i32` | Deterministic game time (advances 1/fps each frame) |
| `random() -> i32` | Seeded xorshift |
| `trace(ptr, len)` | Log line (stderr and error screen) |
| `save(ptr, len) -> i32`, `load(ptr, cap) -> i32` | Up to 64 KiB in `<cart>.sav`. `load` returns bytes read, or -1 if there is no save |
| `quit()` | |

### Draw state
| Function | Notes |
|---|---|
| `cls(c)` | Fills the whole screen with the raw value (ignores clip, remap, and blend) |
| `clip(x, y, w, h)`, `noclip()` | |
| `camera(x, y)` | Offset subtracted from all drawing coordinates |
| `pattern(bits)`, `pattern_alt(bits, alt)` | 4x4 fill pattern for primitives (bit 15 = top-left). Set bits are either skipped or drawn in `alt` |
| `blend(mode)` | RGBA mode: 0 replace, 1 alpha (default), 2 add, 3 multiply |
| `pal(from, to)`, `palt(c, t)`, `pal_reset()` | Index remap applied when drawing. `palt` sets transparency for images (index 0 by default) |
| `palette_set(i, 0xRRGGBB)`, `palette_get(i)`, `palette_load(ptr, n)`, `palette_reset()` | Display palette. Also used when drawing indexed images in RGBA mode |
| `font(id, scale)` | 0 = 8x8, 1 = 3x5 micro |

### Primitives
`pset`, `pget` (screen coordinates), `line`, `rect`, `rectfill`, `rrect`,
`rrectfill` (with radius), `circ`, `circfill`, `ellipse`, `ellipsefill`,
`tri`, `trifill`, `poly(ptr, n, c)`, `polyfill(ptr, n, c)` (points are
`[i32; 2]` pairs), and `gradient(x, y, w, h, c0, c1, vertical)`. In RGBA mode
`gradient` interpolates; in indexed mode it uses a Bayer dither.

Outlines plot each pixel exactly once, so translucent shapes have no hot
spots. Filled polygons use a top-left rule, so adjacent triangles tile without
overlap.

### Text
`text(ptr, len, x, y, c) -> end_x` (handles `\n`) and `text_width(ptr, len)`.

### Images
| Function | Notes |
|---|---|
| `blit(ptr, bpp, w, h, x, y, flags)` | Whole image |
| `blit_ex(ptr, bpp, stride, sx, sy, sw, sh, dx, dy, dw, dh, flags)` | Sub-rect, nearest-neighbour scaling |
| `sheet(ptr, bpp, w, h, cw, ch)` | Sets the sprite sheet, cut into `cw`x`ch` cells. Its memory must stay valid |
| `spr(n, x, y, flags)`, `spr_ex(n, x, y, cells_w, cells_h, scale, flags)` | |
| `map(ptr, map_w, mx, my, mw, mh, dx, dy, empty)` | Byte tilemap drawn with the sheet. Tiles equal to `empty` are skipped |
| `fb_write(ptr)`, `fb_read(ptr)` | Raw screen copy: `w*h` indices, or `w*h*4` R,G,B,A bytes |

`bpp` can be 1, 2, 4, or 8 (palette indices, packed MSB-first) or 32 (R,G,B,A
bytes). The flags are `FLIP_X = 1`, `FLIP_Y = 2`, and `ROT_90 = 4` (clockwise).

How images combine with the two screen modes:
* Indexed images on an RGBA screen are drawn through the palette.
* RGBA images on an indexed screen are matched to the nearest palette colour,
  with ordered-dithered alpha.

### Input
`btn(i)`, `btnp(i)` (pressed this frame), and `buttons()` (bitmask) read the
pad. Button indices: 0 left, 1 right, 2 up, 3 down, 4 A, 5 B, 6 X, 7 Y,
8 start, 9 select.

`key(k)` and `keyp(k)` read the keyboard. Letters and digits use uppercase
ASCII; other keys use the codes in `lumen_sdk::keys`.

`mouse_x()`, `mouse_y()` (screen pixels), `mouse_buttons()` (1 left,
2 right, 4 middle), `mouse_pressed()` and `mouse_released()` (buttons that
changed this frame), `mouse_wheel()` (clicks this frame, positive away from
the user), and `mouse_inside()` (pointer over the screen) read the mouse.
`cursor(show)` shows or hides the host pointer over the screen, for carts that
draw their own.

For mouse-look, `mouse_grab(1)` holds the pointer in the window and hides it;
`mouse_dx()` and `mouse_dy()` (`mouse_delta()` in Rust) give this frame's
motion. Motion is in host pixels: raw, unaccelerated device motion while
grabbed on the gl backend, so sensitivity doesn't change with the window
size. The player can always take the pointer back with Esc: the cart sees
the Esc press and `mouse_grabbed()` turn false, and should pause. A second
Esc opens the browser over the paused cart as usual. Pausing the console (Ctrl+P) and minimising
the window also let go of the pointer. minifb can't hold the pointer, so
there the grab only hides it, and motion comes from its movement over the
window.

### Sound
Four channels, 0–3, mixed in stereo at 48 kHz. Each channel plays either a
wavetable or noise.

| Function | Notes |
|---|---|
| `snd_wave(ch, ptr, len) -> i32` | Use 1–64 signed 8-bit samples (one cycle) as the channel's wavetable |
| `snd_noise(ch, short)` | Switch to LFSR noise; `short` = 7-bit metallic noise. The frequency sets the noise clock |
| `snd_freq(ch, hz: f32)` | Pitch (wavetable: cycles per second) |
| `snd_vol(ch, v: f32)`, `snd_pan(ch, p: f32)` | Volume 0–1, pan -1 (left) to 1 (right), smoothed |
| `snd_env(ch, a, d, s, r: f32)` | ADSR: attack, decay and release in seconds, sustain level 0–1 |
| `snd_filter(ch, mode, cutoff: f32, res: f32)` | 0 off, 1 low-pass, 2 high-pass, 3 band-pass, 4 notch; resonance 0–1 |
| `snd_on(ch)`, `snd_off(ch)` | Note on (start the envelope), note off (release) |
| `snd_master(v: f32)` | Master volume 0–1 |

Wavetables are played as a staircase, so a 2-sample table is a true square
wave. Each step is corrected with a band-limited step (a 32-tap
Kaiser-windowed sinc), which removes the aliasing a naive oscillator makes: a
3.3 kHz square aliases at -13 dB without it and -99 dB with it. The filter is
a state-variable filter (Simper's form) that stays stable when swept. The
Rust SDK adds `snd::note(ch, midi)`, `snd::note_hz` and ready-made waves in
`snd::waves`.

## Default palette

| Index | Contents |
|---|---|
| 0–15 | Lumen's base palette: black, navy, purple, wine, red, orange, yellow, cream, lime, green, teal, blue, sky, grey, slate, pink |
| 16–231 | 6x6x6 colour cube (`col::cube(r, g, b)`) |
| 232–255 | 24-step grey ramp |

## Performance

`lumen --bench` times every drawing primitive in both colour modes, and with a
cart file or folder also times whole carts per frame:

```sh
target/release/lumen --bench              # all primitives
target/release/lumen --bench spr          # only names containing "spr"
target/release/lumen --bench carts/out    # primitives, then every cart
```

The drawing code was optimised against this benchmark. A golden-hash test
(`bench::tests`) renders every case under several draw states, and checks that
the output matches the original code pixel for pixel. Before and after, on one
core of the build machine (320x180, per call):

| Primitive | Indexed before | Indexed after | RGBA before | RGBA after |
|---|---|---|---|---|
| rectfill full screen | 1.04 µs | 1.4 µs | 258 µs | 3.8 µs |
| rectfill 32x24 | 99 ns | 90 ns | 3.05 µs | 130 ns |
| circ r12 | 1.29 µs | 272 ns | 1.58 µs | 378 ns |
| circfill r12 | 290 ns | 267 ns | 2.47 µs | 319 ns |
| gradient 64x64 | 6.3 µs | 1.4 µs | 73.9 µs | 3.4 µs |
| text 8x8, 16 chars | 2.11 µs | 1.38 µs | 3.56 µs | 1.41 µs |
| spr 8x8 | 223 ns | 88 ns | 343 ns | 95 ns |
| spr 16x16 4bpp | 942 ns | 302 ns | 1.25 µs | 365 ns |
| blit 32x32 RGBA image | 9.5 µs | 2.1 µs | 4.2 µs | 2.4 µs |
| map, a screen of 8x8 tiles | 204 µs | 74 µs | 313 µs | 77 µs |
| geometric mean of all cases | 933 ns | 477 ns | 3.00 µs | 656 ns |

What changed:
* RGBA fills write whole rows: opaque colours are a plain fill, and
  translucent ones premultiply the source once. Blending divides by 255
  without a division.
* Blits work out the source column and row offsets once per call (flips,
  rotation and scaling folded in), then run a tight loop built for each
  bit depth and screen mode. Tile maps skip tiles outside the clip.
* Circles and ellipses build one span per row instead of collecting, sorting
  and deduplicating points. Text, polygons and gradients reuse buffers, and
  never allocate once warmed up.
* Horizontal and vertical lines are runs, not Bresenham steps. Fill patterns
  and dithered gradients are worked out once per row, not per pixel.

A full SIXFOLD gameplay frame went from 527 µs to 389 µs. Most of what remains
is the wasm interpreter running the game's own code.

## Layout

```
host/     the console
  src/gfx.rs       framebuffer, primitives, blitting, palette, blending
  src/audio.rs     the sound chip (wavetables, noise, BLEP, filters, envelopes)
  src/cart.rs      cart loading, fuel limits, host API bindings, save states
  src/state.rs     save-state encoding and the wasm global-export patcher
  src/frontend.rs  backend-independent window logic: pacing, hotkeys, states, OSD
  src/backend_gl.rs, src/backend_minifb.rs   window backends
  src/post.rs      shaders (GLSL and CPU versions)
  src/audio_out.rs sound output (cpal) with drift-correcting resampling
  src/browser.rs   cart browser (shown when no cart is given)
  src/shell.rs     switches between the browser and a running cart
  src/bench.rs     `--bench`
sdk/      lumen-sdk crate (Rust bindings) + lumen.h (C bindings)
carts/    example carts: showcase, plasma, dodge, sixfold, loopbox, relay (Rust), wat/, c/
  sixfold/src/sim.rs     platformer rules and physics (native-testable)
  sixfold/src/levels.rs  stage maps (ASCII)
  sixfold/src/game.rs    sprites, rendering, menus (wasm only)
  relay/src/world.rs     decks, ray casting, collision, flow field (native-testable)
  relay/src/art.rs       procedural textures and sprites, fog baking
  relay/src/game.rs      player, enemies, weapons, renderer, HUD (wasm only)
```

Run the tests with `cargo test`. They cover:
* the rasterisation rules, blitting and blending, and pixel-exact output of
  the optimised drawing code;
* runtime failure modes (fuel exhaustion, out-of-bounds pointers, bad modes);
* save-state round trips;
* the sound chip: aliasing, filters, envelopes, and frame pacing;
* the frontend: pause, step, fast forward, save slots, mouse mapping
  through the letterbox, and the pointer grab (motion, Esc, pause).

## Not included (yet)

Gamepads (keyboard only for now). A `gilrs` backend would feed `HostInput` in
`frontend.rs` like the keyboard does.
