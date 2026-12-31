// Runs a cart in a canvas. The browser runs the cart itself; the screen,
// input and sound chip are the console's own, compiled from web/src/lib.rs.

import { Card } from "./card.js";

/** Key codes as carts know them; see `input::key` in host/src/input.rs. */
const KEYS = {
  Backspace: 8, Tab: 9, Enter: 13, NumpadEnter: 13, Escape: 27, Space: 32,
  ArrowLeft: 128, ArrowRight: 129, ArrowUp: 130, ArrowDown: 131,
  ShiftLeft: 132, ShiftRight: 132, ControlLeft: 133, ControlRight: 133,
  AltLeft: 134, AltRight: 134, Delete: 135, Home: 136, End: 137,
  PageUp: 138, PageDown: 139, F1: 140, F2: 141, F3: 142, F4: 143,
  Minus: 45, Equal: 61, Comma: 44, Period: 46, Slash: 47, Semicolon: 59,
  Quote: 39, BracketLeft: 91, BracketRight: 93, Backslash: 92,
};
for (const c of "ABCDEFGHIJKLMNOPQRSTUVWXYZ") KEYS[`Key${c}`] = c.charCodeAt(0);
for (const c of "0123456789") KEYS[`Digit${c}`] = c.charCodeAt(0);
const ESCAPE = 27;
const CTRL = 133;

/** Bits of the virtual pad. */
export const PAD = { LEFT: 1, RIGHT: 2, UP: 4, DOWN: 8, A: 16, B: 32, X: 64, Y: 128, START: 256, SELECT: 512, MENU: 1024 };

/** Where a standard gamepad has each of them: by place, not by letter. */
const GAMEPAD = [
  [14, PAD.LEFT], [15, PAD.RIGHT], [12, PAD.UP], [13, PAD.DOWN],
  [0, PAD.A], [1, PAD.B], [2, PAD.X], [3, PAD.Y], [9, PAD.START], [8, PAD.SELECT], [16, PAD.MENU],
];
const STICK_ON = 0.5;
const STICK_OFF = 0.35;

const MAX_SAVE = 64 * 1024;
const LOG_LINES = 12;
/** The most `net_send` takes. */
const MAX_PACKET = 64;

const consoleModule = fetchBytes(new URL("amigo_web.wasm", import.meta.url)).then((b) => WebAssembly.compile(b));

async function fetchBytes(url) {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`${response.status} for ${url}`);
  return response.arrayBuffer();
}

/** Tells one version of a cart from another. */
async function hashOf(bytes) {
  // Only pages from https or this computer may do this, and only those can
  // play together.
  if (!crypto.subtle) return "";
  const hash = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
  return Array.from(hash.subarray(0, 12), (b) => b.toString(16).padStart(2, "0")).join("");
}

class Halt extends Error {}

export class Player {
  /**
   * `options.name` is what its save is kept under; without one, nothing is
   * saved. `options.interactive: false` is for looking at only: no input.
   * `options.onhalt(message, log)` is called if the cart breaks, `onquit()`
   * if it ends, and `onpause(paused)` and `ongrab(wanted, held)` on changes.
   */
  constructor(canvas, options = {}) {
    this.canvas = canvas;
    this.ctx = canvas.getContext("2d", { alpha: false });
    this.options = { interactive: true, ...options };
    this.running = false;
    this.paused = false;
    this.keysDown = new Set();
    this.keysTapped = new Set();
    /** What the buttons on the page hold. */
    this.touchPad = 0;
    this.touchTapped = 0;
    this.sticks = [];
    this.mouse = { x: 0, y: 0, inside: false, buttons: 0, tapped: 0, wheel: 0, dx: 0, dy: 0 };
    this.escapeFrames = 0;
    this.log = [];
    this.generation = 0;
    /** The others, while there are any: a Host or a Guest of together.js. */
    this.together = null;
    /** The share of the time that frames take, on average. */
    this.busy = 0.5;
    /** Whether the cart would let others join now. */
    this.door = false;
    if (this.options.interactive) this.listen();
  }

  /** Loads the cart and starts it from the beginning. */
  async start(url) {
    const generation = ++this.generation;
    this.running = false;
    const bytes = await fetchBytes(url);
    [this.cartModule, this.cartHash] = await Promise.all([WebAssembly.compile(bytes), hashOf(bytes)]);
    const consoleCode = await consoleModule;
    if (generation !== this.generation) return;
    this.boot(consoleCode);
  }

