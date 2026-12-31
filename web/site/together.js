// Playing one cart together. Everyone runs all of it, and only what each of
// them presses is sent. Whoever's game it is, the host, says which presses
// belong to which frame, and sends whoever joins a copy of the cart's memory.
// See "Playing together" in the README.
//
// A cart with too much memory for that sees to it by itself (`net_open(2)`): it
// says what somebody who comes should get ready first, a PLACE, and when they
// have, it hands over the rest in a few bytes.

/** Raise this when anything about the messages changes. */
const VERSION = 3;
const SEATS = 4;
/** In the seats a cart sees: somebody is on their way. */
const COMING = 1 << 8;
/** The cart should hand things over in this frame. */
const WANTED = 1 << 9;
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

const HELLO = 1, KEYS = 2, READY = 3, ASTRAY = 4, PREPARED = 5;
const WELCOME = 10, REFUSED = 11, COPY = 12, PIECE = 13, FRAME = 14, NEWS = 15, BYE = 16, PLACE = 17;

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

/** Bytes that surely go in one piece over any line. */
const WHOLE = 1100;
/** How many times something is said in quick succession, and how many of those
 * go together in one message that can't get lost. */
const TIMES = 5, BATCH = 6;

/**
 * Numbered packets to the other end, in order and none missing, without one
 * that gets lost holding up the next: each goes out at once over the quick
 * channel together with the few before it, and again a little later over the
 * sure one.
 */
class Outbox {
  constructor(peer, kind) {
    this.peer = peer;
    this.kind = kind;
    this.recent = [];
    this.unsure = 0;
  }

  /** `n` goes up by one each time. Whether it went, or will. */
  put(n, bytes) {
    // Those in one message follow each other.
    if (this.recent.length && this.recent.at(-1).n !== n - 1) {
      this.flush();
      this.recent = [];
    }
    if (this.recent.push({ n, bytes }) > BATCH) this.recent.shift();
    this.unsure++;
    let size = 6, k = 0;
    while (k < Math.min(TIMES, this.recent.length)) {
      size += 2 + this.recent.at(-1 - k).bytes.length;
      if (size > WHOLE) break;
      k++;
    }
    const quick = k > 0 && this.peer.quick(this.pack(k));
    if (!quick || this.unsure >= BATCH) return this.flush();
    this.timer ??= setTimeout(() => this.flush(), 100);
    return true;
  }

  flush() {
    clearTimeout(this.timer);
    this.timer = undefined;
    const k = this.unsure;
    this.unsure = 0;
    return !k || this.peer.send(this.pack(k));
  }

  /** The last `k`. */
  pack(k) {
    const some = this.recent.slice(-k);
    const all = new Uint8Array(some.reduce((sum, p) => sum + 2 + p.bytes.length, 6));
    const v = new DataView(all.buffer);
    all[0] = this.kind;
    v.setUint32(1, some[0].n);
    all[5] = k;
    let at = 6;
    for (const { bytes } of some) {
      v.setUint16(at, bytes.length);
      all.set(bytes, at + 2);
      at += 2 + bytes.length;
    }
    return all;
  }
}

/** The other end of an `Outbox`. */
class Inbox {
  /** Starts with packet `next`, or keeps everything until `from` says. */
  constructor(next = null) {
    this.next = next;
    this.early = new Map();
  }

  /** What can be used now, as `[n, bytes]`, in order. */
  take(message) {
    if (message.length < 6) return [];
    const v = new DataView(message.buffer, message.byteOffset, message.length);
    let at = 6;
    for (let i = 0, n = v.getUint32(1); i < message[5] && at + 2 <= message.length; i++, n++) {
      const end = at + 2 + v.getUint16(at);
      if (end > message.length) break;
      if ((this.next === null || n >= this.next) && !this.early.has(n) && this.early.size < 4000) this.early.set(n, message.slice(at + 2, end));
      at = end;
    }
    return this.ready();
  }

  /** Nothing before packet `n` is wanted. */
  from(n) {
    this.next = Math.max(this.next ?? 0, n);
    for (const k of this.early.keys()) if (k < this.next) this.early.delete(k);
    return this.ready();
  }

  ready() {
    const all = [];
    while (this.next !== null && this.early.has(this.next)) {
      all.push([this.next, this.early.get(this.next)]);
      this.early.delete(this.next++);
    }
    return all;
  }
}

const CHECK = 16, TOKENS = 32;

/**
 * One frame's presses, as everyone gets them: who is here, and from each of
 * them the number of their last packet and what is new. Who they are is only
 * said when it changes.
 */
