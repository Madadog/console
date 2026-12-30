import { CARTS, shotOf, sourceOf } from "./carts.js";
import { PAD, Player } from "./player.js";

const $ = (id) => document.getElementById(id);
const wanted = new URLSearchParams(location.search).get("cart");
const cart = CARTS.find((c) => c.id === wanted) ?? CARTS[0];
const file = `carts/${cart.id}.wasm`;

document.title = `${cart.title} on Amigo`;
$("title").textContent = cart.title;
$("about").textContent = cart.about;
$("download").href = file;
$("source").href = sourceOf(cart);
for (const [key, what] of cart.keys) {
  const row = $("keys").insertRow();
  row.append(Object.assign(document.createElement("th"), { scope: "row", textContent: key }));
  row.insertCell().textContent = what;
}
if (!cart.pad) $("padnote").textContent = "Your progress is saved in this browser.";
if (!cart.keys.length) $("padnote").textContent = "Nothing to press here. It only draws.";
$("cover").style.backgroundImage = `url("${shotOf(cart)}")`;

const canvas = $("canvas");
const touch = matchMedia("(pointer: coarse)").matches;
const player = new Player(canvas, {
  name: cart.id,
  onpause(paused) {
    player.together?.paused(paused);
    $("pause").textContent = paused ? "Resume" : "Pause";
    cover(paused ? "Resume" : null);
  },
  onhalt(message, log) {
    ended();
    cover("Restart", message, log);
  },
  onquit() {
    ended();
    cover("Play again");
  },
  onresize: fit,
  ongrab(want, held) {
    $("hint").hidden = !want || held || touch;
  },
});

/** Puts a button over the screen, and what went wrong if anything did. */
function cover(label, message, log = []) {
  $("cover").hidden = !label;
  if (!label) return canvas.focus({ preventScroll: true });
  $("go").textContent = label;
  $("trouble").hidden = !message;
  $("message").textContent = message ? `The cart stopped: ${message}` : "";
  $("log").textContent = log.join("\n");
}

function ended() {
  $("pause").disabled = true;
  $("hint").hidden = true;
}

async function begin() {
  // Right away, while the browser still counts this as a click.
  player.openSound();
  $("go").disabled = true;
  $("go").textContent = "Loading";
  try {
    if (joining) await join();
    else await player.start(file);
  } catch (e) {
    $("go").disabled = false;
    return cover("Try again", `it could not be loaded (${e.message})`);
  }
  $("go").disabled = false;
  if (!player.running) return;
  $("cover").style.backgroundImage = "none";
  $("pause").disabled = $("restart").disabled = !!player.together?.guest;
  $("invite").disabled = false;
  cover(null);
}

$("go").addEventListener("click", () => {
  if (player.running && player.paused) player.setPaused(false);
  else if (player.cartModule) restart();
  else begin();
});

function restart() {
  $("pause").disabled = false;
  cover(null);
  player.restart();
}

$("restart").addEventListener("click", restart);
$("pause").addEventListener("click", () => player.setPaused(!player.paused));
$("mute").addEventListener("click", () => {
  player.setMuted(!player.muted);
  $("mute").setAttribute("aria-pressed", player.muted);
  if (player.running && !player.paused) canvas.focus({ preventScroll: true });
});
const full = () => document.fullscreenElement ?? document.webkitFullscreenElement;
if (!$("stage").requestFullscreen && !$("stage").webkitRequestFullscreen) $("full").hidden = true;
$("full").addEventListener("click", () => {
  const stage = $("stage");
  if (full()) (document.exitFullscreen ?? document.webkitExitFullscreen).call(document);
  else (stage.requestFullscreen ?? stage.webkitRequestFullscreen).call(stage);
  if (player.running && !player.paused) canvas.focus({ preventScroll: true });
});
for (const name of ["fullscreenchange", "webkitfullscreenchange"]) {
  document.addEventListener(name, () => {
    $("full").textContent = full() ? "Leave full screen" : "Full screen";
    fit();
  });
}
document.addEventListener("visibilitychange", () => {
  // Others may be playing on.
  if (document.hidden && player.running && !player.together) player.setPaused(true);
  if (document.hidden) player.letGo();
});

// ------------------------------------------------------------ playing together

const COLOURS = ["yellow", "blue", "green", "pink"];
let link = null;

/** Lets others in by a link. The same one for as long as the page is open. */
async function invite() {
  const [{ Host }, { Link, newCode }] = await Promise.all([import("./together.js"), import("./link.js")]);
  const code = newCode();
  const host = new Host(player);
  link = new Link(code, (peer) => host.meet(peer));
  host.onchange = showGuests;
  player.playUnseen(true);
  const at = new URL(location.pathname, location.href);
  at.search = `?cart=${cart.id}`;
  at.hash = `join=${code}`;
  $("link").value = at.href;
  showGuests();
}

function showGuests() {
  const guests = [...(player.together?.guests?.values() ?? [])].sort((a, b) => a.seat - b.seat);
  const say = guests.map((g) => `P${g.seat + 1} (${COLOURS[g.seat]}) ${g.state === "in" ? "is here" : player.door ? "is on the way" : "is waiting for you to start"}`);
  $("who").textContent = say.length ? `${say.join(". ")}.` : "Nobody has joined yet.";
  $("invite").textContent = guests.length ? `Playing together: ${guests.length + 1}` : "Play together";
}

