// Playing one cart together. Everyone runs all of it, and only what each of
// them presses is sent. Whoever's game it is, the host, says which presses
// belong to which frame, and sends whoever joins a copy of the cart's memory.
// See "Playing together" in the README.

/** Raise this when anything about the messages changes. */
const VERSION = 1;
const SEATS = 4;
/** In the seats a cart sees: somebody is on their way. */
const COMING = 1 << 8;
const PACKET = 64;
/** Bytes of a seat's packets in one frame. The rest waits for the next. */
const PER_FRAME = 2000;
const PART = 16 * 1024;
/** Milliseconds without a word from a guest until their seat is empty. */
const SILENT = 5000;
/** Milliseconds between one repair of a guest's copy and the next. */
const REPAIR = 5000;
/** Frames a guest may be behind before a new copy is quicker. */
const HOPELESS = 900;

const HELLO = 1, KEYS = 2, READY = 3, ASTRAY = 4;
const WELCOME = 10, REFUSED = 11, COPY = 12, PIECE = 13, FRAME = 14, NEWS = 15, BYE = 16;

const say = (kind, what) => {
  const text = new TextEncoder().encode(JSON.stringify(what));
  const bytes = new Uint8Array(text.length + 1);
  bytes[0] = kind;
  bytes.set(text, 1);
  return bytes;
};
const heard = (bytes) => {
  try {
    return JSON.parse(new TextDecoder().decode(bytes.subarray(1))) ?? {};
  } catch {
    return {};
  }
};

async function through(stream, bytes) {
  return new Uint8Array(await new Response(new Blob([bytes]).stream().pipeThrough(stream)).arrayBuffer());
}

/** Tells whoever comes back from somebody new: a number kept in this browser. */
function myToken() {
  const fresh = () => crypto.getRandomValues(new Uint32Array(1))[0] || 1;
  try {
    const old = Number(localStorage.getItem("amigo:me"));
    if (old > 0 && old < 2 ** 32) return old;
    const token = fresh();
    localStorage.setItem("amigo:me", token);
    return token;
  } catch {
    return fresh();
  }
}

/** One frame's presses, as everyone gets them. */
function packFrame({ n, seats, tokens, words, check }) {
  const size = 1 + 4 + 2 + SEATS * 4 + 9 + words.reduce((sum, w) => sum + 2 + w.length, 0);
  const bytes = new Uint8Array(size);
  const v = new DataView(bytes.buffer);
  bytes[0] = FRAME;
  v.setUint32(1, n);
  v.setUint16(5, seats);
  tokens.forEach((t, i) => v.setUint32(7 + i * 4, t));
  let at = 7 + SEATS * 4;
  v.setUint8(at, check ? 1 : 0);
  v.setUint32(at + 1, check?.n ?? 0);
  v.setInt32(at + 5, check?.hash ?? 0);
  at += 9;
  for (const w of words) {
    v.setUint16(at, w.length);
    bytes.set(w, at + 2);
    at += 2 + w.length;
  }
  return bytes;
}

function unpackFrame(bytes) {
  const v = new DataView(bytes.buffer, bytes.byteOffset, bytes.length);
  let at = 7 + SEATS * 4;
  const frame = {
    n: v.getUint32(1),
    seats: v.getUint16(5),
    tokens: Array.from({ length: SEATS }, (_, i) => v.getUint32(7 + i * 4)),
    check: v.getUint8(at) ? { n: v.getUint32(at + 1), hash: v.getInt32(at + 5) } : null,
    words: [],
  };
  at += 9;
  for (let i = 0; i < SEATS; i++) {
    const len = v.getUint16(at);
    frame.words.push(bytes.subarray(at + 2, at + 2 + len));
    at += 2 + len;
  }
  return frame;
}

const NOBODY = { n: 0, seats: 0, tokens: [0, 0, 0, 0], words: [], check: null };