function packFrame({ seats, tokens, words, acks, check }, named) {
  const here = [0, 1, 2, 3].filter((s) => seats >> s & 1);
  const size = 1 + (named ? SEATS * 4 : 0) + (check ? 8 : 0) + here.reduce((sum, s) => sum + 4 + words[s].length, 0);
  const bytes = new Uint8Array(size);
  const v = new DataView(bytes.buffer);
  bytes[0] = (seats & 15) | (check ? CHECK : 0) | (named ? TOKENS : 0) | (seats & COMING ? 64 : 0) | (seats & WANTED ? 128 : 0);
  let at = 1;
  if (named) for (const t of tokens) v.setUint32(at, t), (at += 4);
  if (check) {
    v.setUint32(at, check.n);
    v.setInt32(at + 4, check.hash);
    at += 8;
  }
  for (const s of here) {
    v.setUint16(at, acks[s]);
    v.setUint16(at + 2, words[s].length);
    bytes.set(words[s], at + 4);
    at += 4 + words[s].length;
  }
  return bytes;
}

/** `tokens` are those of the frame before. */
function unpackFrame(n, bytes, tokens) {
  const v = new DataView(bytes.buffer, bytes.byteOffset, bytes.length);
  const seats = (bytes[0] & 15) | (bytes[0] & 64 ? COMING : 0) | (bytes[0] & 128 ? WANTED : 0);
  const frame = { n, seats, tokens, words: [], acks: [], check: null };
  let at = 1;
  if (bytes[0] & TOKENS) {
    frame.tokens = [0, 4, 8, 12].map((k) => v.getUint32(at + k));
    at += SEATS * 4;
  }
  if (bytes[0] & CHECK) {
    frame.check = { n: v.getUint32(at), hash: v.getInt32(at + 4) };
    at += 8;
  }
  for (let s = 0; s < SEATS; s++) {
    if (!(seats >> s & 1)) continue;
    frame.acks[s] = v.getUint16(at);
    const len = v.getUint16(at + 2);
    frame.words[s] = bytes.subarray(at + 4, at + 4 + len);
    at += 4 + len;
  }
  return frame;
}

