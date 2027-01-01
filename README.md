# Amigo

A small fantasy console written in Rust (`amigo-console` where the short name is
taken). Games ("carts") are WebAssembly
modules. **[Play the example carts in your browser](https://madadog.github.io/console/).**

The cart chooses its resolution and colour model, and can change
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

| Textured shapes under any transform | `rubble`: falling sand, rigid bodies and light in a cart |
|---|---|
| ![](docs/texture.png) | ![](docs/rubble.png) |

| 3D shapes with depth, lights and fog | `octave`: a dungeon in which every cell can be broken |
|---|---|
| ![](docs/octave-sporewood.png) | ![](docs/octave-cisterns.png) |

| `solids`: textured meshes on the graphics card, still at 480x270 |
|---|
| ![](docs/solids.png) |

| `topple`: get down a tower before it falls | and it does fall |
|---|---|
| ![](docs/topple-inside.png) | ![](docs/topple-falling.png) |

| `rubble3d`: falling sand in three dimensions | with halls ten times your height |
|---|---|
| ![](docs/rubble3d-boulder.png) | ![](docs/rubble3d-hall.png) |

![dodge](docs/dodge.png)

Carts can be made and changed in the console itself, in [the workshop](#the-workshop):

| Code, with what Rust says about it in place | Sprites |
|---|---|
| ![](docs/workshop-code.png) | ![](docs/workshop-sprites.png) |

| Maps | Sounds, and music |
|---|---|
| ![](docs/workshop-map.png) | ![](docs/workshop-sounds.png) |

## Features

* **Carts are plain `.wasm` files** (or `.wat` text, loaded as-is). You can
  write them in any language that targets wasm32: Rust (SDK included), C
  (header included), Zig, AssemblyScript, or hand-written WAT.
* **[A workshop](#the-workshop) for making carts:** a code editor, a sprite editor, a
  map editor, a sound editor and a tracker. With Rust installed, F5 builds the cart
  and runs it. A cart can carry its source, for others to open and change.
* **Any resolution from 16x16 to 1280x720**, switchable at runtime. Presets
  are in `amigo_sdk::res`. The window scales with letterboxing, and the mouse
  is mapped back to screen pixels.
* **Drawing:** pixels, lines, rects, rounded rects, circles, ellipses,
  triangles, and polygons (outline and filled), gradients, 4x4 fill patterns,
  clip, camera, and three built-in fonts (8x8, 5x7 and 3x5) with integer scaling.
* **3D:** triangles and stamped shapes with depth, 16 lights and fog, in the manner of
  OpenGL but drawn by the console, so that every machine shows the same. Or, in
  [GL mode](#gl-mode), drawn by the graphics card, for bigger scenes.
* **Images:** blit from cart memory at 1/2/4/8 bpp (palette indices) or
  32 bpp (RGBA), with sub-rects, scaling, flip X/Y and 90° rotation. Sprite
  sheets, tilemaps, and direct framebuffer read/write for software renderers.
* **Textured shapes:** images drawn through any 2D affine transform (rotate,
  scale, skew), polygons filled with a texture, and textured triangle meshes,
  each with a tint, optional smoothing, and every blend mode.
* **Sound:** an eight-channel chip. Each channel plays a wavetable (1–64
  samples), LFSR noise, or a lo-fi sample (8-bit, or packed to 4), through
  an ADSR envelope and a resonant low/high/band/notch filter, with stereo
  pan. The oscillators are band-limited (BLEP), so high notes don't alias.
* **Modular synthesis:** two LFOs, a second envelope, a step sequencer and a
  knob on every channel, with patch cords from them, from noise, or from
  other channels (FM, ring modulation, ducking) to pitch, phase, wave shape,
  level, pan, filter, overload and bit-crush. A worn tape echo that blurs
  into a room, for any channel to be sent to.
* **Input:** a 10-button virtual pad (keyboard or gamepad), raw keyboard, and mouse (position,
  buttons, presses and releases, wheel, a hideable pointer, and a pointer grab
  with raw motion for mouse-look).
* **Playing together:** in the browser, up to four people can play one cart by
  [opening a link](#playing-together). There is no server and nothing to set up.
* **Emulator comforts:** a pause menu, frame step, fast forward, four save-state
  slots per cart, and screen shaders (sharp pixels, scanlines, LCD grid, CRT).
* **Backends chosen at compile time:** an OpenGL window (miniquad) that scales
  on the GPU and runs the shaders as GLSL, and a software window (minifb).
* **Sandboxing:** carts are compiled to machine code by wasmtime, with a per-callback
  instruction budget, so a runaway loop halts the cart instead of hanging the console. Every
  memory access is bounds-checked. When a cart crashes, the console shows the
  error and the cart's last log lines on screen.
* **Developer workflow:** hot reload when the cart file changes (or press F5),
  PNG screenshots (F12), a perf overlay (F10), persistent save data, a
  headless mode for CI (scripted buttons and mouse, WAV capture), a
  benchmark, and a lint for carts' sound.

## Quick start

```sh
# Host. On Linux, sound needs the ALSA headers (libasound2-dev / alsa-lib-devel)
# and gamepads need the udev ones (libudev-dev / systemd-devel).
# The window needs X11 or Wayland and OpenGL 2.1+ at runtime.
cargo build --release

# Example carts (needs the wasm target once: rustup target add wasm32-unknown-unknown)
carts/build.sh

# Opens the list of carts on the current folder
target/release/amigo

# Or run a cart directly / browse another folder
target/release/amigo carts/out/showcase.wasm
target/release/amigo carts/out/dodge.wasm
target/release/amigo carts/out/sixfold.wasm
target/release/amigo carts/out/plasma.wasm
target/release/amigo carts/out/loopbox.wasm
target/release/amigo carts/out/relay.wasm
target/release/amigo carts/out/glean.wasm
target/release/amigo carts/out/rubble.wasm
target/release/amigo carts/out/octave.wasm
target/release/amigo carts/out/solids.wasm
target/release/amigo carts/out/topple.wasm
target/release/amigo carts/wat/bounce.wat
```

To make a cart of your own, start amigo, turn to MAKE with Tab, and press N.

### Backends and build features

| Feature | Default | What it adds |
|---|---|---|
| `gl` | yes | OpenGL window via miniquad. The screen is a texture on one quad, scaled on the GPU, with GLSL shaders and fullscreen (F11). |
| `minifb` | no | Software window via minifb. Scaling happens on the CPU; shaders run on the CPU at an integer scale of 3–4. |
| `audio` | yes | Sound output via cpal. |
| `gamepad` | yes | Gamepads via gilrs, in either window. |

Build any combination. With more than one window backend, `--backend gl` or
`--backend minifb` picks one (the default is the first in the table). For
example:

```sh
cargo build --release --no-default-features --features minifb        # software only, silent, no gamepads
cargo build --release --features minifb                              # both windows, with everything
cargo build --release --no-default-features                          # headless only
```

The console core does not know which backend runs it. A backend only turns
key, mouse, gamepad and window events into a `HostInput`, and shows the screen that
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
| The pause menu, and back | Esc |
| Freeze / resume | Ctrl+P or Pause |
| Step one frame (freezes first) | Ctrl+N |
| Fast forward ×4 | hold ` (backquote) |
| Save state to the current slot | F6 |
| Load state from the current slot | F7 |
| Next slot (1–4) | F8 |

A save state holds the cart's whole linear memory, every mutable wasm global,
the screen and draw state, input, the random seed and clock, and the sound
chip. Amigo reaches globals the cart doesn't export by adding them to the
module's export section when it loads the cart. States are files next to the cart
(`game.state1` … `game.state4`), keyed to a hash of the cart binary, so a
state from another build of the cart is refused rather than loaded wrong.
States from when the sound chip had four channels still load.
While fast-forwarding, sound plays one frame in four, so the pitch stays the
same.

### Replays

Every windowed run is recorded, so that a moment in it can be found and played
again exactly: to talk about a bug, or to see what a change does to it.

| Action | Keys |
|---|---|
| Mark this moment | Ctrl+B (a screenshot with F12 marks it too) |
| See which replay it is, and how far along | F10 |

The message says which one: `RUBBLE-7 MARK 2 AT 3:12.4`. Replays go to
`replays/rubble-7.replay` next to the cart, with a copy of the cart, so they
still play after it has been rebuilt. A mark also keeps the state the cart was in
(a megabyte or two for the bigger ones), so it can be gone to at once. Amigo keeps the last 30 of each cart, and
all with marks; delete those by hand. Runs under five seconds are only kept if
they have marks or the cart halted. `--no-record` turns it off.

The list of carts has them too, by cart and newest first: Tab goes there, and R goes
to those of the highlighted cart. The preview plays the first minute, sped up;
next to it are the length and the marks. Z or Enter watches one:

| Watching | Keys |
|---|---|
| 5 seconds back or on, 30 with Shift | left / right |
| The mark before / after | PgUp / PgDn |
| Start / end | Home / End |
| Slower / faster, from a quarter to 8 times | down / up |
| Pause | Space, or a click |
| Play on from here yourself | Enter |
| Back to the list, and again to go on | Esc |

![the list of replays](docs/replays.png)

![watching a replay](docs/watching.png)

The time line comes up when the mouse moves, and can be clicked and dragged. The
paler stretch of it is what amigo has looked at already, running ahead in the
background; going there is quick, and further on takes as long as the cart does.

From a shell:

```sh
amigo --replays carts                               # what there is, with marks
amigo --replay carts/out/replays/rubble-7.replay --from mark2      # watch it
amigo --replay R --headless --from 3:00 --until mark2 --sheet s.png  # 24 moments
amigo --replay R --headless --until 3:12.4 --screenshot shot.png --wav s.wav
amigo --replay R --headless new.wasm                # with another build
amigo --replay R --headless --video run.mp4 --shot-scale 3   # to show it around
amigo game.wasm --headless --record --mark-traces --frames 9000   # record a bot
```

`--video` needs ffmpeg, and makes a chapter of each mark. `--mark-traces` marks
each moment the cart traces a line, for carts that play by themselves.

A time is a frame (`900`), `3:12.4`, `62.5s` or `mark1`. In the window, pause,
step and fast forward work as ever; when the replay ends the game is paused, and
Ctrl+P plays on from there, as Enter does at any point. The save file is left alone.

A replay holds the random seed, the save file as it was, any states loaded, and
the input of each frame; that is all a cart ever gets to see. It also has a
hash of the screen for every second, so playing it back tells whether it went
the same way. With another build of the cart it does until something changes
what happens in the game. Adding `trace` calls changes nothing, which makes them
good for looking into a moment.

### The list of carts

Started without a cart file, amigo shows every `.wasm` and `.wat` file under the
current folder, or under the folder you pass, each with a picture of it. It looks up
to four levels deep, skipping hidden folders, `target` and `node_modules`. The
pictures are made by running each cart for two seconds in the background, with
saving turned off.

![the list of carts](docs/browser.png)

| Key | |
|---|---|
| Arrows, PgUp, PgDn, Home, End | Choose |
| Z or Enter, a double-click, or a click on the large picture | Play |
| E | Open its source in [the workshop](#the-workshop) |
| R | Its [replays](#replays), and back |
| / or Ctrl+F | Find by name. Esc shows everything again |
| Tab | The next page: carts, replays, sources, settings |
| F5 | Look through the folder again |
| Esc | Quit, or go on with the cart that is paused |

The settings are the volume, the shader, fullscreen, and whether runs are recorded.
They are kept in `amigo/settings.txt` where your system keeps such things
(`~/.config` on Linux, `Application Support` on a Mac, `%APPDATA%` on Windows),
with the cart that was played last, which is where the list opens.

Esc in a cart pauses it and opens a menu: go on, start again, save or load a state,
change the volume or the shader, open the cart in the workshop, or go to the list.
Esc again goes on where it stopped. From the list, choosing the paused cart goes on
with it, and choosing another one closes it.

![the pause menu](docs/overlay.png)

### The workshop

Everything a cart is made of can be written, drawn and composed in the console. The
tools work for everybody. Building the cart takes [Rust](https://rustup.rs): the
workshop finds it, says what is missing, and can add the WebAssembly target for you.

On the MAKE page, N makes a new cart: nothing but a moving circle, a platformer or a
shooter, each small enough to read through. E on any cart whose source is nearby
opens that, and so does `amigo --edit FOLDER`. F5 saves, builds and runs the cart, and
Esc comes back. A mistake is marked in the line it is in. If the cart halts while
it runs, the editor goes to the line where that happened.

| Tool | Keys | |
|---|---|---|
| Code | F1 | Colours, undo, find and replace, all files of the cart. Knows the SDK: it completes names, and explains the function that the caret is on |
| Sprites | F2 | Pen, line, box, oval, fill, and moving, flipping and turning a part. Several cells at once, and a preview that moves |
| Map | F3 | Stamps of one tile or many, boxes, fill, and any size up to 1024x1024 |
| Sounds | F4 | 32 sounds of twelve sliders each, and buttons that make up a coin, a jump, an explosion |
| Song | F4 again | A tracker: four tracks, patterns of 32 rows, played on the keys Z to M and Q to P |
| Cart | | The build, what Rust said, and sharing |

![the tracker](docs/workshop-song.png)

| Everywhere | | In the code | |
|---|---|---|---|
| F5 or Ctrl+R | Build and run | Ctrl+P | Another file, or a new one |
| Ctrl+B | Only build | Ctrl+F / Ctrl+H | Find / replace |
| Ctrl+S | Save (F5 and leaving do too) | Ctrl+E | The next mistake |
| Ctrl+Z / Ctrl+Y | Undo / redo | Ctrl+T | Tidy up with rustfmt |
| Esc | Back to the list | Ctrl+G | To where a name is declared |
| | | Ctrl+/ , Ctrl+D | Comment out, double the line |

A cart's source is an ordinary Cargo project, so any other editor works on it too, also
at the same time: what another program changes is loaded, and if both have changed
something, the other version is kept as `FILE.other`.

```
my-game/
  Cargo.toml
  src/lib.rs            the code
  assets/sprites.bmp    256 colours, for any paint program that keeps a palette
  assets/map.csv        as Tiled writes them, with tiles counted from 0
  assets/sounds.txt     sounds and music, as text
  sdk/                  a copy of the SDK, so that it builds anywhere, offline
  my-game.wasm          the cart
```

**Giving it to others.** The CART tool writes one `.wasm` into `share/`, which plays like
any other cart. If you choose so, `src/`, `assets/` and `Cargo.toml` are inside of it,
and whoever has it can press E to unpack and change it. That is safe to do with a
stranger's cart: only code and assets come out. Building Rust can run programs, through
build scripts and macros from other crates, so none of those are taken along. If
the cart used other crates, they are listed in `Cargo.theirs.toml`, for you to decide.

Headless (no window), for example in CI:

```sh
amigo carts/out/showcase.wasm --headless --frames 120 --hold RIGHT \
      --screenshot shot.png --shot-scale 3
```

`--at N:BUTTONS` (or `--at N-M:BUTTONS`, repeatable) presses buttons on
specific frames, so a headless run can step through menus or replay a recorded
input sequence. `--mouse N[-M]:X,Y[:LRM]` places the pointer (and holds mouse
buttons) on given frames, `--mouse-move N[-M]:DX,DY` moves it by DX,DY on
each of those frames (what a cart with a grabbed pointer reads), and
`--key N[-M]:KEYS` holds keyboard keys (`--key 10-90:W,SHIFT`). `--wav FILE`
records the sound. `--type N:TEXT` types into the list and the workshop, a letter a
frame.

```sh
amigo carts/out/sixfold.wasm --headless --frames 200 --at 10:A --at 60:RIGHT \
      --screenshot select.png --shot-scale 2
```

Without a cart, a headless run drives the list instead (it waits for every
picture first, so screenshots are repeatable). Pressing A there launches the
highlighted cart, so one run can go from the list into a game. With `--edit` it is in the workshop, where
F5 waits for the build.

Exit status is non-zero if the cart traps.

### Checking a cart's sound

The sound chip used to have four channels and no modulators. Carts made for
it sound the same to the bit, with one exception: calls to channels 4–7 did
nothing then, and are heard now. `--lint` looks for that, for mistakes, and
for work the chip could take over:

```sh
amigo --lint carts/out                  # every cart in a folder
amigo --lint game.wasm --frames 3600 --at 10:START --at 200-900:RIGHT,A
```

It reads the cart's code for imports the console doesn't have and for channel
numbers written out in calls. Then it plays the cart for 20 seconds, pressing
buttons at random, or those `--at` and the other options say, and listens to
its sound calls. It can only judge the parts of a game it gets to.

| | |
|---|---|
| error | The cart doesn't load, imports something that isn't there, or stops |
| warning | Calls to channels that used to be silent, or that don't exist; calls that were refused; modulators with no cord |
| hint | Slides, arpeggios, vibrato, fades and filter sweeps made with a call a frame, and which function would do it; effects that cut into a tune when there are channels free |

A hint is not a fault: the cart is fine as it is. Most carts get "nothing to
do". Exit status is non-zero only for errors.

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
| | | | Mark this moment in the replay | Ctrl+B |
| | | | Fast forward | hold ` |
| | | | Release a grabbed mouse, then open the pause menu (Esc again resumes) | Esc |
| | | | Quit | Ctrl+Q |

Carts see F1–F4; F5–F12, Pause and ` belong to the host.

#### Gamepads

Plug one in before or while amigo runs. All of them, and the keyboard, play the
same pad, and nothing has to be set up.

| Pad | Gamepad | Watching a replay |
|---|---|---|
| D-pad | D-pad or left stick | 5 seconds back or on, faster, slower |
| A / B | bottom / right button | Pause / back to the list |
| X / Y | left / top button | |
| Start / Select | Start / Select (Menu / View, Options / Create) | Play on from here (Start) |
| Esc: the pause menu | Guide (Xbox, PS, Home), or Start and Select together | Back to the list (Guide) |

The buttons go by place, so on a Nintendo pad A is the one marked B. In the
list, Select turns to the replays. As with Esc, Guide there quits when no cart is
running.

A cart gets a gamepad through `btn`, `btnp` and `buttons`, the same as the arrow
keys and Z, X, A, S. Carts that read the keyboard or the mouse themselves need
those as well: of the examples, LOOPBOX, RELAY and GLEAN.
The other host keys (save states, pause, shaders) are on the keyboard only.

## Example carts

`carts/` holds the examples, and [carts/README.md](carts/README.md)
describes each of them: how they play, their controls, how they are built
and what their tests cover.

| Cart | |
|---|---|
| `showcase`, `plasma`, `dodge` | Small demos of drawing, both colour modes, and a first game |
| `solids` | An island of textured meshes, on the graphics card or in software at the press of a button |
| [LOOPBOX](carts/README.md#loopbox-the-mouse-and-sound-demo) | A four-track step sequencer played with the mouse |
| [SIXFOLD](carts/README.md#sixfold-the-example-platformer) | A platformer with six characters and nine stages |
| [RELAY](carts/README.md#relay-the-example-shooter) | A first-person shooter |
| [GLEAN](carts/README.md#glean-the-example-roguelike) | An action roguelike about stacking skills and runes |
| [DREAMLOG](carts/README.md#dreamlog-the-example-adventure) | An adventure about a nightmare diary, in which rewriting the dream changes the place |
| [RUBBLE](carts/README.md#rubble-the-falling-sand-dungeon) | A falling-sand world of seven lands and the dungeons under them, where anything solid can be broken off and becomes a rigid body |
| [OCTAVE](carts/README.md#octave-the-dungeon-in-3d) | A 3D dungeon of seven floors, built of octahedra that can all be broken |
| [TOPPLE](carts/README.md#topple-down-before-it-falls) | Run, climb and swing down a tower on a floating island while it is being knocked down round you |
| [RUBBLE 3D](carts/README.md#rubble-3d-the-falling-sand-dungeon-from-inside) | RUBBLE seen from inside: from a village and seven lands, dig, burn and flood your way down seven layers made of a hundred million small voxels |
| `c/hello.c`, `wat/bounce.wat` | The same ABI from C and from raw WebAssembly text |

## In the browser

`web/` is the site at [madadog.github.io/console](https://madadog.github.io/console/),
with every example cart to play. There the browser runs the cart itself instead
of wasmtime. The screen, input and sound chip are the ones in `host/src`, compiled to
WebAssembly, so carts look and sound the same.

```sh
web/build.sh                              # builds carts too; needs clang and Node
python3 -m http.server -d web/dist        # then open http://localhost:8000
```

Saves are kept in the browser. Save states, replays, shaders and the instruction
budget are only in the desktop console. A function added to `host/src/cart.rs`
has to be added to `web/src/lib.rs` as well, and a new cart to
`web/site/carts.js`; the build fails if either is missing. Whatever lands on
`main` is published by `.github/workflows/pages.yml`.

### Playing together

Press **Play together** under a cart that allows it (RUBBLE and RUBBLE 3D so far), and send the
link to a friend. Whoever opens it joins the game that is on. The link works for as
long as your page is open, and it is your game: it is saved in your browser, and
ends when you close the page.

There is no server. The browsers talk to each other over WebRTC, and to find each
other they leave a note, sealed with the code in the link, on public relays: a few of
the [Nostr](https://nostr.com) network's and a few BitTorrent trackers.
[Trystero](https://github.com/dmotz/trystero) does that part, and
`web/trystero.sh` fetches it. A few things follow from this:

* Two networks that both hide their computers well (some offices, some mobile
  networks) can't be connected this way. That takes a relay for all of the traffic,
  a TURN server, and nobody lends those for free.
* Everyone with the link can find out the internet addresses of those who play.
* Four can play, the host among them. The host's computer sends each of the others
  up to 25 KB a second.

Everyone's browser runs the whole cart, and all that is sent is what each player
presses. The host says which presses belong to which frame, and never waits. Each
guest runs the frames as they come, so their own presses take a trip there and back,
and a frame or two more, before they count. A cart can show what they will do before
that; RUBBLE does. Whoever joins gets a copy of the
cart's memory as it is at that moment, packed, about a megabyte for RUBBLE. Once a
second the copies are compared, and one that has gone another way is replaced.

Packets get lost, and waiting for one to be sent again takes longer than anything
else. So everything goes out five times over in as many frames, on a channel that
waits for nothing, and once more on one that loses nothing. How many frames a guest
keeps in hand goes by how unevenly the last few hundred came.

A cart needs a little for this: see [the calls](#playing-together-1). All of it is in
`web/site/together.js`, and `web/site/link.js` finds the others.
`web/together-check.mjs` tries it with real browsers and the real relays, which
`.github/workflows/together.yml` does whenever these files change.

## Writing a cart in Rust

[The workshop](#the-workshop) sets all of this up. By hand:

```toml
# Cargo.toml
[lib]
crate-type = ["cdylib"]

[dependencies]
amigo-sdk = { path = "../amigo/sdk" }
```

```rust
use amigo_sdk::*;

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
* `Image`, a helper for blits, sprite sheets and textured shapes
* `include_sheet!`, `include_map!` and `include_tunes!`, which build in what the workshop
  makes: `static SPRITES: Image = include_sheet!("../assets/sprites.bmp");`, then
  `SPRITES.use_as_sheet(8, 8)`, `LEVEL.draw(-cam_x, 0)`, `LEVEL.at(x, y)`,
  `TUNES.play("jump")`. `Music` plays the song. `include_palette!` takes the colours of
  a `.bmp`, for a cart with a palette of its own
* `Xform`, 2D affine transforms: `Xform::translate(-8.0, -8.0).rotate(a).then_translate(x, y)`
* `rgba`/`hex` colour helpers
* `math::sin`/`cos`, which work without libm
* a panic hook that sends panic messages to the error screen

The SDK is `no_std` if you turn off its `std` feature.

Other languages: `sdk/amigo.h` (with `carts/c/hello.c`) and
`carts/wat/bounce.wat` show the same ABI from C and raw WAT.

## Cart ABI

A cart exports `memory`, plus `update` and/or `draw`. Two more exports are
optional: `init`, which runs once, and `_initialize`, which runs before `init`.
Every frame the console calls `update()` and then `draw()` at the target FPS
(default 60). Imports come from module `"amigo"`; carts
built when the console was called Lumen import from `"lumen"`, which works too. All parameters are `i32`
unless noted. Pointers are offsets into the cart's memory.

**Colour values** are `u32`. In indexed mode only the low byte counts (a
palette index). In RGBA mode the value is `0xRRGGBBAA`, composited with the
current blend mode.

### System
| Function | Notes |
|---|---|
| `set_mode(w, h, mode) -> i32` | `mode` 0 = indexed, 1 = RGBA, 2 = RGBA with [3D on the graphics card](#gl-mode). Size from 16x16 to 1280x720. Clears the screen and resets draw state. Returns -1 if rejected. |
| `width()`, `height()`, `color_mode()` | |
| `set_fps(fps)` | 1–240 |
| `time() -> f64`, `frame() -> i32` | Deterministic game time (advances 1/fps each frame) |
| `random() -> i32` | Seeded xorshift |
| `trace(ptr, len)` | Log line (stderr and error screen) |
| `save(ptr, len) -> i32`, `load(ptr, cap) -> i32` | Up to 64 KiB in `<cart>.sav`. `load` returns bytes read, or -1 if there is no save |
| `quit()` | |

### Playing together
By a link, [in the browser](#in-the-browser). On the desktop everyone is alone:
`net_seats` is always 0. In Rust these are in `amigo_sdk::net`.

| Function | Notes |
|---|---|
| `net_open(open)` | Whether others may join now. Say so in every `update`. While it is 0, those who came wait, and the cart plays alone |
| `net_seats() -> i32` | Who is here, one bit for each seat from 0, the host's, to 3. Bit 8 means that somebody is on their way. 0 while playing alone |
| `net_me() -> i32` | The seat of whoever is at this computer |
| `net_token(seat) -> i32` | A number that stays the same when somebody comes back |
| `net_send(ptr, len) -> i32` | Sends up to 64 bytes to everyone, this player too. -1 if that is not possible |
| `net_read(seat, ptr, cap) -> i32` | What came from a seat for this frame, one packet after the other. Returns how many bytes. Give it room for 2000 |
| `net_pending() -> i32` | How many of the packets this player sent haven't come back yet |
| `net_spare() -> i32` | How much of this computer's time is left over, in percent. Only for what is shown on it |
| `net_open(2)` | The same as 1, for carts with too much memory to copy: see below |
| `net_hand(kind, ptr, len)` | `kind` 0: what whoever joins should get ready first. `kind` 1: all the rest they need, when bit 9 of `net_seats` asks for it |
| `net_take(ptr, cap) -> i32` | What `net_hand` was given on the host's computer. Returns how many bytes, or 0 |
| `net_ready()` | What was taken last is done |
| `net_check(hash)` | A number made of what everyone shares, now and then, to tell whether the copies still agree |

While `net_seats` isn't 0, `update` has to do the same on every computer, so it may
only go by what `net_read` returns: no buttons, no `random`, no `time`. A cart sends
what is pressed, and acts on it when it comes back. What only one player sees, like
the camera, can go by anything. To answer to a key at once, a cart can keep the last
`net_pending` packets, work out from a copy of its state where they lead, and draw
that. When somebody joins, their cart goes on with a
copy of the host's memory, and `net_me` says something else than it did a frame ago.

A cart that needs hundreds of megabytes can't be copied like that. RUBBLE 3D says
`net_open(2)` instead, and with `net_hand(0, ..)` from which seed its world is made.
Whoever joins makes the same world, and says `net_ready`. Then bit 9 of `net_seats`
is set for one frame, the same for everyone, and the host hands over with
`net_hand(1, ..)` what is different from how it was made. In that frame all the
others put their game down and take it up again from the same bytes, so that
everyone goes on from the very same state.

Packets come from other people's computers, so check what is in them. `save` does
nothing for guests.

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
| `font(id, scale)` | 0 = 8x8, 1 = 3x5 micro (capitals only), 2 = 5x7 |

### Primitives
`pset`, `pget` (screen coordinates), `line`, `rect`, `rectfill`, `rrect`,
`rrectfill` (with radius), `circ`, `circfill`, `ellipse`, `ellipsefill`,
`points(ptr, n)` (many `x y c` triples of `i32` in one call, for particles),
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
| `blit_xf(ptr, bpp, stride, sx, sy, sw, sh, m, tint, flags)` | Sub-rect under an affine transform |
| `tex_poly(ptr, bpp, w, h, pts, n, m, tint, flags)` | A polygon cut out of an image, then transformed |
| `tex_tris(ptr, bpp, w, h, verts, n, tint, flags)` | Textured triangles |
| `sheet(ptr, bpp, w, h, cw, ch)` | Sets the sprite sheet, cut into `cw`x`ch` cells. Its memory must stay valid |
| `spr(n, x, y, flags)`, `spr_ex(n, x, y, cells_w, cells_h, scale, flags)` | |
| `map(ptr, map_w, mx, my, mw, mh, dx, dy, empty)` | Byte tilemap drawn with the sheet. Tiles equal to `empty` are skipped |
| `lightmap(rgb, fade, out, w, h, ambient)` | Spreads light through a coarse grid; see below |
| `fb_write(ptr)`, `fb_read(ptr)` | Raw screen copy: `w*h` indices, or `w*h*4` R,G,B,A bytes |

`bpp` can be 1, 2, 4, or 8 (palette indices, packed MSB-first) or 32 (R,G,B,A
bytes). The flags are `FLIP_X = 1`, `FLIP_Y = 2`, and `ROT_90 = 4` (clockwise).

`blit_xf`, `tex_poly` and `tex_tris` draw **textured shapes**. `m` points to six `f32`s
`a b c d tx ty`, which send an image position `(u, v)` to the screen position
`(a*u + c*v + tx, b*u + d*v + ty)`. For `tex_poly`, `pts` is `n` points
(pairs of `f32`) in image pixels; for `tex_tris`, `verts` is `n` vertices
`x y u v`, three to a triangle. `tint` is 0xRRGGBBAA and multiplies every pixel
(`0xFFFFFFFF` leaves the image alone). Two more flags apply here:
`TEX_LINEAR = 8` smooths between pixels, and `TEX_REPEAT = 16` tiles the
image instead of ending it at its edges. Shapes follow the camera, clip and
blend mode, and ones that share an edge neither overlap nor leave a gap.

`lightmap` does the slow part of **lighting** a scene. `rgb` is a `w`x`h` grid
of three `f32`s, the light each cell gives off, and `fade` one `f32` per cell,
the share of light that a step into it leaves: about 0.9 for air, less for
walls. The light that reaches each cell is added to `ambient` (0xRRGGBB) and
written to `out` as RGBA pixels, to be stretched over the screen with `blit_xf`,
`TEX_LINEAR` and multiply blending. RUBBLE lights its dungeon this way.

**3D.** The console draws solid shapes that hide one another. It works the way
OpenGL does: set a view, a model matrix, lights and fog, then hand over
triangles. Unless a cart asks for [GL mode](#gl-mode), it is not done on the graphics card, so a frame is the same to the bit
in a window, on a web page, in a replay and in a test, and 3D mixes with every
other drawing function. All of it starts afresh with every frame.

| Function | |
|---|---|
| `d3_view(m)` | Where the eye is and through what lens: a 4x4 matrix, `projection * eye` |
| `d3_model(m)` | Where the next shapes stand |
| `d3_light(i, x, y, z, reach, rgb, power)` | Lamp `i` of 16; with a `reach` of 0 it is a sun, and `x y z` points towards it |
| `d3_ambient(sky, ground)` | The light from above and from below, 0xRRGGBB |
| `d3_fog(rgb, near, far)` | What the distance fades to |
| `d3_clear()` | Forgets the depths, so that what comes next is in front |
| `d3_tris(ptr, bpp, w, h, corners, n, tint, flags)` | Triangles: `x y z u v rgba` for each corner. `ptr` is an image, or 0 for plain colour |
| `d3_shapes(shape, stamps, n, flags)` | One shape many times over |
| `d3_image(ptr, bpp, w, h, version)` | The image that the meshes after it are cut out of; `bpp` 0 is none |
| `d3_mesh(corners, n, version, places, count, flags)` | Triangles that stay the same for many frames, at `count` places. `places` is 0 for one copy as it is |

Matrices are 16 `f32`s, column by column, as in OpenGL. Space is right-handed, and
a face is seen from the side on which its corners go round anticlockwise.
`d3_shapes` is for worlds made of cells: a shape has up to 64 corners and 32
flat faces, and each stamp is `x y z size faces rgba`, where `faces` has a bit
for every face that is to be drawn. The SDK's `d3` module has a cube, an
octahedron and the cell that OCTAVE is built of, and the matrices. The flags are `UNLIT = 32`,
`NO_FOG = 64`, `TWO_SIDED = 128`, `GHOST = 256` (is hidden, but hides nothing: for
see-through things, drawn last), `ON_TOP = 512`, `DAYLIT = 1024`, and `TEX_LINEAR` and `TEX_REPEAT`.
`DAYLIT` is for light that was worked out beforehand under an open sky: alpha says
how much of a corner's light comes from outside, ambient light and suns count for that
much, and the rest is there at night as well.
In indexed mode colours are matched to the palette with a dither.

A mesh has the corners of `d3_tris`, and each of its places is 12 `f32`s, where the
three axes and the middle go, and an `rgba` that tints it.

#### GL mode
`set_mode(w, h, 2)`, `Mode::Gl` in the SDK, is an RGBA screen on which the graphics
card draws the 3D. The screen is as small as ever, 1280x720 at most, and everything
else works as in RGBA mode: 2D goes under and over the 3D, and every blend mode,
`pget` and screenshots see all of it.

What stays the same for many frames is kept on the card. It goes by `version`: when
the corners of a mesh or the pixels of an image change, or others take their place in
memory, pass another number (`d3::fresh()` has a new one each time). With 0
nothing is kept. There is nothing to free, and since all of it is still in the cart's
memory, save states and replays work as ever.

Taking the screen to the card and back costs a little, so draw all the 3D
in one go, with 2D before and after it but not in between.

What GL mode can't promise:

* **The same pixels everywhere.** Cards round differently, and light is worked out
  for each pixel rather than each corner or face, so lamps look smoother than in
  software. A cart shouldn't decide anything by `pget` or `fb_read` of 3D, or
  its replays go astray.
* **That there is a card.** Headless runs (so also `--video` and tests), the
  pictures in the list of carts, the `minifb` window, OpenGL older than 3 and browsers
  without WebGL 2 draw the same calls in software: the same picture but for
  those details, and slower for big scenes. Carts aren't told. The overlay (F10)
  says `GL`, or `GL (IN SOFTWARE)`.
* **That a replay looked the same to the pixel.** For frames with 3D in this mode, replays
  compare what the cart asked to have drawn in 3D, not the pixels. They still notice
  when a game goes another way, but not a change in 2D alone.

RGBA and indexed mode are as they were, to the bit.

How images combine with the two screen modes:
* Indexed images on an RGBA screen are drawn through the palette.
* RGBA images on an indexed screen are matched to the nearest palette colour,
  with ordered-dithered alpha.

### Input
`btn(i)`, `btnp(i)` (pressed this frame), and `buttons()` (bitmask) read the
pad. Button indices: 0 left, 1 right, 2 up, 3 down, 4 A, 5 B, 6 X, 7 Y,
8 start, 9 select.

`key(k)` and `keyp(k)` read the keyboard. Letters and digits use uppercase
ASCII; other keys use the codes in `amigo_sdk::keys`.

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
Esc opens the pause menu as usual. Pausing the console (Ctrl+P) and minimising
the window also let go of the pointer. minifb can't hold the pointer, so
there the grab only hides it, and motion comes from its movement over the
window.

### Sound
Eight channels, 0–7, mixed in stereo at 48 kHz. Each plays a wavetable, noise
or a sample. These ten functions are enough for a whole game:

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

The mix has room for about four channels at full volume; past that it squashes
them together. With more, turn them down.

Wavetables are played as a staircase, so a 2-sample table is a true square
wave. Each step is corrected with a band-limited step (a 32-tap
Kaiser-windowed sinc), which removes the aliasing a naive oscillator makes: a
3.3 kHz square aliases at -13 dB without it and -99 dB with it. The filter is
a state-variable filter (Simper's form) that stays stable when swept. The
Rust SDK adds `snd::note(ch, midi)`, `snd::note_hz` and ready-made waves in
`snd::waves`.

#### Notes and channels

| Function | Notes |
|---|---|
| `snd_on_for(ch, secs: f32)` | Note on that lets go by itself: a sound effect in one call |
| `snd_glide(ch, secs: f32)` | Pitch takes this long to reach a new `snd_freq`. 0 jumps |
| `snd_shape(ch, s: f32)` | Bend the wave, -1 to 1: pulse width on a square, triangle to saw |
| `snd_dirt(ch, drive: f32, crush: f32)` | Overload, and fewer, coarser samples, 0–1 each; both before the filter |
| `snd_busy(ch) -> i32` | 1 while the channel sounds, its release included: for finding a free one |
| `snd_meter(ch) -> f32` | The loudest it got last frame, 0 to about 1, for things on screen that move with sound |
| `snd_reset(ch)` | Back to how it is at boot, without a click. -1 does every channel and the echo |

#### Samples

| Function | Notes |
|---|---|
| `snd_sample(slot, ptr, len, format) -> i32` | Copy a mono sample from cart memory into slot 0–63. Format 0 is signed 8-bit; 1 is 4-bit IMA ADPCM (low half first, no header). `len` is in bytes, and 0 empties the slot |
| `snd_pcm(ch, slot, cycle: f32, flags) -> i32` | Play a slot. Flags: 1 smooth, 2 loop, 4 loop there and back, 8 reversed |
| `snd_loop(ch, from, to)` | Loop from one sample to just before another, after `snd_pcm` |
| `snd_offset(ch, at)` | The sample that notes start from, after `snd_pcm` |

All slots share 512 KiB, which is a minute and a half at 11 kHz packed. `cycle`
is how many samples make one cycle of the sound, so that `snd_freq` means its
pitch; with 1, `snd_freq` is the speed in samples per second. Without the
smooth flag samples are held, with the crunch that has.

#### Modulators and cords

`snd_patch(ch, src, dst, amount: f32) -> i32` plugs a cord into a channel:
what the source does, times `amount`, moves the destination. A channel takes
eight cords. The same cord again changes its amount, and 0 pulls it out.

| From | | |
|---|---|---|
| 0, 1 | LFO A, LFO B | `snd_lfo(ch, which, shape, hz: f32, start: f32)`: shape 0 sine, 1 triangle, 2 rise, 3 fall, 4 square, 5 random steps, 6 random drift. A note starts it at `start` (0–1); negative lets it run |
| 2, 3 | Envelope, second envelope | `snd_env2(ch, a, d, s, r: f32)`, in step with the first |
| 4 | Sequencer | `snd_seq(ch, ptr, len, hz: f32, flags) -> i32`: up to 32 signed bytes, in semitones; flags 1 loop, 2 strike the envelopes on each step. -128 is a rest |
| 5 | Knob | `snd_knob(ch, v: f32)`, -1 to 1, smoothed: one number from the game for all that hangs on it |
| 6 | Pitch | octaves above middle C |
| 7, 8 | Random, noise | a new number for each note; white noise |
| 16–23 | Channel 0–7's sound | for FM and ring modulation; its volume and pan don't count |
| 24–31 | Channel 0–7's envelope | for ducking |

| To | | To | |
|---|---|---|---|
| 0 | Pitch, in octaves | 6 | Cutoff, in octaves |
| 1 | Phase, in cycles: FM | 7 | Resonance |
| 2 | Wave shape | 8 | Overload |
| 3 | Level, multiplied by 1 plus this | 9 | Crush |
| 4 | Ring: multiplied by the source | 10 | Echo send |
| 5 | Pan | 11 | LFO A's speed, in octaves |

A source can be two, one times the other: `a | (b + 1) << 8`. In Rust all of
these have names:

```rust
snd::lfo(2, 0, snd::SINE, 5.0, 0.0);
snd::env2(2, 0.8, 0.0, 1.0, 0.2);
// A vibrato of a third of a semitone that comes in late, as a singer's does.
snd::patch(2, snd::LFO_A.times(snd::ENV2), snd::TO_PITCH, 0.3 / 12.0);
// A bell: channel 6, unheard, pushes channel 7 about.
snd::vol(6, 0.0);
snd::patch(7, snd::channel(6), snd::TO_PHASE, 0.3);
```

#### Echo

`snd_echo(time, feedback, tone, wobble, smear: f32)` sets the one tape echo,
and `snd_send(ch, amount: f32)` how much of a channel goes to it. `time` is
up to 1.3 s, and slides when it is changed, as a motor would. `feedback` past
1 howls but stays bounded. `tone` (Hz) is what each repeat loses the sound
above; `wobble` (0–1) wears out the motor; `smear` (0–1) blurs the repeats
into a room.

Anything out of range is clamped or refused (`-1`), and never stops the
console. A pointer outside the cart's memory stops the cart, as everywhere.

## Default palette

| Index | Contents |
|---|---|
| 0–15 | Amigo's base palette: black, navy, purple, wine, red, orange, yellow, cream, lime, green, teal, blue, sky, grey, slate, pink |
| 16–231 | 6x6x6 colour cube (`col::cube(r, g, b)`) |
| 232–255 | 24-step grey ramp |

## Performance

`amigo --bench` times every drawing primitive in both colour modes, and with a
cart file or folder also times whole carts per frame:

```sh
target/release/amigo --bench              # all primitives
target/release/amigo --bench spr          # only names containing "spr"
target/release/amigo --bench carts/out    # primitives, then every cart
target/release/amigo --bench sound        # a frame of the sound chip
target/release/amigo --bench cart topple.wasm --frames 1500 --seed 2   # one cart, for longer
```

Of a cart it gives the mean frame, the mean of the slowest hundredth, which are the
hitches one feels, and what `update` and `draw` took. Carts in [GL mode](#gl-mode) get a second
line, timed with a graphics card that does nothing: what is left for the processor
when there is a card.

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

* Textured shapes that are only moved and scaled are drawn a row at a time.
  Smoothed ones mix the two texel rows once per texel column, and rows blend
  eight pixels at once when they are all opaque or all clear.

* 3D shapes work out each corner once per stamp, leave out faces that look away
  before anything else, and light a face once, at its middle. A thousand stamps of
  a cell take about 0.3 ms.
* Textured 3D triangles are filled eight pixels at a time, and eight that are all hidden
  are passed over at once. Those too small to cover the middle of a pixel are left out
  before they are lit. TOPPLE's 3D takes about half as long in software for it.

With those rows and `lightmap`, drawing a frame of RUBBLE went from 4.3 ms to
1.25 ms. `--headless` prints the time a cart spends in `update` and `draw`.

Sound is made in the same thread. A 60 Hz frame of it takes 30 µs in silence,
0.13 ms with four plain channels, 0.26 ms with eight, and 0.7 ms with eight
that all have filters, modulators, cords and echo. Every channel with all of
its eight cords, FM, overload and crush at once comes to about 1 ms.

A full SIXFOLD gameplay frame went from 527 µs to 389 µs. Most of what remains
was the wasm interpreter running the game's own code. Now that carts are compiled to
machine code, RUBBLE's `update` takes a ninth of the time it did, and TOPPLE's a fifth.

Compiling happens when a cart is loaded: RUBBLE, at 3.4 MB by far the largest, takes about
1.5 s on four cores, TOPPLE 0.3 s, small ones a few hundredths. Starting the same cart again
in the same session doesn't compile it again. With `--store-compiled` compiled carts are
also kept on disk (in wasmtime's cache folder, `~/.cache/wasmtime` on Linux, which it keeps
to a limited size and which can be deleted at any time), and then RUBBLE starts in
under 0.1 s the second time. It is off unless asked for.

## Layout

```
host/     the console
  src/gfx.rs       framebuffer, primitives, blitting, palette, blending
  src/gfx/tex.rs   textured shapes: affine blits, polygons, triangles
  src/gfx/d3.rs    3D: depth, lights, fog, triangles, stamped shapes and meshes
  src/gfx/card.rs  the same on a graphics card: what is kept there, and the shaders
  src/card_gl.rs   the card of the gl window; web/site/card.js is that of a browser
  src/audio.rs     the sound chip (wavetables, noise, BLEP, filters, the mix)
  src/audio/modular.rs   envelopes, LFOs, the sequencer, patch cords
  src/audio/pcm.rs       sample slots and their playback
  src/audio/echo.rs      the tape echo
  src/lint.rs      `--lint`
  src/cart.rs      cart loading, fuel limits, host API bindings, save states
  src/replay.rs    recording runs and playing them back
  src/watch.rs     the time line of a replay in the window
  src/video.rs     `--video`
  src/state.rs     save-state encoding and the wasm global-export patcher
  src/gamepad.rs   gamepads (gilrs) as the virtual pad
  src/frontend.rs  backend-independent window logic: pacing, hotkeys, states, OSD
  src/backend_gl.rs, src/backend_minifb.rs   window backends
  src/post.rs      shaders (GLSL and CPU versions)
  src/audio_out.rs sound output (cpal) with drift-correcting resampling
  src/browser.rs   the list of carts, replays, sources and settings
  src/menu.rs      the pause menu
  src/settings.rs  what the player has set
  src/ui.rs        buttons, text fields and the clipboard, for the console's own screens
  src/shell.rs     switches between the list, a running cart, its menu and the workshop
  src/studio/      the workshop
    cargo.rs       finding Rust, building, and what it says
    project.rs     making carts, finding their sources, packing them into carts
    code.rs, text.rs, rust.rs   the editor, its undo, and what it knows of Rust and the SDK
    paint.rs, tiles.rs, sound.rs   the other tools; sheet.rs and tunes_file.rs write their files
  templates/       what new carts start from
  src/bench.rs     `--bench`
sdk/      amigo-sdk crate (Rust bindings) + amigo.h (C bindings)
  src/assets.rs, src/tunes.rs   read sheets, maps and sounds, for carts and the workshop
carts/    example carts: showcase, plasma, dodge, sixfold, loopbox, relay, glean, dreamlog, rubble, octave, solids, topple, rubble3d (Rust), wat/, c/
  README.md              what each cart is and how it plays
  sixfold/src/sim.rs     platformer rules and physics (native-testable)
  sixfold/src/levels.rs  stage maps (ASCII)
  sixfold/src/game.rs    sprites, rendering, menus (wasm only)
  relay/src/world.rs     decks, ray casting, collision, flow field (native-testable)
  relay/src/art.rs       procedural textures and sprites, fog baking
  relay/src/game.rs      player, enemies, weapons, renderer, HUD (wasm only)
  rubble/src/cells.rs    materials and the falling-sand grid (native-testable)
  rubble/src/world.rs    chunk streaming, rigid bodies, breaking (native-testable)
  rubble/src/chains.rs   chains and bridges made of joined links
  rubble/src/bot.rs      the bot of the title's demo and the balance tests
  rubble/src/party.rs    several players in one run, with `wire.rs` and `together.rs`
  rubble/src/relics.rs   relics that change the rules, won in `trial.rs`
  rubble/src/specials.rs how each class's special grows with levels
  rubble/src/atlas.rs    where everything in RUBBLE's world is
  rubble/src/lands.rs    the open country on top
  rubble/src/ragdoll.rs  bodies gone limp
  rubble/src/save.rs     what is kept of a run, as bytes, with `keep.rs`
  octave/src/cells.rs    the lattice of octahedra, and what pours in it (native-testable)
  octave/src/bodies.rs   what has broken off and falls
  octave/src/run.rs      the rules of the game, with `foes.rs`, `hero.rs`, `items.rs`
  octave/src/scene.rs    draws it with the 3D functions (wasm only)
  topple/src/loads.rs    what bears what in a tower, and when it gives way (native-testable)
  topple/src/shapes.rs   the thirty forms a cell can have: cubes, ramps, wedges, posts
  topple/src/legs.rs     running, wall runs, ledges, slides, gliding and the hook
  topple/src/scene.rs    draws it in GL mode, with `mesh.rs` and `art.rs` (wasm only)
  rubble3d/src/cells.rs  a hundred million voxels: what pours, floats, burns and eats (native-testable)
  rubble3d/src/bodies.rs what comes loose: rigid bodies made of voxels, which break and settle
  rubble3d/src/gen.rs    makes the layers, a bit each frame
  rubble3d/src/scene.rs  draws it in GL mode, with `mesh.rs`, `light.rs` and `figure.rs` (wasm only)
```

Run the tests with `cargo test`. They cover:
* the rasterisation rules, blitting and blending, and pixel-exact output of
  the optimised drawing code;
* GL mode: what is sent to a card and when, and that the console draws when there is
  none. A test that compares a real card's pictures with the console's needs a
  window, so it is asked for by name: `cargo test on_the_card -- --ignored`
  (on a machine without a screen, put `xvfb-run` in front);
* runtime failure modes (fuel exhaustion, out-of-bounds pointers, bad modes);
* save-state round trips, with the whole sound chip going, and states from
  when it had four channels;
* the sound chip: aliasing, filters, envelopes, samples, modulators, cords,
  the echo, and frame pacing; four-channel carts against hashes of the old
  chip's output; and carts that call everything with nonsense;
* what `--lint` finds, and what it leaves alone;
* replays: that they run as the game did, cut short or not, from the start or from
  any place one goes to, and which are kept;
* the frontend: pause, step, fast forward, save slots, mouse mapping
  through the letterbox, and the pointer grab (motion, Esc, pause);
* the workshop: that every template builds, undo, that files are written as they are
  read, that a stranger's cart brings nothing that runs, and going in and out of it;
* gamepads: which button is which, the stick, playing beside the keyboard, and
  going along a replay. What gilrs reads from a real pad is not covered.

## Licence

Amigo is licensed under either of the [MIT licence](LICENSE-MIT) or the
[Apache License, Version 2.0](LICENSE-APACHE), at your option.
