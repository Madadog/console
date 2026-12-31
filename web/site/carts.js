// What the pages say about each cart in carts/.
// `pad`: plays with the ten-button pad alone, so buttons on a touch screen do.
// `together`: how many can play it together, by a link.

const REPO = "https://github.com/Madadog/console";

export const CARTS = [
  {
    id: "rubble", title: "RUBBLE", kind: "game", shot: "rubble-village.png", pad: true, together: 4, size: [384, 216],
    line: "A falling-sand world where every pixel is a material",
    about: "Seven lands side by side, with a dungeon under each. Sand pours, water levels out, fire spreads along beams, and anything solid can be broken off and becomes a rigid body. Pick one of nine classes and dig, alone or with up to three friends. Runs are kept as you play.",
    keys: [["A D or arrows", "Walk"], ["Space, W or up", "Jump, and again off a wall"], ["Left / right click, or J / K", "Strike / special"], ["Shift or L", "Dodge"], ["F / R", "Use a tool / take out the next"], ["E", "Talk, shops, waystones"], ["E, held", "Bring back a fallen friend"], ["M / P", "Map / pause"], ["B on the title screen", "Watch a bot play"]],
  },
  {
    id: "rubble3d", title: "RUBBLE 3D", kind: "game", shot: "rubble3d-village.png", pad: true, together: 4, size: [480, 270],
    line: "RUBBLE from inside: a world of small voxels that pour, burn and break",
    about: "Set out from a village with jobs to do, through seven lands by day and night, and dig, burn and flood your way down seven layers. You are fourteen voxels tall, and every one of the hundred million round you is a material: sand pours, water levels out, fire climbs along beams, and what is cut off falls as one piece and hurts whoever is under it. Nine classes, 28 boons, 20 weapon mods, ten tools, 13 relics, 27 kinds of dungeon with rare rooms, 35 kinds of foe and seven bosses, drawn by your graphics card. Play alone or with up to three friends. Your run is kept as you left it, holes and all.",
    keys: [["Mouse, W A S D", "Look and run"], ["Space", "Jump, also off walls. Hold it to climb chains and vines"], ["Shift or C", "Dodge: nothing hits you"], ["Left / right click, or Z / X", "Strike / special"], ["F / R", "Use a tool / take out the next"], ["E", "Open, drink, browse, choose a boon, use waystones"], ["E, held", "Bring back a fallen friend"], ["V / Tab", "Through your own eyes / map"], ["Esc", "Pause"], ["B on the title screen", "Watch a bot play"]],
  },
  {
    id: "topple", title: "TOPPLE", kind: "game", shot: "topple-falling.png", pad: true, size: [480, 270],
    line: "Get down the tower before it falls",
    about: "A tower on a floating island, and you are on the roof. A giant hits the foot of it, vermin eat the piers, stones fall from the sky. Run along walls, climb, slide, glide and swing from a hook to reach the boat. The tower bears its own weight, so it leans and falls where it is weakest, and you can ride the pieces down. Six towers, drawn by your graphics card.",
    keys: [["Mouse, W A S D", "Look and run"], ["Space", "Jump, also off walls; hold to glide"], ["Shift", "Slide; roll as you land"], ["Left click", "Mallet; in the air, looking down, through the floor"], ["Right click, held", "Hook and rope"], ["Q / E", "Bomb / prop up the ceiling"], ["Esc", "Pause"], ["Arrows", "Run and turn without a mouse"], ["B on the title screen", "Watch a bot play"]],
  },
  {
    id: "octave", title: "OCTAVE", kind: "game", shot: "octave-cisterns.png", pad: true, size: [480, 270],
    line: "A 3D dungeon of seven floors where every octahedron can be broken",
    about: "Ring the chimes, open the gate, beat the guardian and win back one note of the scale on each of seven floors. Walls break, roofs come down on whoever is under them, sand pours and lava sets. Four callings, eight songs, and gear to find. Your run is kept at the top of each floor.",
    keys: [["Mouse, W A S D", "Look and walk"], ["Left / right click, or Z / X", "Strike / sing"], ["Wheel or 1 to 8", "Choose a song"], ["Space / Shift", "Jump / dodge"], ["E / G", "Take, open, pray, buy / sell what lies there"], ["F", "Drink a flask"], ["Tab / Esc", "Map / pause and character sheet"], ["Arrows", "Walk and turn without a mouse"], ["B on the title screen", "Watch a bot play"]],
  },
  {
    id: "glean", title: "GLEAN", kind: "game", shot: "glean-boss.png", pad: false, size: [384, 216],
    line: "An action roguelike about stacking skills and runes",
    about: "Fight down through nine floors, and three more under them if you dare. Runes stack without limit, some pairs spell a word that does something new, and bosses guard relics that bend the whole build.",
    keys: [["WASD or arrows", "Move"], ["Left / right mouse, Q, E", "Cast skills 1 to 4 at the pointer"], ["Z X C V", "The same four, at the nearest foe"], ["Space or Shift", "Your ability, a roll to begin with"], ["F", "Auto-cast everything"], ["Tab / M", "Build sheet / map"], ["N", "Music on or off"], ["B on the main menu", "Watch a bot play"]],
  },
  {
    id: "dreamlog", title: "DREAMLOG", kind: "game", shot: "dreamlog-allotment.png", pad: true, size: [320, 180],
    line: "An adventure in which rewriting the dream changes the place",
    about: "Ellis Marr drove the last tram, and has not been past the front door for a long time. Write the nightmare down, change a word, and dream it again. It is about a fatal accident, guilt and being unable to leave home.",
    keys: [["Arrows", "Walk"], ["Z", "Look, take, talk, write"], ["X, held", "Hold still, and hold your breath"], ["A, held", "Hurry"], ["Enter", "The log"]],
  },
  {
    id: "sixfold", title: "SIXFOLD", kind: "game", shot: "sixfold-zenith.png", pad: true, size: [320, 180],
    line: "A platformer with six characters and nine stages",
    about: "A double jumper, a glider, a wall climber, a dasher, a gravity flipper and a grappler. Each can finish every stage. Collecting all 45 gems takes several of them.",
    keys: [["Arrows", "Run"], ["Z", "Jump"], ["X", "Your runner's move"], ["Down + Z", "Drop through a platform"], ["Enter", "Pause"]],
  },
  {
    id: "relay", title: "RELAY", kind: "game", shot: "shots/relay.png", pad: false, size: [320, 180],
    line: "A first-person shooter on a silent space station",
    about: "Clear three decks, from the docking ring down to the core, and take the lift at the end of each. The whole thing is a raycaster built from the console's own drawing calls.",
    keys: [["Mouse", "Look (Esc lets go of it and pauses)"], ["WASD, Shift", "Move, run"], ["Left click or Space", "Fire"], ["1 2 3, wheel, Q", "Pick a weapon"], ["Tab", "Map"], ["Arrows", "Turn without a mouse"]],
  },
  {
    id: "dodge", title: "DODGE", kind: "game", shot: "shots/dodge.png", pad: true, size: [160, 144],
    line: "Avoid the rocks, catch the stars",
    about: "A small complete game, and a good first one to read: sprites, a tilemap, fill patterns and a saved high score.",
    keys: [["Arrows", "Move"], ["Z or Enter", "Start"]],
  },
  {
    id: "solids", title: "SOLIDS", kind: "demo", shot: "solids.png", pad: true, size: [480, 270],
    line: "An island in the sky, drawn by your graphics card",
    about: "Textured blocks and ramps, lamps, fog and water, with up to 3200 stones going round. One key changes between the graphics card and the console's own software 3D, which draws the same calls.",
    keys: [["Left / right", "Turn"], ["Up / down", "More or fewer stones"], ["Z", "Graphics card or software"], ["X", "Smooth or square texels"]],
  },
  {
    id: "loopbox", title: "LOOPBOX", kind: "demo", shot: "loopbox.png", pad: false, touch: true, size: [320, 180],
    line: "A four-track step sequencer for the mouse",
    about: "Lead, bass, pad and drums, each on a channel of the sound chip. The pattern is saved as you edit.",
    keys: [["Click or drag in the grid", "Place notes"], ["Right-drag", "Erase"], ["Drag a knob, or wheel over it", "Cutoff, resonance, volume, tempo"], ["Space", "Play and stop"], ["1 to 4", "Pick a track"], ["C", "Clear it"]],
  },
  {
    id: "showcase", title: "SHOWCASE", kind: "demo", shot: "shapes.png", pad: true, size: [320, 180],
    line: "Every drawing function, in every resolution",
    about: "Four pages of shapes, images, textures and colour, in both colour modes.",
    keys: [["Left / right", "Page"], ["Z", "Next resolution"], ["X", "Indexed or RGBA"]],
  },
  {
    id: "plasma", title: "PLASMA", kind: "demo", shot: "plasma.png", pad: true, size: [320, 180],
    line: "One effect, two ways",
    about: "Per-pixel RGBA with additive glows, and indexed colour with a cycling palette.",
    keys: [["Z", "Indexed or RGBA"], ["X", "Next resolution"]],
  },
  {
    id: "bounce", title: "BOUNCE", kind: "demo", shot: "shots/bounce.png", pad: true, size: [128, 128], source: "carts/wat/bounce.wat",
    line: "A cart in WebAssembly text, by hand",
    about: "The raw interface between a cart and the console, with no SDK in between.",
    keys: [["Z, held", "Go faster"]],
  },
  {
    id: "hello_c", title: "HELLO C", kind: "demo", shot: "shots/hello_c.png", pad: true, size: [160, 90], source: "carts/c/hello.c",
    line: "The smallest cart in C",
    about: "One header, three functions and no standard library.",
    keys: [],
  },
];

export const sourceOf = (cart) => `${REPO}/${cart.source ? "blob" : "tree"}/main/${cart.source ?? `carts/${cart.id}`}`;
/** Screenshots are the ones in docs/, or in shots/ where docs/ has none. */
export const shotOf = (cart) => (cart.shot.includes("/") ? cart.shot : `docs/${cart.shot}`);