/** What the cart hears, the same for the host and for guests. */
class Side {
  constructor(player) {
    this.player = player;
    this.token = myToken();
    this.now = NOBODY;
    this.seat = 0;
    /** What to tell the page, whenever it changes. */
    this.onchange = null;
  }
  seats() {
    return this.now.seats;
  }
  tokenOf(seat) {
    return this.now.tokens[seat] ?? 0;
  }
  read(seat, room) {
    const words = this.now.words[seat] ?? [];
    const n = Math.min(words.length, room.length);
    room.set(words.subarray(0, n));
    return n;
  }
}

/** For whoever's game it is. */
export class Host extends Side {
  constructor(player) {
    super(player);
    this.guests = new Map();
    this.live = false;
    this.n = 0;
    this.mine = [];
    this.check = null;
    player.together = this;
  }

  meet(peer) {
    peer.onmessage = (bytes) => this.hear(peer, bytes);
    peer.onclose = () => this.lose(peer);
  }

  lose(peer) {
    if (this.guests.delete(peer)) this.onchange?.();
  }

  hear(peer, bytes) {
    const guest = this.guests.get(peer);
    if (guest) guest.last = performance.now();
    switch (bytes[0]) {
      case HELLO:
        return guest ? undefined : this.greet(peer, heard(bytes));
      case KEYS:
        if (guest && bytes.length <= PACKET + 1 && guest.words.length < 600) guest.words.push(bytes.slice(1));
        return;
      case READY:
        if (guest?.state === "copying") {
          guest.state = "in";
          guest.seated = true;
          this.onchange?.();
        }
        return;
      case ASTRAY:
        // Something went another way over there. A new copy puts it right.
        if (guest) guest.astray = true;
        return;
      case BYE:
        return peer.close();
    }
  }

  greet(peer, hello) {
    const refuse = (why) => peer.send(say(REFUSED, { why }));
    if (hello.version !== VERSION || hello.cart !== this.player.cartHash) return refuse("version");
    let token = Number.isInteger(hello.token) && hello.token > 0 && hello.token < 2 ** 32 ? hello.token : 1;
    for (const [p, g] of this.guests) {
      if (g.token !== token) continue;
      // The same browser again. Either the old line is dead, or this is a second
      // line to the same page, or another page.
      if (performance.now() - g.last > 2500) p.close();
      else if (g.page === hello.page) return;
      else token = crypto.getRandomValues(new Uint32Array(1))[0] || 1;
    }
    const taken = [...this.guests.values()].map((g) => g.seat);
    const seat = [1, 2, 3].find((s) => !taken.includes(s));
    if (!seat) return refuse("full");
    this.guests.set(peer, { seat, token, page: hello.page, seated: false, state: "waiting", words: [], last: performance.now(), copied: -Infinity });
    peer.send(say(WELCOME, { seat, open: this.player.door }));
    this.onchange?.();
  }

  /** Before a frame: what belongs to it, for everyone. */
  before() {
    if (!this.live) return;
    const words = Array.from({ length: SEATS }, () => new Uint8Array(0));
    const tokens = [this.token, 0, 0, 0];
    let seats = 1;
    words[0] = join(this.mine);
    for (const g of this.guests.values()) {
      if (!g.seated || performance.now() - g.last > SILENT) {
        seats |= COMING;
        g.words.length = 0;
        continue;
      }
      seats |= 1 << g.seat;
      tokens[g.seat] = g.token;
      words[g.seat] = join(g.words);
    }
    this.now = { n: ++this.n, seats, tokens, words, check: this.check };
    this.check = null;
    const bytes = packFrame(this.now);
    for (const [p, g] of this.guests) if (g.state !== "waiting") p.send(bytes);
  }

  /** After a frame: those who wait get a copy of how things stand. */
  after() {
    const open = this.player.door;
    if (open !== this.wasOpen) {
      this.wasOpen = open;
      this.tell({ open });
      if (!open) for (const g of this.guests.values()) Object.assign(g, { state: "waiting", seated: false });
    }
    if (open) {
      for (const g of this.guests.values()) {
        if (g.astray && g.state === "in" && performance.now() - g.copied > REPAIR) g.state = "waiting";
      }
      const waiting = [...this.guests].filter(([, g]) => g.state === "waiting");
      if (waiting.length) this.copy(waiting);
    }
    this.live = open && this.guests.size > 0;
    if (!this.live) {
      this.now = NOBODY;
      this.mine.length = 0;
    }
  }