const NOBODY = { n: 0, seats: 0, tokens: [0, 0, 0, 0], words: [], acks: [], check: null };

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
    /** What those who come should get ready, and what the cart handed over just now. */
    this.place = null;
    this.gift = null;
    this.places = 0;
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
        for (const [n, word] of guest?.inbox.take(bytes) ?? []) {
          if (word.length <= PACKET && guest.words.length < 600) guest.words.push([n, word]);
        }
        return;
      case READY:
        if (guest?.state === "copying") {
          guest.state = "in";
          guest.seated = true;
          this.onchange?.();
        }
        return;
      case PREPARED:
        if (guest) guest.at = heard(bytes).id;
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
    this.guests.set(peer, { seat, token, page: hello.page, seated: false, state: "waiting", words: [], ack: 0, inbox: new Inbox(1), outbox: new Outbox(peer, FRAME), last: performance.now(), copied: -Infinity });
    peer.send(say(WELCOME, { seat, open: !!this.player.door }));
    if (this.place) peer.send(this.place.bytes);
    this.onchange?.();
  }

  /** Before a frame: what belongs to it, for everyone. */
  before() {
    if (!this.live) return;
    const words = Array.from({ length: SEATS }, () => new Uint8Array(0));
    const tokens = [this.token, 0, 0, 0];
    const acks = [0, 0, 0, 0];
    let seats = 1;
    words[0] = join(this.mine);
    for (const g of this.guests.values()) {
      if (!g.seated || performance.now() - g.last > SILENT) {
        seats |= COMING;
        g.ack = g.words.at(-1)?.[0] ?? g.ack;
        g.words.length = 0;
        continue;
      }
      seats |= 1 << g.seat;
      tokens[g.seat] = g.token;
      g.ack = g.words.at(-1)?.[0] ?? g.ack;
      words[g.seat] = join(g.words);
      // Whatever had to stay behind.
      if (g.words.length) g.ack = g.words[0][0] - 1;
      acks[g.seat] = g.ack & 0xFFFF;
    }
    const named = this.unnamed || tokens.some((t, i) => t !== this.now.tokens[i]);
    this.unnamed = false;
    if (this.player.door === 2 && this.waiting().length) seats |= WANTED;
    this.now = { n: ++this.n, seats, tokens, words, acks, check: this.check };
    this.check = null;
    const bytes = packFrame(this.now, named);
    for (const g of this.guests.values()) if (g.state !== "waiting") g.outbox.put(this.n, bytes);
  }

  /** After a frame: those who wait get a copy of how things stand. */
  after() {
    const open = !!this.player.door;
    const gift = this.gift;
    this.gift = null;
    if (open !== this.wasOpen) {
      this.wasOpen = open;
      this.tell({ open });
      if (!open) for (const g of this.guests.values()) Object.assign(g, { state: "waiting", seated: false });
    }
    if (open) {
      for (const g of this.guests.values()) {
        if (g.astray && g.state === "in" && performance.now() - g.copied > REPAIR) g.state = "waiting";
      }
      const waiting = this.waiting();
      const light = this.player.door === 2;
      if (waiting.length && (gift || !light)) this.copy(waiting, gift ?? this.player.cartMemory(), light);
    }
    this.live = open && this.guests.size > 0;
    if (!this.live) {
      this.now = NOBODY;
      this.mine.length = 0;
    }
  }

  /** Those who could go on from a copy now. */
  waiting() {
    return [...this.guests].filter(([, g]) => g.state === "waiting" && (this.player.door !== 2 || (this.place && g.at === this.place.id)));
  }

  /** From the cart: a place to get ready, or all that is left to know. */
  hand(kind, bytes) {
    if (kind === 1) return void (this.gift = bytes);
    const old = this.place?.bytes.subarray(5);
    if (old?.length === bytes.length && old.every((b, i) => b === bytes[i])) return;
    const id = ++this.places;
    const message = new Uint8Array(bytes.length + 5);
    message[0] = PLACE;
    new DataView(message.buffer).setUint32(1, id);
    message.set(bytes, 5);
    this.place = { id, bytes: message };
    // Those who are here go there by themselves.
    for (const [p, g] of this.guests) if (g.state === "waiting") p.send(message); else g.at = id;
  }

  async copy(waiting, memory, light) {
    const n = this.n;
    this.unnamed = true;
    for (const [, g] of waiting) Object.assign(g, { state: "copying", copied: performance.now(), astray: false });
    this.onchange?.();
    const packed = await through(new CompressionStream("gzip"), memory);
    this.lastCopy = { size: memory.length, packed: packed.length };
    for (const [p, g] of waiting) {
      const parts = [say(COPY, { n, seat: g.seat, size: memory.length, packed: packed.length, light })];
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
    this.place = this.gift = null;
    for (const g of this.guests.values()) Object.assign(g, { state: "waiting", seated: false });
    this.tell({ open: false });
  }

  send(bytes) {
    if (this.live) this.mine.push([0, bytes]);
  }

  checked(hash) {
    this.check = { n: this.n, hash };
  }

  pending() {
    return this.mine.length;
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

/** Joins numbered packets, but no more than the cart has room for; those stay. */
function join(words) {
  let size = 0;
  let n = 0;
  while (n < words.length && size + words[n][1].length <= PER_FRAME) size += words[n++][1].length;
  const all = new Uint8Array(size);
  let at = 0;
  for (const [, w] of words.splice(0, n)) {
    all.set(w, at);
    at += w.length;
  }
  return all;
}

/**
 * When to run the host's frames. They come at uneven times, and no two clocks
 * are quite the same. So each is run a little after it came, on average by as
 * much as the latest of them are later than the rest, and this goes a little
 * faster or slower to keep it so. All of it is counted in frames.
 */
class Clock {
  constructor() {
    this.start(0, 60);
  }

  start(n, fps) {
    this.fps = fps;
    /** The frame that ran last, how much of the next is due, and since when. */
    this.at = n;
    this.due = 0;
    this.since = performance.now();
    /** How long before its time each frame comes. */
    this.lead = null;
    /** How late the last few came, against `usual`. */
    this.late = [];
    this.usual = null;
    /** What `lead` should be. */
    this.want ??= 1.5;
  }

  time() {
    return performance.now() * this.fps / 1000;
  }

  came(n) {
    const lead = n - this.at - this.due - (performance.now() - this.since) * this.fps / 1000;
    this.lead = this.lead === null ? lead : this.lead + (lead - this.lead) * 0.1;
    const x = this.time() - n;
    // The host's game stood still for a while, or this computer did.
    if (this.usual === null || Math.abs(x - this.usual) > 30) {
      this.usual = x;
      this.late = [];
    }
    this.usual += (x - this.usual) * 0.05;
    if (this.late.push(x - this.usual) > 240) this.late.shift();
    if (n % 15 || this.late.length < 30) return;
    // Two in 240 may come too late.
    const sorted = [...this.late].sort((a, b) => b - a);
    const mean = sorted.reduce((a, b) => a + b, 0) / sorted.length;
    this.want = Math.min(8, sorted[Math.floor(sorted.length / 120)] - mean + 0.3);
  }

  pace() {
    return this.lead === null ? 1 : 1 + Math.max(-0.05, Math.min(0.15, (this.lead - this.want) * 0.03));
  }

  /** Of `due` frames `run` were run, and `rest` of one is still due. */
  ran(due, run, rest) {
    this.due = rest;
    this.since = performance.now();
    if (this.lead !== null) this.lead += due - run;
  }
}

/** For whoever opened the link. */
export class Guest extends Side {
  constructor(player) {
    super(player);
    this.guest = true;
    this.host = null;
    this.queue = [];
    this.inbox = new Inbox();
    this.tokens = NOBODY.tokens;
    this.clock = new Clock();
    /** One's own packets on their way round: the number of each, and since when. */
    this.sent = [];
    this.said = 0;
    /** Milliseconds they take. */
    this.lag = 0;
    /** Frames since this copy was found wanting, for when a better one comes. */
    this.kept = null;
    this.page = crypto.getRandomValues(new Uint32Array(1))[0];
    this.peers = new Set();
    this.checks = new Map();
    /** What came for the cart, the last of it that it took, and what it goes on
     * from. In the meantime it runs by itself. */
    this.gifts = [];
    this.taken = this.arrived = null;
    this.visiting = false;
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
      this.playing = this.visiting = false;
      this.gifts = [];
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
      this.sent = [];
      this.said = 0;
      this.inbox = new Inbox();
      this.outbox = new Outbox(peer, KEYS);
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
        const { n, seat, size, packed, light } = heard(bytes);
        // Nobody gets to fill this computer's memory.
        if (!(size <= 512 * 2 ** 20 && packed <= size + 2 ** 20)) return;
        this.coming = { n, seat, size, packed, light, parts: [], got: 0 };
        // Every frame after it comes, too.
        this.queued(this.inbox.from(n + 1));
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
        if (!c.light) return this.settle(c, memory);
        this.gifts = [{ ...c, bytes: memory }];
        this.playing = false;
        this.visiting = true;
        return;
      }
      case PLACE:
        this.gifts = [{ place: new DataView(bytes.buffer, bytes.byteOffset).getUint32(1), bytes: bytes.slice(5) }];
        this.playing = false;
        this.visiting = true;
        return this.become("copying");
      case FRAME:
        return this.queued(this.inbox.take(bytes));
      case BYE:
        return peer.close();
    }
  }

  queued(frames) {
    for (const [n, bytes] of frames) {
      const frame = unpackFrame(n, bytes, this.tokens);
      this.tokens = frame.tokens;
      this.queue.push(frame);
      this.kept?.push(frame);
      if (this.playing) this.clock.came(n);
    }
  }

  /** Goes on from the host's copy of the game. */
  settle({ n, seat }, memory) {
    this.queue = (this.kept ?? this.queue).filter((f) => f.n > n);
    this.kept = null;
    this.seat = seat;
    this.checks.clear();
    this.now = NOBODY;
    this.clock.start(n, this.player.fps());
    this.visiting = false;
    if (memory && !this.player.adopt(memory)) return this.host.close();
    this.playing = true;
    this.host.send(new Uint8Array([READY]));
    this.become("playing");
  }

  pace() {
    return this.clock.pace();
  }

  /** How many frames to run now. Only the last is drawn. */
  frames(due, rest) {
    if (this.visiting) return Math.min(due, 3);
    if (!this.playing) return 0;
    const have = this.queue.length;
    if (have > HOPELESS) this.stray();
    const spare = Math.ceil(this.clock.want);
    // After a gap it goes straight to where everyone else is.
    const run = have > spare + 10 ? have - spare : Math.min(due, have, 3);
    this.clock.ran(due, run, rest);
    return run;
  }

  before() {
    if (!this.playing) return void (this.now = NOBODY);
    this.now = this.queue.shift() ?? NOBODY;
    this.clock.at = this.now.n;
    // How long one's own keys take to come round.
    const ack = this.now.acks[this.seat] ?? 0;
    while (this.sent.length && ((ack - this.sent[0][0]) & 0xFFFF) < 0x8000) {
      this.lag += (performance.now() - this.sent.shift()[1] - this.lag) * 0.05;
    }
    const check = this.now.check;
    if (check && this.checks.has(check.n)) {
      if (this.checks.get(check.n) !== check.hash) this.stray(check.n);
      this.checks.clear();
    }
  }

  after() {
    const from = this.arrived;
    this.arrived = null;
    if (from && this.host) this.settle(from, null);
  }

  /** For the cart: what came for it. Returns how long that is. */
  take(room) {
    const gift = this.gifts[0];
    if (!gift) return 0;
    // It can ask again with more room.
    if (gift.bytes.length > room.length) return gift.bytes.length;
    this.taken = this.gifts.shift();
    room.set(gift.bytes);
    return gift.bytes.length;
  }

  /** The cart has done what it says there. */
  ready() {
    const done = this.taken;
    this.taken = null;
    if (done?.place) this.host?.send(say(PREPARED, { id: done.place }));
    else this.arrived = done;
  }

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
    if (!this.host || !this.playing) return;
    this.outbox.put(++this.said, bytes);
    if (this.sent.push([this.said, performance.now()]) > 600) this.sent.shift();
  }

  pending() {
    return this.sent.length;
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
