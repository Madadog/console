# Example carts

The carts that come with [Amigo](../README.md). Each is a small crate (or a
single file) that builds to a WebAssembly module.

| Cart | |
|---|---|
| `showcase/` | Every drawing function, in every resolution, in both colour modes |
| `plasma/` | One effect two ways: per-pixel RGBA with additive glows, and indexed palette cycling |
| `solids/` | Textured meshes, lamps and fog in GL mode, and the same in software to compare |
| `dodge/` | A small complete game in indexed 160x144: sprites, a tilemap, fill patterns, a saved high score |
| [`loopbox/`](#loopbox-the-mouse-and-sound-demo) | A four-track step sequencer played with the mouse |
| [`sixfold/`](#sixfold-the-example-platformer) | A platformer with six characters and nine stages |
| [`relay/`](#relay-the-example-shooter) | A first-person shooter |
| [`glean/`](#glean-the-example-roguelike) | An action roguelike about stacking skills and runes |
| [`dreamlog/`](#dreamlog-the-example-adventure) | An adventure where you write down your nightmares, and change them |
| [`rubble/`](#rubble-the-falling-sand-dungeon) | A falling-sand world and the dungeons under it, with rigid bodies |
| [`octave/`](#octave-the-dungeon-in-3d) | A 3D dungeon of seven floors in which every cell can be broken |
| [`topple/`](#topple-down-before-it-falls) | A tower to get down from while it is brought down: parkour, and stone that bears weight |
| [`rubble3d/`](#rubble-3d-the-falling-sand-dungeon-from-inside) | RUBBLE in three dimensions: small voxels that pour, burn and break off, nine classes, 35 kinds of foe, seven layers |
| `c/hello.c` | The same ABI from C, through `sdk/amigo.h` |
| `wat/bounce.wat` | The raw ABI in WebAssembly text; Amigo loads `.wat` files as they are |

Build them all into `out/` and run one (from the repository root; the wasm
target is needed once: `rustup target add wasm32-unknown-unknown`):

```sh
carts/build.sh
target/release/amigo carts/out/glean.wasm
target/release/amigo carts/wat/bounce.wat
```

The larger carts keep their rules in a module that makes no console calls,
so the rules build natively and are tested. The `cargo test` lines below
are run from this folder.

## LOOPBOX: the mouse and sound demo

`loopbox/` is a four-track step sequencer played with the mouse, one
track per sound channel. Lead, bass and pad are wavetables through filters.
The drum track switches its channel between noise (hats, snare) and a swept
sine (kick).

![loopbox](../docs/loopbox.png)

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

`sixfold/` is a complete game: a platformer with six playable characters,
each with a different way of moving. It has nine stages on an island world map,
five kinds of enemy, four powerups, five gems per stage, checkpoints, best
times with medals, and a save file.

| | |
|---|---|
| ![](../docs/sixfold-title.png) | ![](../docs/sixfold-select.png) |
| ![](../docs/sixfold-map.png) | ![](../docs/sixfold-foundry.png) |
| ![](../docs/sixfold-glacier.png) | ![](../docs/sixfold-citadel.png) |
| ![](../docs/sixfold-cavern.png) | ![](../docs/sixfold-skyway.png) |
| ![](../docs/sixfold-marsh.png) | ![](../docs/sixfold-dunes.png) |
| ![](../docs/sixfold-zenith.png) | |

The stages are MEADOW, CAVERN, SKYWAY, FOUNDRY, GLACIER, CITADEL, MARSH, DUNES
and ZENITH. Each one unlocks the next. On the **world map** the arrow keys walk the runner along the
paths between islands. The card at the bottom shows the stage's gems, best
time and a minimap. Z plays the stage and X goes back to the runner select.
Clearing a stage walks you to the next island. The pause menu has a WORLD MAP
item. Saves from the three-stage and six-stage versions carry over: if the old
last stage was cleared, the first new one is open.

Every stage has a bronze, silver and gold **medal** time. The stage card shows
the medal you hold and the time for the next one up, and the clear card shows
the medal a run earned. Bronze is a relaxed clear; gold wants a fast runner
and a clean line.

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
| **Shade** | Dozes over one spot. Come close and it wakes and drifts after you, through walls, slower than any runner; get far enough away and it goes home. Can't be stomped: outrun it, or use a star |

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
* **Fans** blow a column of air nine tiles high. It lifts every runner, and
  the floaty ones (WISP most of all) ride it highest.
* **Zapper beams** switch on and off on a fixed rhythm, with neighbouring
  beams out of step. A beam flickers red just before it fires. Touching a
  live one costs a shield or a life.

The HUD shows the active powerups, with a bar for the time left.

**Level design rule:** every runner can finish every stage using only run and
jump, getting past every enemy without a powerup. The specials reach the gems:
each gem is placed for one or two particular runners, so collecting all 45
takes several characters.

The game rules (`sim.rs`) are plain Rust with no console calls, so they also
build natively and are tested:

```sh
cargo test -p sixfold --release --target x86_64-unknown-linux-gnu
```

The tests:
* measure each runner's jump height;
* run a simple bot through every stage with every runner, with zero deaths
  allowed. The bot runs right and jumps at walls, gaps, spikes, enemies and
  shots. It backs off from a foe that is too close, waits for a spiky to
  walk away and waits for a beam to switch off. Every bot run must also earn
  at least a bronze medal, and ZIP's at least a silver, so the medal times
  stay reachable;
* replay a scripted input proof that some runner can reach each of the 45 gems;
* check each enemy, powerup and obstacle: stomps, shields, spikies vs. stars
  and dashes, orbs, crumbling, belts, ice, platforms, turrets, boots, fans,
  beams, shades, medal times, and the reset on death;
* check that each character select demo actually shows that runner's move.

Every move, pickup, death and menu choice has a sound effect: a short pitch
sweep or arpeggio on the chip (`sfx.rs`).

Run the ignored `bot_replay` test with `BOT=level,char` to export the bot's
run as `--at` arguments, then replay it through the real cart.
When the bot gets stuck, `WHY=3 cargo test ... why -- --nocapture` replays it
on stage 3 (counting from 0) with every runner, and prints each runner's last
40 positions before every death.

## RELAY: the example shooter

`relay/` is a first-person shooter: clear three decks of a silent space
station, from the docking ring down to the core, and take the lift at the
end of each. It's a raycaster, built only from the console's own calls.

![relay](../docs/relay.png)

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
cargo test -p relay --target x86_64-unknown-linux-gnu
```

## GLEAN: the example roguelike

`glean/` is an action roguelike about piling up power. Fight down through nine
floors in three acts, and three more under them if you dare. Each floor is a
handful of rooms joined by doors: fights, hordes, hunts, a shop, sometimes a
spring, a forge or a stranger, and one room that holds the stairs. A guardian
waits on the second floor of an act and a boss on the third. Caches give a new
skill, a rune to bolt onto one you have, or a rank; every level is a boon.
Runes stack without limit, some pairs of them spell a word that does something
new, and elites drop shards that add one more at random, so a run is the build
you end up with. Bosses guard relics that bend the whole build. On the main
menu you choose who goes down, the skill they start with, what the dodge key
does, and how hard it is, down to the knob.

| | |
|---|---|
| ![](../docs/glean.png) | ![](../docs/glean-cache.png) |
| ![](../docs/glean-boss.png) | ![](../docs/glean-build.png) |
| ![](../docs/glean-shop.png) | ![](../docs/glean-relic.png) |
| ![](../docs/glean-map.png) | ![](../docs/glean-forge.png) |
| ![](../docs/glean-oath.png) | ![](../docs/glean-trial.png) |
| ![](../docs/glean-silt.png) | ![](../docs/glean-gleaner.png) |
| ![](../docs/glean-codex.png) | |

| Keys | |
|---|---|
| WASD or arrows | Move |
| Left / right mouse, Q, E | Cast skills 1–4, aimed at the pointer |
| Z X C V | The same four, aimed for you at the nearest foe |
| Space or Shift | Your ability: a roll that nothing can hurt, or one of five others |
| F | Auto-cast everything |
| Tab | The build sheet (pauses) |
| M | The floor's map (pauses); from it, step straight to a shop or stairs you have found |
| R, over a choice of cards | Pay to be dealt others |
| N | Music on or off |
| Up / down, left / right on the main menu | Pick a row, change it: class, weapon, ability, tier, tuning |
| B, on the main menu | Watch a bot play a run as it is set up |

You hold up to four of the fourteen skills:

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
| **SPIRE** | Spikes that break the floor in a line |
| **HOUND** | A spirit that hunts on its own for a while |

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

Twelve pairs of runes spell a word when both are on one skill, and the word
does something neither rune does alone. A card that would finish one says so,
and the more of both you have, the stronger it gets:

| Word | Runes | |
|---|---|---|
| **PYRE** | EMBER + BURST | Foes it bursts leave the floor on fire |
| **BRITTLE** | FROST + SHARP | Crits on chilled foes freeze them solid |
| **STORM** | VOLT + SURGE | Every fourth cast calls lightning on foes |
| **HARVEST** | REAP + LEECH | Its kills raise your greatest health, by up to 50 |
| **FLURRY** | HASTE + FORK | A cast may leave the skill ready at once |
| **QUAKE** | BRUTAL + SWELL | Its hits shake the foes standing near |
| **REFRAIN** | ECHO + SURGE | Its echoes hit harder |
| **SWARM** | SEEK + SPLIT | Its shards hunt for foes |
| **SKEWER** | PIERCE + SHARP | It hits harder for each foe it passes |
| **GILDED** | HOARD + BRUTAL | The coins you carry add to its damage |
| **STEAM** | EMBER + FROST | Fire on frost bursts in a cloud of steam |
| **CHAINED** | LINK + HOARD | Casts it links to hit harder |

Each boss gives up one of sixteen relics, which are one of a kind and change the
rules rather than the numbers: CHORUS repeats a cast in five for free,
KINDLING has burning foes pass the fire on as they die, CONDUIT arcs hits
on shocked foes to another, GLASS trades half your health for half again the
damage, PRISM puts a free Fork on every skill, LEXICON counts every word once
more, HOURGLASS stops the room when you are hurt, and so on.

Don't like the cards? R deals others for coins, dearer each time on a floor
and three times as dear for relics.

A floor's doors shut while there is a fight in the room and open when it
is won; each open door says what is behind it, and the map in the corner
fills in as you go. Rooms stay as you left them, so you can go back. Out
of a fight you walk faster, and once you have found a floor's shop or its
stairs, the map (M) will set you down in them from anywhere.

| Room | |
|---|---|
| **FIGHT** | Waves of the act's foes; pays coins |
| **HORDE** | Many more foes, all small; pays more coins |
| **HUNT** | A few elites and nothing else; ends in a rune shard |
| **SPRING** | No fight: 30% of your health back and a boon |
| **VAULT** | No fight: a cache |
| **SHOP** | One on every floor: a draught of health, runes, ranks, skills, a boon, and now and then a relic, for coins. Stand on a ware to buy it |
| **ALTAR** | Now and then, past the first floor: two cards and a relic, paid for out of your greatest health, for good. It leaves you at least 40 |
| **FORGE** | Now and then, past the first floor. It works on what you already have: beats a skill into another with its runes still on it, doubles the runes of one kind, or adds the rune that finishes a word |
| **STRANGER** | The same. Swear one of two oaths for the rest of the run, or walk on with 10 coins |
| **TRIAL** | The same. A fight under a vow: take no hit, win before the time is up, or do not use your ability. Kept, it pays a cache with two picks and coins; broken, it is only a fight |
| **GUARDIAN** | The second floor of each act: a lesser boss, a shard, and a cache with two picks |
| **BOSS** | The third: a relic, then a cache |

The room with the stairs is always guarded, and gives a cache before the
stairs open. Coins come from cleared rooms, elites, guardians and bosses.

An oath gives with one hand and takes with the other:

| Oath | |
|---|---|
| **HUNGER** | +35% damage, but foes leave no healing |
| **QUARRY** | Elites drop far more shards, and there are twice as many |
| **STONE** | +80 health, but you walk 15% slower |
| **FEVER** | Skills ready 25% faster, but you take 25% more damage |
| **AVARICE** | Coins pay double, but each blow you take spills 4 |
| **DROVE** | Motes are worth half as much again, but fights bring one more wave |

Past the first floor every elite carries a mark, written over its head:
SWIFT moves and strikes faster, SHELLED has a shell that takes the first blows
and grows back thinner each time, VOLATILE goes off after it dies, MENDING
heals the common foes around it, TEEMING calls a brood when it is half dead,
STORMING sheds shots, NUMBING slows you when you are near, and UNDYING gets up
again, once.

Half of the rooms with a fight in them have something on the floor. In the
Fallows brambles slow whoever walks through them, in the Kiln vents blow fire
after a warning, in the Hollow a pair of rifts lead to each other, and in
the Silt currents push everything along. The rifts carry only you; the rest
does to foes what it does to you.

Each act has its own foes. The Fallows: grubs, darts, spitters, splitters,
hoppers and hives. The Kiln: cinders that leave fire where they die,
bombers, brutes, mortars that shell the spot you stand on, and lancers.
The Hollow: weaving wisps, wraiths, weavers, blinkers that step to your
side and strike, and husks that shed rings of shots. The Silt: polyps in
shoals, crabs that keep their shell to you, anglers that bite from under the
floor, urchins that shed their spines when hit, and sirens that draw you in.

Two bosses can hold the end of each of the first three acts, and a run meets
one of them. The Silt has only one:

| | Guardian | Bosses |
|---|---|---|
| **The Fallows** | THE MATRON breeds mites | THE BROOD charges and summons; THE BOUNDER leaps on you and lands in a ring of shots |
| **The Kiln** | THE BELLOWS charges, leaving fire | THE LENS lines up turning rays; THE FURNACE rains fire and blazes a trail |
| **The Hollow** | THE VEIL blinks and fires rays | THE MAW does a bit of everything; THE TWINS come as a pair, and the one left alone is enraged |
| **The Silt** | THE LAMPLIGHTER dives, grasps at the spot you stand on, and turns the tide | THE GLEANER has an answer to every skill you carry. It falls by thirds, and at each it sends up foes it gathered from the acts above |

The way out is on the ninth floor. You can leave it at that, or keep the build
and go on down into the Silt, where the twelfth floor is a second ending with
a record of its own. Under that there is no end, every act's foes mixed.

Before a run you choose who goes down:

| | |
|---|---|
| **WANDERER** | No edge and no flaw |
| **OX** | 150 health and thorns, but 10% slower |
| **FLINT** | 12% quicker on foot and on cooldowns, with 70 health |
| **PACKRAT** | Starts with two skills; caches hold two cards, not three |
| **SCRIBE** | Starts with a word on the first skill, but has 80 health and learns 20% less from motes |
| **PLEDGED** | Starts sworn to two of the stranger's oaths, for better and worse |

You also choose the skill you start with, any of the fourteen. A packrat
then picks its second from two of the other starters (BOLT, LANCE, CHAIN,
MINE) at random. And you choose what the dodge key does:

| Ability | | Every |
|---|---|---|
| **ROLL** | A short tumble that nothing can hurt | 0.9 s |
| **BLINK** | Vanish and appear up to 72 pixels on, over foes and pillars | 1.5 s |
| **WARD** | Stand behind a ward for half a second: nothing hurts you, you walk slowly, and shots that touch it fly back at the nearest foe | 2.0 s |
| **SHOVE** | Throw back the foes within 64 pixels and break their shots | 2.8 s |
| **SPRINT** | Run 60% faster for a second and a half | 3.5 s |
| **STILL** | For a second and a half no foe moves, no shot flies and no marked blast counts down, but you do | 8.0 s |

The TUMBLE boon brings any of them back 20% sooner.

Winning opens the next of five tiers (on the main menu): each gives
foes 20% more health and 12% more damage, and makes elites more common.
TUNING, on the main menu, sets seven knobs by hand, on top of the tier:
foe damage, foe health, how many foes come, how fast they move and lunge,
how fast their shots fly, how often they are elites, and your own health.
A run tuned easier than the game as made, on any knob, sets no records and
opens no tiers.

THE CODEX, on the main menu, keeps what your runs have shown you: every
skill, rune, word, relic, foe, boss, mark and oath, 108 in all, with what each
does. It fills in as you meet them, and a bot's runs don't count.

The music is played live on the four channels the effects leave free
(`music.rs`, from the notes in `score.rs`). Each act has its own theme in
layers that share one clock: an open room gets an arpeggio over long bass
notes, a fight brings in the drums and moves the bass, and a boss puts the
tune on top. It changes over on the beat, so it never stops and starts.

The rooms are generated: a walled box with mirrored clumps of pillars, the
middle, the stairs and the way in from each of the four doors kept clear,
and every gap at least two tiles wide. A floor is a path of rooms from the
start to the stairs with dead ends hung off it. Enemies find you around
the pillars down a flow field, and everything dangerous shows on the floor
before it lands: a dart's lunge, a lancer's line, a mortar's shell, the
spot a blinker or a leaping boss will come down on.

The rules (`sim.rs`) make no console calls, so they build natively and are
tested:

```sh
cargo test -p glean --release --target x86_64-unknown-linux-gnu
```

The tests:
* generate about 2400 rooms and check that each is mirrored, has no sealed pocket
  and no gap one tile wide;
* check that every rune changes every skill it fits, and each one's effect
  (bolt counts, pierced rows, seeking, shards, statuses, echoes);
* check that a link fires where the hit lands, costs no cooldown, and that
  a ring of links ends;
* give all four skills six of every rune and check that nothing overflows;
* generate floors and check that the rooms join up, each door has its way
  back, there is exactly one shop and the stairs are at the far end; that
  doors shut for a fight and rooms remember what was done in them; that
  shops sell for coins and foes pay in them; that a found shop or stairs
  can be stepped to, but never out of a fight; that an altar takes health
  and stops short of your last;
* check that every boss and guardian attacks and stays in its room, that
  the twins fall only together, and that each act fields its own foes;
* check each kind of room, the relics, the classes and tiers, and that the newer skills and
  foes do what they say: a glaive hits out and back, a lancer's beam misses
  whoever dodges through it, a hive runs dry;
* check that any skill can start a run and a packrat's second comes from
  two other starters; that each ability does what it says (a blink clears
  a pillar and stops short of a wall, a ward sends a shot back into its
  foe, a shove throws the near foe and not the far one, a sprint covers 1.6
  times the ground, and while the room is still nothing in it moves or
  counts down); and that each knob turns what it names by what it says;
* check that each word, mark and oath does what it says, and so do the forge,
  the vows and the four kinds of floor; that rooms with something on the floor
  keep their ways in clear; that other cards cost what they should; and that
  the Gleaner answers what you carry and falls by thirds;
* check that the codex keeps what a run showed it, and that the score's bars
  are whole and every note can be played;
* play forty whole runs with a bot (`bot.rs`: hold every button, pick
  cards at random, and in a fight weigh sixteen ways to walk, and its
  ability, over the next 0.6 seconds against every shot, marked blast,
  beam, lunge and charge, the pack and the corners). It has to get well down on
  most seeds and must not win them all, and the same seed has to give the
  same run. Shorter batches play each class, the Wanderer three tiers up,
  and each of the other abilities, which it has to use, all side by side.
  It is the same bot the main menu's demo shows.

Everything on screen is drawn with the console's primitives: the room is
painted once into an RGBA image and blitted, and the glows, rings and beams
are additive fills on top. A busy frame costs about 0.4 ms of host time.

## DREAMLOG: the example adventure

`dreamlog/` is an adventure about a nightmare diary. Ellis Marr drove the last
tram, fourteen months ago, and has not been past the front door of flat 4C for
a long time. A nurse from the sleep clinic explains a treatment over the phone:
write the dream down, change anything you like, read it over before bed. So the
log is the game: **you write the days and play the nights**.

It is about a fatal accident, guilt and being unable to leave home, and says so
before the title.

| | |
|---|---|
| ![](../docs/dreamlog-title.png) | ![](../docs/dreamlog-flat.png) |
| ![](../docs/dreamlog-allotment.png) | ![](../docs/dreamlog-log.png) |
| ![](../docs/dreamlog-terminus.png) | ![](../docs/dreamlog-stacks.png) |
| ![](../docs/dreamlog-baths.png) | ![](../docs/dreamlog-foundry.png) |
| ![](../docs/dreamlog-hill.png) | ![](../docs/dreamlog-door.png) |

| Keys | |
|---|---|
| Arrows | Walk |
| Z | Look, take, talk, write |
| X (hold) | Hold still, and hold your breath: unseen in shadow, unheard anywhere, while it lasts |
| A (hold) | Hurry: faster, and louder |
| Enter | The log |

Each dream is a page with three blanks: *The paths are BRAMBLE. The ditch is
WATER. Something there CHASES me.* Two of the words say what parts of the place
are made of, and the third says what the thing in it does. Any word you have
dreamt or found can go in, and the next time you sleep the dream has changed.
Later on you can write in the dream itself, by a lamp.

| Word | You | |
|---|---|---|
| BRAMBLE | stopped | Blocks sight; burns |
| WATER | stopped | It wades, slowly; puts embers out |
| SNOW | slow, silent | Keeps your tracks; embers melt it to water |
| PAPER | loud | Burns |
| GLASS | stopped | Sight and light go through |
| EMBER | stopped | Gives light; burns brambles and paper it touches |
| SMOKE | unseen | You can't see far, either |
| WIND | carried | Over a drop, if it blows that way |

It **CHASES**, **LISTENS**, **WAITS**, **FOLLOWS**, **LEADS** or **COPIES**. There is
nothing to fight and nothing has hit points. Fear shortens your breath; out of
breath, you wake at 4:04 with everything you had. Pause has a gentle mode, with
twice the breath.

By day there is the post, the telephone, a neighbour through the wall, and the
front door, which opens a step at a time.

[DESIGN.md](dreamlog/DESIGN.md) is the whole design and [RESEARCH.md](dreamlog/RESEARCH.md)
the real cases and studies behind it: how nightmares are treated, a trial that
used a piano chord, tram accident reports, and what a dead man's handle can't
tell. **Both give the whole story away.**

The rules (`sim.rs`, `presence.rs`, `world.rs`), the maps (`maps.rs`) and the
order of the days (`days.rs`) make no console calls, so they build natively and
are tested:

```sh
cargo test -p dreamlog --release --target x86_64-unknown-linux-gnu
DREAM=2 cargo test -p dreamlog --release --target x86_64-unknown-linux-gnu solver_report -- --nocapture
```

* A solver plays every map by the game's own rules (the second line prints its
  shortest answer for one dream). It shows that each can be finished from any
  state you can get into, can't be finished with the words it came with, and
  needs no word from later on, whichever order the dreams are taken in.
* A bot plays the real simulation from the first telephone call to the last
  line, in two orders.

There is more in it than it lets on. DESIGN.md says where, if you must.
* The save survives being old, cut short or damaged.
* Every line of the script (`script.rs`) fits its box.

The sound (`sfx.rs`, `score.rs`, `samples.rs`) uses all of the console's chip:
samples made at start-up, patch cords and the tape echo. Building with
`--features debug` adds keys for jumping about (`Game::debug` in `game.rs`).

## RUBBLE: the falling-sand dungeon

`rubble/` is an open world over a dungeon in which every pixel is a material. Sand
pours, water levels out, lava boils it, fire spreads along beams, and acid eats
through walls. Whatever is solid can be broken, and a piece that nothing holds
up any more falls as a rigid body, which can be shoved, cut, shattered and
burned in turn. [Rapier](https://rapier.rs) moves the bodies, inside the cart.

| | |
|---|---|
| ![](../docs/rubble-title.png) | ![](../docs/rubble-village.png) |
| ![](../docs/rubble-wood.png) | ![](../docs/rubble-peaks.png) |
| ![](../docs/rubble-cinders.png) | ![](../docs/rubble-dunes.png) |
| ![](../docs/rubble-map.png) | ![](../docs/rubble.png) |
| ![](../docs/rubble-flooded.png) | ![](../docs/rubble-ossuary.png) |
| ![](../docs/rubble-forge.png) | ![](../docs/rubble-boss.png) |
| ![](../docs/rubble-clockworks.png) | ![](../docs/rubble-buried.png) |

![](../docs/rubble-great.png)

The world is one piece, without loading screens or stairs. On top are seven lands
side by side, from the Pale Peaks to the Cinders, and under each of them lies a
dungeon, layer below layer. Pick a class and set out from the village in the
Vale. Every land has a way down that looks like part of it: a well house, a
barrow, a hollow tree. A boss bars the way out of every other layer: the Warden
or the Glutton the first, the Brood Queen or the Worm the third, the Smelter or
the Engine the fifth. The Hollow King sits on the seventh, under the Vale. From
there one can leave, or go on down for as long as it lasts. `B` on the title
screen has a bot play instead.

Below the King it gets a good deal harder. Those layers are bigger, with halls as
large as six rooms, and have foes that live nowhere else. A reaver cuts three
times and is then out of breath. A gazer's stare burns through rock, and a good
blow while it takes aim breaks it. A gravecaller keeps behind the dead it raises,
which fall when it does. A juggernaut is plated in front, bare behind, and goes
through walls until one holds. A stalker can hardly be seen until it strikes, but
water and wounds show it.

A run is kept all the time, along with what was dug, broken, killed and left
lying. `C` on the title screen goes on with it from the very same spot, until it
ends for good.

| Class | Health | Blow | Special |
|---|---|---|---|
| **SWORD** | 65 | Slices crates, beams and chains along a clean line | CRESCENT: a short flying cut |
| **DAGGER** | 56 | Quick; triple damage from behind. Has a second jump | SHADOWSTEP: dash through foes, who stand dazed with their backs open. A kill readies it again |
| **HAMMER** | 95 | Slow; cracks stone, digs, and sends boulders flying | QUAKE: shatter the ground and throw what lies on it |
| **SPEAR** | 62 | Long and narrow | THROW: pins a foe to a wall, and sticks in whatever it hits |
| **BOW** | 54 | Hold to draw. Arrows drop, cut chains and catch fire | RAIN: arrows fall where you aim |
| **STAFF** | 50 | Bolts of fire, frost, acid or sand, which stay behind | POUR: a stream of it, then on to the next element |
| **PICK** | 76 | Weak, but eats through rock. Starts with bombs | DRILL: dash through rock and foes |
| **FLAIL** | 64 | Hold to spin an iron ball, let go to let it fly. At full spin it goes through stone | HAUL: the ball bites and yanks. Light foes come along; walls and heavy ones pull back |
| **MASON** | 68 | Tears blocks out of walls and floors, and throws them. Hard stone hits hard | WALL: rises where you aim, throws up whoever stands there and stops shots |

Specials start out modest and grow by themselves at levels 4, 8 and 13 (`specials.rs`). What
yours does by now is written next to its bar until you have used it a few times, and the
pause lists all four steps:

| Special | I | II, level 4 | III, level 8 | IV, level 13 |
|---|---|---|---|---|
| **CRESCENT** | Short, spent on the first foe | Goes on through foes, weaker each time | Flies far, and no foe weakens it | Wide, and across the room |
| **SHADOWSTEP** | Dazes those it goes through | Further, and a longer daze | Leaves them bleeding | Cuts everyone again, from behind |
| **QUAKE** | Right around you | Reaches further | Stuns | The ground heaves a second time |
| **THROW** | Takes one foe along | Further, through everyone | Pins longer, hits hard coming back | Brings the pinned back with it |
| **RAIN** | 7 arrows | 10 arrows | 12, and every other one burns | Rains twice |
| **POUR** | Short | Longer, and reaches further | Hits much harder | The next element follows at once |
| **DRILL** | Short | Further | Further still, and stuns | Ends in a blast |
| **HAUL** | Bites and yanks | Reaches further | Strikes whoever is pulled in | Ends in a slam around you |
| **WALL** | One stands | Two stand, and hit harder | Three stand, and throw higher | The oldest bursts as it makes way |

| Action | Keys | Pad |
|---|---|---|
| Walk | A D or the arrows | left / right |
| Jump, and again off a wall | Space, W or up | A |
| Climb chains and vines | hold the same keys under one, or press them in the air as you pass; S or down slides | the same; down |
| Let go of a chain | jump with A or D held to leap, with S held to drop | the same |
| Drop through a platform, a grating or a board | S or down | down |
| Strike / special | left / right mouse button, or J / K | B / X |
| Dodge | Shift or L | Y |
| Use a tool / take out the next | F or middle mouse button / R | down and X / down and Y |
| Talk, use waystones, shops and shrines / leave them | E | START / B |
| Map, pause | M, P | SELECT, START away from any of those |

The hints on the screen follow whichever was used last. Paused, L (Y on a pad)
leaves the run for later, and G (B) twice gives it up. Point at anything in the
list there, or go through it with W A S D (the pad), to read what it does.

Blows go towards the pointer, or straight ahead when the mouse isn't used.

The world is a weapon. Falling and thrown rubble hurts whoever it hits: cut the
chain of a hanging weight, break the board under a hopper of sand, or knock a
boulder down a slope. Kegs explode, barrels spill oil that burns, water puts
fires out and carries shocks. Trading blows loses; every foe has a way to be
beaten. A guard's shield can be got round or beaten down, golems mind rubble
more than blades, and the Warden's charge can be led into a wall. The Glutton
swallows whatever lies about, lit kegs too, and the Engine's arms jam on a
boulder.

Ledges and decks laid in slats can be jumped up through and dropped through, and
so can boards and thin pieces of rubble. Small pieces, crumbs and falling sand are in
nobody's way. What falls or flies at you hurts; what you jump on or walk into doesn't.

There are many ways through a layer. Chains can be climbed and cut, thin walls
broken, and ten kinds of tool (a grapple, planks, a drill, a decoy and so on)
get you past the rest. Weapons take 20 kinds of mod, up to three of each, from
shops, armories and elites; levels bring boons. A card says what either comes to
at each level: what you have is in gold, and what the card you point at would bring
you to in green. Every layer is one of
nine biomes, the first of a kind with the land above it, and many have a twist, such as a tide
that comes and goes, or tremors that bring the roof down. On a proud layer every
foe is an elite, but few of them carry more than ordinary foes do: the second
armory is what one goes there for.

From the second layer on there are larger foes about, one of each of the 30 kinds
that hunt, and more of them further down. Each has two or three times the health
of its lesser kin, hits harder, isn't stopped short by a blow, and has a trick of
its own: a fiend throws three fires at once, a bone champion swings again, a
grave ooze comes apart twice, and a barrow king gets up with company. They leave
more gold and experience than the others, but no mods. They are out in the wilder
lands too, above all by night.

What is next door shows. Ice, bone or sandstone from the next layer runs through
the rock between the two, and water, sand and rubble fall from one into the other.
Besides the shafts there are fissures, holes where a floor has fallen in, and
passages to the dungeon under the next land, and one can always dig: only what
lies beside and under a boss's layer is too hard. Waystones that were lit are on
the map (`M`), and take you to any other. Each has one draught of health to
sell, for when you choose a boon there.

Each biome has rooms, foes and materials of its own. In the Clockworks belts
carry whatever lies on them, presses come down, and copper carries a shock to
everyone who touches it. In the Buried City quicksand swallows the slow, a cut
pillar brings down the sand it carries, and husks get up again unless they are
burned or broken up.

There are three kinds of dungeon to a biome, 27 in all, and the banner and the
map say which one you are in. One is the plain mix. The others hang together
differently and have rooms of their own: the Gaol is long halls of cells, the
High Towers are shafts as high as the layer, the Drowned Temple has a great
chamber in the middle, and the Catacombs are small rooms with ways between
nearly all of them. The first layer is always the plain one; the Caldera waits for
the third, and the Powder Mills for the fourth.

Now and then a layer has one of 16 rare rooms, and says something when you walk
in: a ship that has no business down there, a glass tank full of water, a chess
game left unfinished, a dragon dead on its gold. Fewer than half the layers have
one, and few repeat within a dungeon.

The open country has its own days, nights and weather. Rain leaves puddles and
puts out fires, snow and ash pile up, and lightning strikes whatever stands
tallest. Trees can be felled and woods burn down. Wolves hunt in packs and by
night, crows steal gold, trolls tear their boulders out of the ground, and a
wight gets up again until its mound is dug apart. In the village there are jobs
to take, a smith, a pot of broth and some gossip. Whatever is broken there gets
mended: the villagers haul off the rubble, put up ladders and rebuild their houses
piece by piece, as long as no foe is about.

Whoever dies goes limp and drops where they were struck. Limbs are joined at the
hip, the neck and so on, so bodies tumble down stairs, hang over ledges, and lose
an arm to a blade. A blast knocks lighter foes off their feet, alive.

Layers without a boss have a trial. Its doors shut behind whoever begins it, and
three waves of foes come. The prize is one of 13 relics, each of which changes a
rule: the killed turn to gold, lava sets underfoot, walking into rock digs
through it, or specials cost health and not time.

**Together.** On the [web site](https://madadog.github.io/console/play.html?cart=rubble),
up to four can play one run: press *Play together* and send the link. A friend who
opens it picks a class and stands next to you, at your level and with the boons still to
choose. What foes leave goes to whoever takes it, everyone learns from every kill,
and a site can be used once, by one of you. Someone who chooses a card doesn't hold up
the others, and can't be hurt.

When a player dies, a friend can bring them back: stand by what is left of them and
hold E (START on a pad) for two seconds. They get up with two fifths of their health. A blow
makes you let go. Only when nobody is left standing is the run over.

![](../docs/rubble-together.png)

You can't lose each other. Whoever gets some 250 pixels away from the middle of the
group is held back, and if they keep pulling, or fall, the others are drawn after them. A
waystone takes everyone along, the fallen too. Someone who leaves and opens the link
again has everything they had. The run belongs to whoever sent the link: only they can
leave it for later or give it up, and it is saved with them, without the others.

How it works:

* **Cells** (`cells.rs`): a 512x512 window of the world, one byte of material
  and one of shade per pixel. It wraps, so moving the window copies nothing.
  Only the dirty rectangle of each 64x64 chunk is visited, so a settled room
  costs nothing. With others it is 1024x1024, so that everyone is in it.
* **Several players** (`party.rs`): the rules know of one, `Run::p`. The others trade
  places with that one when it is their turn, and when a foe or a shot is after them.
  `wire.rs` is what is sent, and `together.rs` which part of a tick is the same for
  everyone and which is about one screen. Seven tests and an ignored one, `outing`, are in
  `tests_party.rs`; one plays two copies of a run and compares them at every tick.
  What a guest presses takes a while to count, so their computer runs a second copy
  of the run, `fork.rs`, with those keys already in it, and shows that: moves, blows,
  shots, digging and how foes take it all come at once. When somebody else does
  something it didn't expect, it takes a new copy of the real run, and `ahead.rs`
  hides the difference. The host, and computers too slow for two copies, only look
  ahead for their own body, with `foresee.rs`.
* **Chunks** (`world.rs`): only the 8x8 chunks around the screen are loaded.
  They are painted from the plan of that part of the world when they come near:
  `gen.rs` for dungeon layers (`dens.rs` has the kinds of dungeon, `rares.rs` the
  rare rooms), `lands.rs` for the country on top. `atlas.rs` says
  where everything is, and `streams.rs` gets the parts nearby ready, a couple of
  rooms per frame, so one can walk or fall from any part into any other.
  Chunks that were changed are kept run-length encoded when they leave, and
  their bodies go dormant with them.
* **Bodies** (`world.rs`): each is a small picture made of materials. Every
  tick Rapier moves it, and its pixels are stamped into the grid, so sand
  piles up on it, water floats it, and blades and fire reach its pixels. When
  it loses some it is split into the pieces that still hold together. After a
  wall is hit, a flood fill looks for pieces that came loose.
* **Colliders** for the walls are built per 32x32 tile, only near bodies.
* **Chains** (`chains.rs`) are real ones: iron links joined end to end, fixed
  to a cell of the ceiling and to a body. Cutting a link, or breaking what it
  hangs from, drops the rest. Bridges are planks between two of them.
* **Foes** (`nav.rs`) find their way over a coarse map of where one can stand,
  with walks, jumps and drops between, platforms included. The bot
  (`bot.rs`) uses the same map.
* **The larger ones** (`great.rs`) are the same foes with other numbers, their own
  pictures (`art_great.rs`) and a branch here and there in how they think.
* **Ragdolls** (`ragdoll.rs`): sprites are cut at the joints into limbs
  (`figures.rs`), which are bodies like any other, held by hinges that turn only
  so far and give when they are cut, pulled or knocked too hard.
* **What is kept** (`save.rs`, `keep.rs`) of a run is its seed, what the player
  carries, and how the world differs from what the seed makes: cells, loose
  things, who is left, the map. An adaptive range coder (`squeeze.rs`) halves
  that. A save file holds 64 KiB, so after a lot of digging the parts furthest
  from the player are left out, and are as new the next time.
* **The village** (`mend.rs`) is compared with what the seed makes of it, a chunk a
  tick. Villagers are sent to where it differs, and lay cells on to what stands.
  Time spent elsewhere is made up for before one is back to see it.
* **Sky and weather** (`sky.rs`) follow from the seed, the place and the time, so
  there is nothing to keep of them.
* **Drawing** (`game.rs`): bodies, weapons and foes are `Image::draw_xf`, the
  back walls are repeating textured polygons, the streak behind a blade is a
  triangle mesh, and the darkness is a small `lightmap` stretched over the
  screen with `TEX_LINEAR` and multiply blending. Dust and sparks go out in
  batches with `points`.

The rules make no console calls. The tests cover the materials, bodies,
breaking, streaming, the plan of the world, saves, foes, ragdolls, weather and
chains, and a bot that has to find its way down with each class:

```sh
cargo test -p rubble --lib --release --target x86_64-unknown-linux-gnu
```

For balancing there are ignored tests, which measure and print. `survey` tells
how far the bot gets, played carelessly and played well, `toll` what each layer
costs one that cannot die (with `DEEP=10`, down to the tenth), `duels` how it
fares against bosses, `bouts` against each foe and its larger kin, and `ledger` where
health is lost and healed on each layer. `SEEDS` sets how many runs of each class
they make:

```sh
SEEDS=3 cargo test -p rubble --lib --release --target x86_64-unknown-linux-gnu -- --exact tests_seat::ledger --ignored --nocapture
```

`rubble/play.sh` plays a run from the shell, with the game waiting between
orders, for scripts and for anyone else who can't keep up with it live:

```sh
rubble/play.sh start /tmp/seat 11 0          # seed 11, with a sword
rubble/play.sh /tmp/seat "roam 60" "hold RA 30 w20" "look /tmp/seat/now.ppm"
rubble/play.sh film /tmp/seat                # a replay of it, to watch in amigo
```

## OCTAVE: the dungeon in 3D

`octave/` is a first-person RPG. Something has stolen the seven notes of the scale and locked them
up in seven floors, one below the other. Go down, win them back, and sing the eighth.

| | |
|---|---|
| ![](../docs/octave-cisterns.png) | ![](../docs/octave-unresolved.png) |
| ![](../docs/octave-sporewood.png) | ![](../docs/octave-callings.png) |

On every floor three chimes hang somewhere, and the marks at the top of the screen point to
them. Ring all three and the gate to the guardian opens. Beat it, and the stairs down
open, a note is free, and it teaches you a song. The floors are the Cellars, the
Buried Court, the Cisterns, the Sporewood, the Foundry, the Glacier and the Belfry,
laid out anew in every run.

**Everything is octahedra.** The world is a lattice of octahedra with their tips cut off, half
a metre across. Plain octahedra leave gaps between them; these fit together without any, each
against fourteen others. Every cell is made of some stuff. Sand and rubble
pour, water levels out, lava sets where they meet, wood and spores burn, kegs go off.
Whatever is solid can be broken but the bedrock at the rim and round the guardian's hall, and
what nothing holds up any more comes loose as a rigid body: it falls, rolls, breaks
in two, hurts whoever is under it, and settles into the world again. What falls on
foes hurts them more than most weapons do.

**You** are one of four: the Warden with sword and mail, the Delver with a maul that goes through
walls, the Hunter with a bow, or the Singer with a tuning fork. A level lets you choose one
boon of three. Foes, chests and pedlars have weapons, mail and charms, some with up to three
gifts. The eight songs cost breath:

| | |
|---|---|
| Shove | Throws back foes, rocks and shots |
| Grip | Tears out a piece of wall, or takes hold of a loose one, and throws it |
| Ember, Frost | Fire that goes off; cold that turns water to ice and lava to stone |
| Mend | Heals over a few breaths |
| Rampart, Downfall | Raises a wall; brings the roof down |
| Octave | All of them at once |

If you die, the floor starts over and a third of your coins is gone. The run is kept at the top of
each floor. If you have dug a hole that you can't get out of, the pause menu starts the floor again.

| | Keyboard and mouse | Pad |
|---|---|---|
| Look, walk | Mouse, `W A S D`; or the arrows | D-pad or stick (it aims up and down by itself) |
| Strike / sing | Left / right click, or `Z` / `X` | A / X |
| Jump / dodge | `Space` / `Shift` or `C` | B / tap Y |
| Step sideways | `A D` | hold Y |
| Choose a song | Wheel, `1` to `8` | Select |
| Drink a flask | `F` or `Q` | Y + A |
| Take, open, pray, buy | `E` | Y + X |
| Sell what lies there | `G` or `R` | Y + B |
| Map / pause | `Tab` or `M` / `Esc` or `P` | the small one in the corner / Start |

`B` on the title screen has a bot play, and `1` to `7` there show it at work on that floor.

**How it is built.** `cells.rs` is the world, 96 by 96 by 48 cells, of which only those that move are
awake. `bodies.rs` has the rigid bodies: their cells touch as balls, and impulses keep them apart.
`gen.rs` lays out a floor and `themes.rs` says of what. `run.rs` is the game itself, `foes.rs` the
eight kinds of foe and the seven guardians, and `bot.rs` plays it. None of these call the console.
`mesh.rs` keeps a list of stamps for each chunk of the world, `scene.rs` draws them with
`d3_shapes`, and `hud.rs`, `sound.rs` and `game.rs` do the rest. The tune is made up as
it goes along, of those notes only that you have reached.

```sh
cargo test -p octave --release --target x86_64-unknown-linux-gnu
# How a bot fares, for each calling and this many dungeons:
SEEDS=8 cargo test -p octave --release --target x86_64-unknown-linux-gnu survey -- --ignored --nocapture
```

The tests cover the lattice, what pours and burns, bodies that stack, break and settle, that every chime,
chest and gate can be walked to on many floors, that nothing falls apart before
one gets there, that a run comes back as it was kept, and that a bot of
each calling finishes the whole dungeon.

## TOPPLE: down before it falls

`topple/` started as a copy of OCTAVE, and is a race. You are on the roof of a tower on a floating
island. A giant is hitting the foot of it, vermin eat the piers, stones fall from the sky, and there
is a boat at the gate. Get down and aboard before the tower comes down, or while it does.

| | |
|---|---|
| ![](../docs/topple-inside.png) | ![](../docs/topple-falling.png) |
| ![](../docs/topple-wrecker.png) | ![](../docs/topple-towers.png) |

There are six towers of five to ten storeys, each laid out anew every time, and getting out of
one opens the next. Left alone they stand for about two minutes. Stairs lead all the way down, but a hole
in the floor, a balcony, a scaffold or the outside wall is quicker.

**Getting about.** Jump at a wall and keep running, and you run along it; jump again to leave it, off
another wall if there is one. You pull yourself up ledges and over what is knee high by yourself. A slide
goes under low things and faster down ramps. Your cloak lets you glide a little, the hook pulls
you up or swings you, and holds on to loose pieces too. Rolling just before you land takes a third
off a fall. You can stand on a falling piece of the tower and ride it down, for points.

**Falling down.** The world is made of cubes and of what fits between them: slabs, ramps, corners of roofs,
wedges, pillars, posts and spires, thirty forms in all. The tower really stands on them. Every layer
bears the weight above it, more on the side it leans to, and one that has lost too much gives way, so
that the tower tips over that way. What reaches out too far without a pier cracks and drops. Whatever comes loose is a rigid body: it lands on floors, goes through
them, breaks up, and hurts you, the vermin and the giant. The bar on the left is the tower, layer by layer: green
stands, red is about to go. Props hold up a ceiling; bombs, fire and kegs of powder do the
opposite.

| Foe | |
|---|---|
| Gnawer | Eats walls and piers, and bites |
| Sapper | Puts kegs of powder against them. Kill it, or knock the keg away |
| Ram | Runs into walls, and into you |
| Kite | Flies round the tower and throws fire, which you can hit back |
| The Wrecker | More than two floors tall, walks round the island and hits the tower. It can be brought down |

Chests, one on nearly every floor, have bombs, props, bread, or something that lasts until you are out: a wider
cloak, quicker boots, a heavier mallet, more health, better knees.

| | Keyboard and mouse | Pad |
|---|---|---|
| Look, run | Mouse, `W A S D`; or the arrows (`Ctrl` with them looks up and down) | D-pad or stick (with Y up and down) |
| Jump, and held in the air glide | `Space` | A |
| Slide, roll | `Shift` or `C` | B |
| Mallet; in the air and looking down, through the floor | Left click or `Z` | X |
| Hook, held | Right click or `X` | Y + X |
| Bomb / prop | `Q` / `E` | Select / Y + B |
| Pause | `Esc` or `P` | Start |

`B` on the title screen has a bot play, and `1` to `6` there show it on that tower.

**How it is built.** `world.rs` is the grid, 64 by 112 by 64 cells, and `shapes.rs` the forms. `loads.rs`
finds what still reaches the ground and how hard each layer is pressed, `bodies.rs` has the rigid bodies, and
`site.rs` runs the two together with fire and blasts. `gen.rs` builds island and tower.
`actor.rs` and `legs.rs` are how one moves, `foes.rs` who one meets, `run.rs` the rules, and `bot.rs`
plays. None of these call the console. `mesh.rs` turns chunks of cells into triangles with sun, sky and lamps
worked out once and painted on. When something breaks, only what is round it is made again, and the light on the
rest follows a few sides at a time; what broke off keeps the light it had, into however many pieces it goes. `art.rs` paints the textures, and `scene.rs` draws it all in GL mode, on the
graphics card if there is one.

```sh
cargo test -p topple --release --target x86_64-unknown-linux-gnu
# How long each tower stands, and how a bot fares:
SEEDS=8 cargo test -p topple --release --target x86_64-unknown-linux-gnu survey -- --ignored --nocapture
```

The tests cover that all forms are closed and fit together, that new towers stand and can be walked down,
that a mesh mended bit by bit is the same as a new one, that pieces keep their light, that one cut on one side falls to that side and one eaten away comes down, each way of moving, riding
on what falls, what is saved, and that a bot gets out of the first tower.

## RUBBLE 3D: the falling-sand dungeon, from inside

`rubble3d/` is [RUBBLE](#rubble-the-falling-sand-dungeon) with one more dimension. You go down through seven layers, seen
over your shoulder or through your own eyes, from the village at the top, and everything on the way can be broken. The voxels are small: you are
fourteen of them tall, a crate is eight wide, and a layer has 720 by 320 by 480.

| | |
|---|---|
| ![](../docs/rubble3d-village.png) | ![](../docs/rubble3d-hester.png) |
| ![](../docs/rubble3d-peaks.png) | ![](../docs/rubble3d-colossus.png) |
| ![](../docs/rubble3d-wolves.png) | ![](../docs/rubble3d-troll.png) |
| ![](../docs/rubble3d-hall.png) | ![](../docs/rubble3d-boulder.png) |
| ![](../docs/rubble3d-caverns.png) | ![](../docs/rubble3d-court.png) |
| ![](../docs/rubble3d-classes.png) | ![](../docs/rubble3d-cards.png) |
| ![](../docs/rubble3d-foes.png) | ![](../docs/rubble3d-fungal.png) |
| ![](../docs/rubble3d-garden.png) | ![](../docs/rubble3d-limp.png) |

**Above ground.** A run begins in the village, in the Vale. It is one of seven lands that lie side by side: the Pale Peaks, the Barrows, Gloamwood,
the Vale, the Mire, the Dunes and the Cinders. Walk off the east or west edge of one and you are in the next. Each land has a pit into the dungeon,
a waystone, and several places of its own, out of 30 in all, such as a watchtower, a camp, a temple or a wreck. The further from the Vale, the harder. The sun
rises and sets, and lamps matter at night. Rain douses fires, thunderstorms set trees alight, and there is snow, ash, fog and wind.
Waystones, one in each land and on each layer, take you to any other you have touched, and sell one draught each. What you broke, opened or killed stays that way, but
holes you dug are filled in when you come back.

Five people live in the village; `E` talks to them. Hester has jobs on her board, up to three at a time: beasts to bring down, a keeper to kill, a waystone to wake, a depth to reach or
something lost to bring home, for gold, tools and mods. Bram sharpens your weapon, Tilda has broth, Osric and Pip know things. They hide from foes and from the night, and put the village back together,
ladders and all, when somebody blows it up.

Wolves surround you and leap when you look away, but keep from fire. Boars charge, and run their heads into walls. Crows fly off with your gold. Lurkers lie in
the bog and pull you in with their tongues, skates swim through sand, and ash wisps go out in water. A troll's wounds close unless you burn it. The dead in the mounds rise at night, and go back unless
the sun or a fire gets them, or you dig the mound up. Deer, hares and birds run from all of them, and make a meal. More beasts wander in with time.

**Below.** Each layer has two storeys of six rooms, laid out anew every time. Next to you they are as large as
RUBBLE's: up to sixteen of you long and ten high, with doors three high. Galleries, bridges and terraces make use of the height, and
what is up there is worth the climb. An arrow points to the pit that leads down; the stairs lead to it,
and so does a hole of your own. On every odd layer a boss guards the pit, which is sealed until it is dead. After the seventh
layer you can leave with the crown or go on, and below that it never ends.

**Together.** On the [web site](https://madadog.github.io/console/play.html?cart=rubble3d), up to four can play one run: press *Play together* and send the link.
Whoever opens it picks a class and stands next to you, at your level and with the boons still to choose. Names show where everyone is. Menus, maps and cards don't stop the others. Gold and finds go
to whoever is nearest, and everyone learns from every kill. Hold `E` next to a fallen friend for two seconds to bring them back with two fifths of their health; the run is over when nobody is left standing.
Whoever drops into the next layer, walks into the next land or uses a waystone takes everyone along. Nobody can come in during a trial. The run is saved with whoever sent the link.

![](../docs/rubble3d-together.png)

A world is too large to send, so whoever joins makes the same one from its number, and gets only what has changed there since, in a few kilobytes.

**What it is made of.** Sand and gravel pour and heap up, water and acid find their level, oil floats and burns, lava sets where water
meets it, fire climbs along beams and vines. What is cut off from everything else falls as one piece: it tumbles, breaks, settles and becomes
part of the ground. Hoppers of sand, tanks of water, boulders on stands and weights on chains hang where foes walk. Only what
comes at you by itself hurts you, not what you walk into or jump on.

Hold `Space` at a chain or at vines to climb, and `S` to slide down; a jump with a direction leaps off. A chain that hangs free swings, with whatever hangs from it, and gives way when you
walk into it. Whoever dies goes limp and can be cut apart, and a blast, a hard blow or a long fall knocks light foes off their feet until they get up again.

| Class | | Special |
|---|---|---|
| Sword | Slices crates, beams and chains clean through | A flying cut |
| Dagger | Quick, hits hard from behind, jumps twice | A step through foes that dazes them |
| Hammer | Slow, cracks stone and sends boulders flying | Shatters the ground all round |
| Spear | Long, narrow thrusts | Thrown, it pins foes; again calls it back |
| Bow | Hold to draw. Arrows drop, cut chains and catch fire | Arrows rain where you aim |
| Staff | Bolts of fire, frost, acid or sand, which stay behind | Pours a stream of it, then changes to the next |
| Pick | Weak, but eats through rock, and has more bombs | A dash through rock and foes |
| Flail | Hold to spin the ball up, let go to let it fly, through stone at full spin | Bites and yanks: the light come to you, you go to the heavy |
| Mason | Tears blocks out of walls and floors and throws them | A wall rises where you aim, and throws up whoever stands there |

**Who lives there.** The first layer is the Keep and the seventh the Hollow Court. Between them come five of the other eight places of RUBBLE, in an order of
their own each run: the Fungal Deep, the Sunken Halls, the Foundry, the Ossuary, the Glacial Halls, the Clockworks, the Buried City and the Caverns.
22 kinds of foe live down there, each with a trick of its own: spiders drop from the ceiling, burrowers come up under you, chests bite, shamans heal the others, husks get up
again unless they burn. Any of them can be an elite of seven sorts (swift, armored, molten, volatile, vampiric, frosted, splitting) or a
great one, larger and with one more trick. Deeper down there are five fiends: the Reaver, the Gazer, the Gravecaller, the Juggernaut and the Stalker.
Seven bosses take turns: the Warden or the Glutton on the first layer, the Brood Queen or the Worm on the third, the Smelter or the Engine on the fifth, and the Hollow King on the seventh. A shrine in each layer heals once. A run is written down every 20 seconds and when you pause: where everybody is, what is dug,
burnt and flooded, and what hangs or falls, so it goes on from there.

**What the layers are like.** Each place comes in three kinds, such as the Gaol or the High Towers of the Keep, and each of these 27 has a room of its own and machines that
belong to it. Many layers have a twist as well: flooded, dark, swarming, rich, light as a feather and so on. On fewer than half
of them there is one of 16 rare rooms: a garden, a hoard, a stone colossus, a ship, a game of chess, or a lamp, a fuse and a vault. Layers without a boss have
a trial: strike it, the doors shut, and after three waves you choose one of 13 relics, each of which changes a rule for the rest of the run.

**What you find.** The rules are RUBBLE's, with its numbers brought to scale. Each special grows at levels 4, 8 and 13. Each level gives
a choice of three boons out of 28. Twenty mods fit the weapon, up to three times each: they set fire, chill until foes freeze, poison, bleed,
jump as sparks, blow up, echo, fork, dig and so on. Cards say what a thing comes to at every level, for your class. Ten tools go in
your bag: bombs, a grapple, flasks of oil and frost, acid, planks for a bridge or a ladder, a drill, a blink stone, a rift and a decoy. Foes, chests
and broken gold pay coins. Every layer has an armory (a free mod), a pedlar, and a blood altar or a cache of tools.

| | Keyboard and mouse | Pad |
|---|---|---|
| Look, run | Mouse, `W A S D` | D-pad or stick (with Y held, look) |
| Jump, also off walls; held, climb chains and vines | `Space` | A |
| Dodge | `Shift` or `C` | B |
| Strike / special | Left click or `Z` / right click or `X` | X / Y + X |
| Use a tool / take out the next | `F`, `Q` or middle click / `R` or the wheel | Select / Y + Select |
| Open, drink, browse, choose a boon | `E` | Y + B |
| Own eyes / map | `V` / `Tab` or `M` | |
| Pause | `Esc` or `P` | Start |

`B` on the title screen has a bot play, `1` to `9` there show it on that layer, and `0` above ground.

**How it is built.** `cells.rs` is the grid and what happens in it by itself: only chunks in which something moves are looked at. `bodies.rs` has the
pieces that came loose and the hinges between some of them, `limp.rs` makes dolls of these and `hang.rs` chains, `site.rs` runs the two together with blasts and finds what hangs on nothing. `gen.rs` makes a layer, and `atlas.rs`, `lands.rs` and `marks.rs` a land and what stands on it, a bit
at a time, so that no frame takes too long, and in the memory of the layer before it. `actor.rs` is how anyone moves, `foes.rs`, `shots.rs` and `player.rs` how they fight,
`kinds.rs` lists them all, `crew.rs`, `lords.rs` and `wilds.rs` hold the tricks of foes, bosses and beasts, `dens.rs`, `own.rs`, `machines.rs`, `twists.rs` and `rares.rs` what makes one layer unlike the next, `trial.rs` and `relics.rs` the trials and what they give, `arms.rs`, `ladder.rs` and `specials.rs` hold the numbers, `tricks.rs` what mods, specials and tools do, `stalls.rs` the cards and what lies about,
`nav.rs` how they find the way, `run.rs` the rules, `realm.rs` what is remembered of each place, `keep.rs` how the one you are in is saved, `folk.rs`, `town.rs` and `mend.rs` the villagers, their jobs and their repairs, `sky.rs` and `airs.rs` the hours and the weather, and `bot.rs` plays. None of these call the console. `mesh.rs` turns chunks
into triangles, `light.rs` works out the light that is painted on them, `figure.rs`, `cast.rs` and `pelts.rs` build everybody out of boxes, and `scene.rs` draws it all in GL mode,
but for the rooms behind walls: it only goes on from a chunk to those that one can see through it.

```sh
cargo test -p rubble3d --release --target x86_64-unknown-linux-gnu
# How a bot of each class fares, and whether any doorway is stopped up:
SEEDS=3 cargo test -p rubble3d --release --target x86_64-unknown-linux-gnu survey -- --ignored --nocapture
SEEDS=8 cargo test -p rubble3d --release --target x86_64-unknown-linux-gnu blocked_ways -- --ignored --nocapture
```

The tests cover what pours and finds its level, what falls when it is cut off, walking over steps and rubble, jumping and
climbing, that every layer can be walked from top to pit, that each class can win a fight, that every foe hurts, can be killed and does its trick, that every special grows, every mod and tool does something and stalls take what they ask, that machines, twists, relics and trials work and every kind of dungeon has its own room, that nothing lodges in the way down, what is saved, and
that a bot gets through the first layer.