  restart() {
    if (!this.cartModule) return;
    const generation = ++this.generation;
    this.running = false;
    consoleModule.then((code) => generation === this.generation && this.boot(code));
  }

  boot(consoleCode) {
    this.log = [];
    this.memory = null;
    this.door = false;
    this.together?.reset();
    // Pages may only have a few cards, so this one is for every cart.
    this.card ??= new Card();
    this.con = new WebAssembly.Instance(consoleCode, { page: this.pageImports() }).exports;
    this.con.player_boot(crypto.getRandomValues(new Uint32Array(1))[0]);
    this.sound?.port.postMessage("clear");
    this.running = true;
    this.due = 0;
    this.last = undefined;
    this.setPaused(false);
    this.guarded(() => this.insert());
    const generation = this.generation;
    const loop = (now) => {
      if (generation !== this.generation || !this.running) return;
      this.tick(now);
      requestAnimationFrame(loop);
    };
    requestAnimationFrame(loop);
  }

  insert() {
    const cart = new WebAssembly.Instance(this.cartModule, this.cartImports()).exports;
    this.memory = cart.memory ?? null;
    this.update = cart.update ?? (() => {});
    this.draw = cart.draw ?? (() => {});
    cart._initialize?.();
    cart.init?.();
  }

  /** All the cart remembers. */
  cartMemory() {
    return new Uint8Array(this.memory.buffer).slice();
  }

  /** Starts the cart afresh, with what it remembers on another computer. */
  adopt(bytes) {
    this.guarded(() => {
      this.insert();
      const more = Math.ceil((bytes.length - this.memory.buffer.byteLength) / 65536);
      if (more > 0) this.memory.grow(more);
      const all = new Uint8Array(this.memory.buffer);
      all.set(bytes);
      all.fill(0, bytes.length);
    });
    this.due = 0;
    return this.running;
  }

  /** Goes on while nobody looks at the page, for the sake of the others. */
  playUnseen(on) {
    if (on === !!this.metronome) return;
    if (!on) {
      this.metronome.terminate();
      this.metronome = null;
      return;
    }
    // Pages that aren't looked at get no frames and few timers. Workers do.
    const code = new Blob(["setInterval(() => postMessage(0), 1000 / 60)"], { type: "text/javascript" });
    const url = URL.createObjectURL(code);
    this.metronome = new Worker(url);
    URL.revokeObjectURL(url);
    this.metronome.onmessage = () => document.hidden && this.running && this.tick(performance.now());
  }

  stop() {
    this.generation++;
    this.running = false;
    this.releasePointer();
  }

  setPaused(paused) {
    if (this.paused === paused) return;
    this.paused = paused;
    this.last = undefined;
    this.letGo();
    if (paused) this.releasePointer();
    this.options.onpause?.(paused);
  }

  // ---------------------------------------------------------------- memory

  cartBytes(ptr, len) {
    ptr >>>= 0;
    len >>>= 0;
    if (!this.memory || ptr + len > this.memory.buffer.byteLength) return null;
    return new Uint8Array(this.memory.buffer, ptr, len);
  }

  bytes(ptr, len) {
    return new Uint8Array(this.con.memory.buffer, ptr >>> 0, len >>> 0);
  }

  string(ptr, len) {
    return new TextDecoder().decode(this.bytes(ptr, len));
  }

  /** What web/src/lib.rs needs of the page. */
  pageImports() {
    return {
      cart_read: (from, len, to) => {
        const src = this.cartBytes(from, len);
        if (!src) return 0;
        this.bytes(to, len).set(src);
        return 1;
      },
      cart_write: (to, len, from) => {
        const dst = this.cartBytes(to, len);
        if (!dst) return 0;
        dst.set(this.bytes(from, len));
        return 1;
      },
      halt: (ptr, len) => {
        throw new Halt(this.string(ptr, len));
      },
      log: (ptr, len) => this.note(this.string(ptr, len)),
      ...this.card.imports(() => this.con.memory.buffer),
    };
  }