  async copy(waiting) {
    const memory = this.player.cartMemory();
    const n = this.n;
    for (const [, g] of waiting) Object.assign(g, { state: "copying", copied: performance.now(), astray: false });
    this.onchange?.();
    const packed = await through(new CompressionStream("gzip"), memory);
    this.lastCopy = { size: memory.length, packed: packed.length };
    for (const [p, g] of waiting) {
      const parts = [say(COPY, { n, seat: g.seat, size: memory.length, packed: packed.length })];
      for (let at = 0; at < packed.length; at += PART) {
        const part = new Uint8Array(Math.min(PART, packed.length - at) + 1);
        part[0] = PIECE;
        part.set(packed.subarray(at, at + PART), 1);
        parts.push(part);
      }
      p.sendAll(parts);
    }
  }

  tell(news) {
    for (const p of this.guests.keys()) p.send(say(NEWS, news));
  }

  paused(paused) {
    this.tell({ paused });
  }

  /** The cart starts over. */
  reset() {
    this.live = this.wasOpen = false;
    this.now = NOBODY;
    this.mine = [];
    for (const g of this.guests.values()) Object.assign(g, { state: "waiting", seated: false });
    this.tell({ open: false });
  }

  send(bytes) {
    if (this.live) this.mine.push(bytes);
  }

  checked(hash) {
    this.check = { n: this.n, hash };
  }

  pace() {
    return 1;
  }

  frames(due) {
    return Math.min(due, 3);
  }

  close() {
    for (const p of this.guests.keys()) {
      p.send(new Uint8Array([BYE]));
      p.close();
    }
    this.guests.clear();
    this.live = false;
    this.now = NOBODY;
    if (this.player.together === this) this.player.together = null;
  }
}

/** Joins packets, but no more than the cart has room for; those stay. */
function join(words) {
  let size = 0;
  let n = 0;
  while (n < words.length && size + words[n].length <= PER_FRAME) size += words[n++].length;
  const all = new Uint8Array(size);
  let at = 0;
  for (const w of words.splice(0, n)) {
    all.set(w, at);
    at += w.length;
  }
  return all;
}

/** For whoever opened the link. */
export class Guest extends Side {
  constructor(player) {
    super(player);
    this.guest = true;
    this.host = null;
    this.queue = [];
    /** Frames to keep in hand, against a line that stutters. */
    this.spare = 2;
    /** One's own packets on their way round: how long each is, and since when. */
    this.sent = [];
    this.lag = 0;
    /** Frames since this copy was found wanting, for when a better one comes. */
    this.kept = null;
    this.page = crypto.getRandomValues(new Uint32Array(1))[0];
    this.peers = new Set();
    this.checks = new Map();
    /** looking, waiting, copying, playing, paused, gone, full, version */
    this.state = "looking";
    player.together = this;
  }

  become(state) {
    if (this.state === state) return;
    this.state = state;
    this.onchange?.();
  }

  meet(peer) {
    peer.onmessage = (bytes) => this.hear(peer, bytes);
    peer.onclose = () => {
      this.peers.delete(peer);
      if (this.host !== peer) return;
      this.host = null;
      this.playing = false;
      this.become("gone");
    };
    this.peers.add(peer);
    this.knock();
    this.knocking ??= setInterval(() => this.knock(), 1000);
  }

  /** Anyone may turn out to be the host, and the first word can get lost. */
  knock() {
    if (this.host) return;
    const hello = say(HELLO, { version: VERSION, token: this.token, page: this.page, cart: this.player.cartHash });
    for (const p of this.peers) if (!p.refused) p.send(hello);
  }

