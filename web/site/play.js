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
    await player.start(file);
  } catch (e) {
    $("go").disabled = false;
    return cover("Try again", `it could not be loaded (${e.message})`);
  }
  $("go").disabled = false;
  if (!player.running) return;
  $("cover").style.backgroundImage = "none";
  $("pause").disabled = $("restart").disabled = false;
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
  if (document.hidden && player.running) player.setPaused(true);
});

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
$("go").textContent = "Play";
$("go").focus({ preventScroll: true });
// For web/check.mjs, and for looking around in the browser's console.
window.player = player;