  /** What carts import: the console's functions as they are, and a few more. */
  cartImports() {
    const api = {};
    for (const [name, value] of Object.entries(this.con)) {
      if (typeof value === "function" && !name.startsWith("player_")) api[name] = value;
    }
    const at = (ptr, len) => {
      const bytes = this.cartBytes(ptr, len);
      if (!bytes) throw new Halt(`memory access 0x${(ptr >>> 0).toString(16)}+${len >>> 0} out of bounds`);
      return bytes;
    };
    api.trace = (ptr, len) => this.note(new TextDecoder().decode(at(ptr, len)));
    api.save = (ptr, len) => {
      const data = at(ptr, len);
      // A guest's game is somebody else's, and kept there.
      return data.length <= MAX_SAVE && !this.together?.guest && this.writeSave(data) ? 0 : -1;
    };
    api.load = (ptr, cap) => {
      const room = at(ptr, cap);
      const data = this.readSave();
      if (!data) return -1;
      const n = Math.min(data.length, room.length);
      room.set(data.subarray(0, n));
      return n;
    };
    api.net_open = (open) => void (this.door = open);
    api.net_seats = () => this.together?.seats() ?? 0;
    api.net_me = () => this.together?.seat ?? 0;
    api.net_token = (seat) => this.together?.tokenOf(seat) ?? 0;
    api.net_send = (ptr, len) => {
      const data = at(ptr, len);
      if (!this.together || data.length > MAX_PACKET) return -1;
      this.together.send(data.slice());
      return 0;
    };
    api.net_read = (seat, ptr, cap) => this.together?.read(seat, at(ptr, cap)) ?? 0;
    api.net_pending = () => this.together?.pending() ?? 0;
    api.net_spare = () => Math.round((1 - this.busy) * 100);
    api.net_hand = (kind, ptr, len) => void this.together?.hand?.(kind, at(ptr, len).slice());
    api.net_take = (ptr, cap) => this.together?.take?.(at(ptr, cap)) ?? 0;
    api.net_ready = () => void this.together?.ready?.();
    api.net_check = (hash) => void this.together?.checked(hash);
    // Carts from when the console was called Lumen ask for the old name.
    return { amigo: api, lumen: api };
  }

  note(line) {
    console.log(`[cart] ${line}`);
    this.log.push(line);
    if (this.log.length > LOG_LINES) this.log.shift();
  }

  // ----------------------------------------------------------------- saves

  readSave() {
    if (!this.options.name) return null;
    try {
      const text = localStorage.getItem(`amigo:${this.options.name}`);
      return text === null ? null : Uint8Array.from(atob(text), (c) => c.charCodeAt(0));
    } catch {
      return null;
    }
  }

  writeSave(data) {
    if (!this.options.name) return false;
    let text = "";
    for (let i = 0; i < data.length; i += 4096) text += String.fromCharCode(...data.subarray(i, i + 4096));
    try {
      localStorage.setItem(`amigo:${this.options.name}`, btoa(text));
      return true;
    } catch {
      // Private windows and full disks: the cart hears that it wasn't saved.
      return false;
    }
  }

  // ---------------------------------------------------------------- frames

  /** Runs `f`, and stops the cart if it breaks. */
  guarded(f) {
    try {
      f();
    } catch (e) {
      this.stop();
      const message = e instanceof Halt ? e.message : `trap: ${e.message}`;
      console.error(e);
      this.options.onhalt?.(message, this.log);
    }
  }

  fps() {
    return this.con.player_fps();
  }

  tick(now) {
    if (this.paused) return;
    const fps = this.fps();
    let dt = this.last === undefined ? 1 / fps : (now - this.last) / 1000;
    this.last = now;
    // As host/src/frontend.rs does: a 60 fps cart on a 60 Hz screen runs one
    // frame a refresh, whatever the jitter, and nobody catches up for long.
    if (Math.abs(dt * fps - 1) < 0.06) dt = 1 / fps;
    this.due += dt * fps * (this.together?.pace() ?? 1);
    const whole = Math.floor(this.due);
    this.due -= whole;
    const frames = this.together ? this.together.frames(whole, this.due) : Math.min(whole, 3);
    if (!frames) return;
    this.guarded(() => {
      const from = performance.now();
      for (let i = 0; i < frames; i++) {
        // Whoever has far to catch up does it a little at a time. With others,
        // only the last is drawn, or a slow computer would fall further behind.
        const last = i === frames - 1 || performance.now() - from > 30;
        this.frame(i === 0, last || (!this.together && frames <= 3));
        if (last) break;
      }
      this.show();
      const share = (performance.now() - from) / 1000 / Math.max(dt, 1 / fps);
      this.busy += (Math.min(share, 1) - this.busy) * 0.05;
    });
    if (this.running && this.con.player_quit()) {
      this.stop();
      this.options.onquit?.();
    }
  }