  async hear(peer, bytes) {
    if (bytes[0] === REFUSED && !this.host) {
      peer.refused = true;
      return this.become(heard(bytes).why === "full" ? "full" : "version");
    }
    if (bytes[0] === WELCOME && !this.host) {
      this.host = peer;
      this.queue = [];
      return this.become(heard(bytes).open ? "copying" : "waiting");
    }
    if (peer !== this.host) return;
    switch (bytes[0]) {
      case NEWS: {
        const { open, paused } = heard(bytes);
        if (open === false) {
          this.playing = false;
          this.become("waiting");
        }
        if (paused !== undefined && this.playing) this.become(paused ? "paused" : "playing");
        return;
      }
      case COPY: {
        const { n, seat, size, packed } = heard(bytes);
        // Nobody gets to fill this computer's memory.
        if (!(size <= 512 * 2 ** 20 && packed <= size + 2 ** 20)) return;
        this.coming = { n, seat, size, packed, parts: [], got: 0 };
        if (!this.playing) this.become("copying");
        return;
      }
      case PIECE: {
        const c = this.coming;
        if (!c) return;
        c.parts.push(bytes.subarray(1));
        c.got += bytes.length - 1;
        this.onchange?.();
        if (c.got < c.packed) return;
        this.coming = null;
        const memory = await through(new DecompressionStream("gzip"), new Blob(c.parts)).catch(() => null);
        if (peer !== this.host) return;
        // Something is wrong with this line. Hang up, and knock again.
        if (memory?.length !== c.size) return peer.close();
        return this.settle(c, memory);
      }
      case FRAME: {
        const frame = unpackFrame(bytes);
        this.queue.push(frame);
        this.kept?.push(frame);
        return;
      }
      case BYE:
        return peer.close();
    }
  }

  /** Goes on from the host's copy of the game. */
  settle({ n, seat }, memory) {
    this.queue = (this.kept ?? this.queue).filter((f) => f.n > n);
    this.kept = null;
    this.seat = seat;
    this.checks.clear();
    this.sent = [];
    this.now = NOBODY;
    if (!this.player.adopt(memory)) return this.host.close();
    this.playing = true;
    this.host.send(new Uint8Array([READY]));
    this.become("playing");
  }

  // The line stutters, and no two clocks are quite the same. So there are a few
  // frames in hand, and this goes a little faster or slower to keep it so.

  pace() {
    return 1 + Math.max(-0.05, Math.min(0.15, (this.queue.length - this.spare) * 0.02));
  }

  /** How many frames to run now. All but the last few go undrawn. */
  frames(due) {
    if (!this.playing) return 0;
    const have = this.queue.length;
    if (!have) {
      if (due && !this.dry) this.spare = Math.min(this.spare + 1, 10);
      this.dry = true;
      return 0;
    }
    this.dry = false;
    this.spare = Math.max(1.5, this.spare - 0.002 * due);
    if (have > HOPELESS) this.stray();
    return have > 20 ? have - Math.ceil(this.spare) : Math.min(due, have, 3);
  }

  before() {
    this.now = this.queue.shift() ?? NOBODY;
    // How long one's own keys take to come round.
    for (let left = this.now.words[this.seat]?.length ?? 0; left > 0 && this.sent.length; ) {
      const [size, since] = this.sent.shift();
      left -= size;
      this.lag += (performance.now() - since - this.lag) * 0.05;
    }
    const check = this.now.check;
    if (check && this.checks.has(check.n)) {
      if (this.checks.get(check.n) !== check.hash) this.stray(check.n);
      this.checks.clear();
    }
  }

  after() {}

  stray(n = 0) {
    if (performance.now() - (this.strayed ?? -Infinity) < REPAIR) return;
    this.strayed = performance.now();
    this.kept = [...this.queue];
    this.repairs = (this.repairs ?? 0) + 1;
    console.warn(n ? `this copy went another way by frame ${n}` : "too far behind");
    this.host?.send(new Uint8Array([ASTRAY]));
  }

  paused() {}
  reset() {}

  send(bytes) {
    const word = new Uint8Array(bytes.length + 1);
    word[0] = KEYS;
    word.set(bytes, 1);
    if (this.host?.send(word) && this.sent.length < 600) this.sent.push([bytes.length, performance.now()]);
  }

  checked(hash) {
    this.checks.set(this.now.n, hash);
  }

  close() {
    clearInterval(this.knocking);
    this.host?.send(new Uint8Array([BYE]));
    this.host?.close();
    this.playing = false;
    if (this.player.together === this) this.player.together = null;
  }
}