async function copyLink() {
  $("link").select();
  try {
    await navigator.clipboard.writeText($("link").value);
  } catch {
    if (!document.execCommand("copy")) return;
  }
  $("copy").textContent = "Copied";
  setTimeout(() => ($("copy").textContent = "Copy link"), 2000);
}

function endSharing() {
  player.together?.close();
  link?.close();
  link = null;
  player.playUnseen(false);
  $("party").hidden = true;
  $("invite").setAttribute("aria-expanded", "false");
  $("invite").textContent = "Play together";
}

const joining = cart.together ? new URLSearchParams(location.hash.slice(1)).get("join") : null;
addEventListener("hashchange", () => location.reload());
// Says goodbye, so that nobody waits for this page.
addEventListener("pagehide", () => player.together?.close());

const NEWS = {
  looking: "Looking for your friend's game",
  waiting: "Your friend is choosing what to play. You join as soon as they start.",
  copying: "Getting the game as it is now",
  paused: "Your friend has paused the game",
  gone: "The connection to your friend is gone. If they still have the game open, this comes back by itself.",
  full: "This game is full. Four can play at a time.",
  version: "Your friend has another version of this game open. Ask them to reload their page and send you a new link.",
};

/** Joins somebody else's game. */
async function join() {
  const [{ Guest }, { Link, isCode }] = await Promise.all([import("./together.js"), import("./link.js")]);
  if (!isCode(joining)) throw new Error("the link is not complete");
  const guest = new Guest(player);
  const veil = (text) => {
    $("veil").hidden = !text;
    $("veil").textContent = text ?? "";
  };
  guest.onchange = () => {
    const c = guest.coming;
    veil(guest.state === "copying" && c ? `${NEWS.copying}: ${Math.floor((c.got / c.packed) * 100)}%` : NEWS[guest.state]);
    if (guest.state === "playing") canvas.focus({ preventScroll: true });
  };
  guest.onchange();
  setTimeout(() => {
    if (guest.state === "looking") veil("Still looking. Is your friend's page open, and is this the newest link? Some networks, such as those of offices and a few mobile ones, don't let two browsers connect.");
  }, 25000);
  // Only once there is a cart to compare with the host's.
  await player.start(file);
  link ??= new Link(joining, (peer) => guest.meet(peer));
  player.playUnseen(true);
}

if (cart.together && !joining && window.RTCPeerConnection && crypto.subtle) {
  $("invite").hidden = false;
  $("invite").disabled = true;
}
$("invite").addEventListener("click", async () => {
  const show = $("party").hidden;
  if (show && !link) {
    try {
      await invite();
    } catch (e) {
      console.error(e);
      return;
    }
  }
  $("party").hidden = !show;
  $("invite").setAttribute("aria-expanded", show);
  if (show) copyLink();
});
$("copy").addEventListener("click", copyLink);
$("end").addEventListener("click", endSharing);

// ------------------------------------------------------------- touch screens

if (touch && cart.pad && cart.keys.length) {
  const pad = $("pad");
  pad.hidden = false;
  const fingers = new Map();
  // By where each finger is, so that a thumb can roll from one to the next.
  const feel = (e) => {
    const button = document.elementFromPoint(e.clientX, e.clientY)?.closest("[data-pad]");
    fingers.set(e.pointerId, button);
    hold();
  };
  const hold = () => {
    const held = new Set(fingers.values());
    let bits = 0;
    for (const b of pad.querySelectorAll("[data-pad]")) {
      b.classList.toggle("held", held.has(b));
      if (held.has(b)) bits |= PAD[b.dataset.pad];
    }
    player.touch(bits);
  };
  pad.addEventListener("pointerdown", (e) => {
    e.preventDefault();
    e.target.releasePointerCapture?.(e.pointerId);
    feel(e);
  });
  pad.addEventListener("pointermove", (e) => fingers.has(e.pointerId) && feel(e));
  for (const name of ["pointerup", "pointercancel"]) {
    addEventListener(name, (e) => fingers.delete(e.pointerId) && hold());
  }
  pad.addEventListener("contextmenu", (e) => e.preventDefault());
}
$("needs").hidden = !touch || cart.pad || !!cart.touch;

// ------------------------------------------------------------------- its size

/** As big as fits, with every pixel of the cart the same size if it can be. */
function fit() {
  const box = $("screen").getBoundingClientRect();
  const [w, h] = player.running ? [canvas.width, canvas.height] : cart.size;
  const dots = devicePixelRatio || 1;
  let scale = Math.min(box.width / w, box.height / h) * dots;
  if (scale >= 3) scale = Math.floor(scale);
  canvas.style.width = `${(w * scale) / dots}px`;
  canvas.style.height = `${(h * scale) / dots}px`;
}
new ResizeObserver(fit).observe($("screen"));

$("go").disabled = false;
$("go").textContent = joining ? "Join the game" : "Play";
$("go").focus({ preventScroll: true });
// For web/check.mjs, and for looking around in the browser's console.
window.player = player;