  frame(first, drawn = true) {
    const m = this.mouse;
    const keys = this.bytes(this.con.player_keys(), 256);
    keys.fill(0);
    for (const k of this.keysDown) keys[k] = 1;
    // Down and up again between two frames still counts.
    for (const k of this.keysTapped) keys[k] = 1;
    this.keysTapped.clear();
    if (this.escapeFrames > 0) {
      keys[ESCAPE] = 1;
      this.escapeFrames--;
    }
    this.con.player_begin_frame(
      this.touchPad | this.touchTapped | this.pollGamepads(), m.x, m.y, m.inside ? 1 : 0, m.buttons | m.tapped,
      first ? Math.sign(m.wheel) : 0, first ? m.dx : 0, first ? m.dy : 0,
    );
    this.touchTapped = 0;
    m.tapped = m.wheel = m.dx = m.dy = 0;
    this.together?.before();
    this.update();
    if (drawn) this.draw();
    this.together?.after();
    this.con.player_end_frame();
    this.sendSound();
  }

  show() {
    const [w, h] = [this.con.width(), this.con.height()];
    if (this.canvas.width !== w || this.canvas.height !== h) {
      this.canvas.width = w;
      this.canvas.height = h;
      this.options.onresize?.(w, h);
    }
    const at = this.con.player_screen();
    this.ctx.putImageData(new ImageData(new Uint8ClampedArray(this.con.memory.buffer, at, w * h * 4), w, h), 0, 0);
    if (!this.options.interactive) return;
    this.canvas.style.cursor = this.con.player_cursor() ? "" : "none";
    this.followGrab();
  }

  // ----------------------------------------------------------------- sound

  /** Browsers only allow this in answer to a click or a key. */
  async openSound() {
    if (this.audio) return this.audio.resume();
    try {
      this.audio = new AudioContext({ sampleRate: 48000, latencyHint: "interactive" });
      this.volume = this.audio.createGain();
      this.volume.gain.value = this.muted ? 0 : 1;
      this.volume.connect(this.audio.destination);
      await this.audio.audioWorklet.addModule(new URL("sound.js", import.meta.url));
      this.sound = new AudioWorkletNode(this.audio, "amigo-sound", { numberOfInputs: 0, outputChannelCount: [2] });
      this.sound.connect(this.volume);
      await this.audio.resume();
    } catch (e) {
      console.warn("no sound:", e);
    }
  }

  setMuted(muted) {
    this.muted = muted;
    if (this.volume) this.volume.gain.value = muted ? 0 : 1;
  }

  sendSound() {
    const len = this.con.player_sound_len();
    if (this.sound && len) {
      const samples = new Float32Array(this.con.memory.buffer, this.con.player_sound(), len).slice();
      this.sound.port.postMessage(samples, [samples.buffer]);
    }
    this.con.player_sound_taken();
  }

  // ----------------------------------------------------------------- input

  listen() {
    const c = this.canvas;
    c.tabIndex = 0;
    c.addEventListener("keydown", (e) => {
      const k = KEYS[e.code];
      if (!k || !this.running || this.paused || e.metaKey || (e.ctrlKey && (e.code === "KeyR" || e.code === "KeyL"))) return;
      e.preventDefault();
      this.keysDown.add(k);
      if (!e.repeat) this.keysTapped.add(k);
    });
    addEventListener("keyup", (e) => this.keysDown.delete(KEYS[e.code]));
    addEventListener("blur", () => this.letGo());
    c.addEventListener("blur", () => this.letGo());

    c.addEventListener("pointerdown", (e) => {
      if (!this.running || this.paused) return;
      c.focus({ preventScroll: true });
      e.preventDefault();
      if (!this.held()) c.setPointerCapture(e.pointerId);
      this.point(e);
      this.press(e.button);
      this.wantPointer();
    });
    // A second button while one is down comes as a move, with other `buttons`.
    c.addEventListener("pointermove", (e) => {
      const now = pageButtons(e.buttons);
      this.mouse.tapped |= now & ~this.mouse.buttons;
      this.mouse.buttons = now;
      // Several moves can come as one event; the motion is the sum of them.
      if (this.held() || e.pointerType === "mouse") {
        this.mouse.dx += e.movementX;
        this.mouse.dy += e.movementY;
      }
      this.point(e);
    });
    c.addEventListener("pointerup", (e) => {
      this.mouse.buttons = pageButtons(e.buttons);
      this.point(e);
      if (e.pointerType !== "mouse") this.mouse.inside = false;
    });
    c.addEventListener("pointercancel", () => (this.mouse.buttons = 0));
    c.addEventListener("pointerleave", () => (this.mouse.inside = false));
    c.addEventListener("contextmenu", (e) => e.preventDefault());
    c.addEventListener("wheel", (e) => {
      if (!this.running || this.paused || document.activeElement !== c) return;
      e.preventDefault();
      this.mouse.wheel -= e.deltaY;
    }, { passive: false });
    document.addEventListener("pointerlockchange", () => {
      if (!this.held() && this.con && this.con.player_cursor && this.grabbing) {
        // Esc gave the pointer back. The browser keeps that key for itself,
        // and carts expect to see it.
        this.grabbing = false;
        this.con.player_release_grab();
        this.escapeFrames = 2;
      }
      this.grabChanged();
    });
    // With Ctrl held in a game, Ctrl+W is easy to hit. Ask first.
    addEventListener("beforeunload", (e) => {
      if (this.running && this.keysDown.has(CTRL)) e.preventDefault();
    });
  }

