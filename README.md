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
* **Input:** a 10-button virtual pad, raw keyboard, and mouse (position,
  buttons, wheel).
* **Sandboxing:** the wasmi interpreter with a per-callback instruction budget,
  so a runaway loop halts the cart instead of hanging the console. Every
  memory access is bounds-checked. When a cart crashes, the console shows the
  error and the cart's last log lines on screen.
* **Developer workflow:** hot reload when the cart file changes (or press F5),
  PNG screenshots (F12), a perf overlay (F10), persistent save data, and a
  headless mode for CI and screenshots.

## Quick start

```sh
# Host (needs X11 or Wayland at runtime for the window)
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
target/release/lumen carts/wat/bounce.wat
```

### Cart browser

Started without a cart file, lumen opens a browser that lists every `.wasm`
and `.wat` file under the current folder, or under the folder you pass, grouped
by folder. It looks up to four levels deep, skipping hidden folders, `target`
and `node_modules`. The highlighted cart shows a live preview, with its
resolution and colour mode. Previews are made by running each cart for two
seconds in the background, with saving turned off.

Arrow keys choose a cart; Z or Enter plays it, and so does a double-click or a
click on the preview. Esc in a cart returns to the list, and Esc in the list
quits. F5 rescans the folder.

![cart browser](docs/browser.png)

Headless (no window), for example in CI:

```sh
lumen carts/out/showcase.wasm --headless --frames 120 --hold RIGHT \
      --screenshot shot.png --shot-scale 3
```

`--at N:BUTTONS` (or `--at N-M:BUTTONS`, repeatable) presses buttons on
specific frames, so a headless run can step through menus or replay a recorded
input sequence:

```sh
lumen carts/out/sixfold.wasm --headless --frames 200 --at 10:A --at 60:RIGHT \
      --screenshot select.png --shot-scale 2
```

Without a cart, a headless run drives the browser instead (it waits for every
preview first, so screenshots are repeatable). Pressing A there launches the
highlighted cart, so one run can go from the browser into a game.

Exit status is non-zero if the cart traps. Build without the window
dependency using `cargo build --no-default-features`.

### Controls

| Pad | Keys | | Host | Keys |
|---|---|---|---|---|
| D-pad | arrows | | Reload cart, or rescan | F5 |
| A / B | Z or Space / X | | Perf overlay | F10 |
| X / Y | A / S | | Screenshot | F12 |
| Start / Select | Enter / Tab | | Back to browser | Esc |
| | | | Quit | Ctrl+Q |

## SIXFOLD: the example platformer

`carts/sixfold` is a complete game: a platformer with six playable characters,
each with a different way of moving. It has three stages, five gems per stage,
checkpoints, best times, and a save file.

| | |
|---|---|
| ![](docs/sixfold-title.png) | ![](docs/sixfold-select.png) |
| ![](docs/sixfold-cavern.png) | ![](docs/sixfold-skyway.png) |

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

**Level design rule:** every runner can finish every stage using only run and
jump. The specials reach the gems: each gem is placed for one or two
particular runners, so collecting all 15 takes several characters.

The game rules (`sim.rs`) are plain Rust with no console calls, so they also
build natively and are tested:

```sh
cd carts && cargo test -p sixfold --release --target x86_64-unknown-linux-gnu
```

The tests:
* measure each runner's jump height;
* run a simple bot (run right, jump at walls, gaps and spikes) through every
  stage with every runner, with zero deaths allowed;
* replay a scripted input proof that some runner can reach each of the 15 gems;
* check that each character select demo actually shows that runner's move.

Run the ignored `bot_replay` test with `BOT=level,char` to export the bot's
run as `--at` arguments, then replay it through the real cart.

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

`mouse_x()`, `mouse_y()`, `mouse_buttons()` (1 left, 2 right, 4 middle), and
`mouse_wheel()` read the mouse.

## Default palette

| Index | Contents |
|---|---|
| 0–15 | Lumen's base palette: black, navy, purple, wine, red, orange, yellow, cream, lime, green, teal, blue, sky, grey, slate, pink |
| 16–231 | 6x6x6 colour cube (`col::cube(r, g, b)`) |
| 232–255 | 24-step grey ramp |

## Layout

```
host/     the console (wasmi runtime, video chip, minifb window, headless runner)
  src/gfx.rs    framebuffer, primitives, blitting, palette, blending
  src/cart.rs   cart loading, fuel limits, host API bindings
  src/window.rs desktop frontend
  src/browser.rs cart browser (shown when no cart is given)
  src/shell.rs  switches between the browser and a running cart
sdk/      lumen-sdk crate (Rust bindings) + lumen.h (C bindings)
carts/    example carts: showcase, plasma, dodge, sixfold (Rust), wat/, c/
  sixfold/src/sim.rs     platformer rules and physics (native-testable)
  sixfold/src/levels.rs  stage maps (ASCII)
  sixfold/src/game.rs    sprites, rendering, menus (wasm only)
```

Run the tests with `cargo test`. They cover the rasterisation rules, blitting,
blending, and runtime failure modes (fuel exhaustion, out-of-bounds pointers,
bad modes).

## Not included (yet)

Audio, gamepads (keyboard only for now), and fullscreen toggling. The window
uses `minifb`; a `gilrs` gamepad backend or a `cpal` sound chip would slot in
alongside `window.rs`.