  letGo() {
    this.keysDown.clear();
    this.keysTapped.clear();
    this.mouse.buttons = 0;
    this.touchPad = this.touchTapped = 0;
  }

  /** The buttons on the page now hold `bits`. */
  touch(bits) {
    this.touchTapped |= bits & ~this.touchPad;
    this.touchPad = bits;
  }

  press(button) {
    const bit = [1, 4, 2][button] ?? 0;
    this.mouse.buttons |= bit;
    this.mouse.tapped |= bit;
  }

  point(e) {
    if (this.held()) {
      this.mouse.inside = true;
      return;
    }
    const r = this.canvas.getBoundingClientRect();
    this.mouse.x = Math.floor(((e.clientX - r.left) / r.width) * this.canvas.width);
    this.mouse.y = Math.floor(((e.clientY - r.top) / r.height) * this.canvas.height);
    this.mouse.inside = this.mouse.x >= 0 && this.mouse.y >= 0 && this.mouse.x < this.canvas.width && this.mouse.y < this.canvas.height;
  }

  // Mouse-look: the cart asks to hold the pointer, and the browser allows it
  // only in answer to a click.

  held() {
    return document.pointerLockElement === this.canvas;
  }

  wantPointer() {
    // The cart gets to see the click before this can tell what it wants.
    this.askUntil = performance.now() + 500;
  }

  followGrab() {
    const wanted = !!this.con.mouse_grabbed();
    if (wanted && !this.held() && performance.now() < (this.askUntil ?? 0)) {
      this.askUntil = 0;
      // Refused right after Esc, in some browsers: the next click asks again.
      Promise.resolve(this.canvas.requestPointerLock?.()).catch(() => {});
    } else if (!wanted && this.held()) {
      this.releasePointer();
    }
    if (this.held()) this.grabbing = true;
    if (wanted !== this.wanted) {
      this.wanted = wanted;
      this.grabChanged();
    }
  }

  grabChanged() {
    this.options.ongrab?.(!!this.wanted, this.held());
  }

  releasePointer() {
    this.grabbing = false;
    if (this.held()) document.exitPointerLock();
  }

  pollGamepads() {
    if (!this.options.interactive || !document.hasFocus()) return 0;
    let all = 0;
    for (const pad of navigator.getGamepads?.() ?? []) {
      if (!pad?.connected || pad.mapping !== "standard") continue;
      let held = 0;
      for (const [i, bit] of GAMEPAD) if (pad.buttons[i]?.pressed) held |= bit;
      const [x, y] = pad.axes;
      const was = this.sticks[pad.index] ?? 0;
      let stick = 0;
      for (const [bit, v] of [[PAD.LEFT, -x], [PAD.RIGHT, x], [PAD.UP, -y], [PAD.DOWN, y]]) {
        if (v >= (was & bit ? STICK_OFF : STICK_ON)) stick |= bit;
      }
      this.sticks[pad.index] = stick;
      const both = PAD.START | PAD.SELECT;
      if ((held & both) === both) held = (held & ~both) | PAD.MENU;
      all |= held | stick;
    }
    return all;
  }
}

/** The browser's button bits, as carts have them: left 1, right 2, middle 4. */
function pageButtons(b) {
  return b & 7;
}
