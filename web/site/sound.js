// Plays what the console's sound chip makes. As in host/src/audio_out.rs, a
// queue sits between the two, and is played up to 0.5% faster or slower to
// keep it about as full as it should be.

const RATE = 48000;
const TARGET = Math.floor((RATE * 45) / 1000);
const MAX = Math.floor((RATE * 150) / 1000);
const SIZE = 1 << 15;

class Sound extends AudioWorkletProcessor {
  constructor() {
    super();
    // A ring of stereo samples: `len` of them, from `at`.
    this.ring = new Float32Array(SIZE * 2);
    this.clear();
    this.lastLeft = this.lastRight = 0;
    this.port.onmessage = ({ data }) => (data === "clear" ? this.clear() : this.push(data));
  }

  clear() {
    this.at = this.len = this.frac = 0;
    this.fill = TARGET;
    this.started = false;
  }

  push(samples) {
    for (let i = 0; i < samples.length && this.len < SIZE; i += 2) {
      const to = ((this.at + this.len++) % SIZE) * 2;
      this.ring[to] = samples[i];
      this.ring[to + 1] = samples[i + 1];
    }
    // After a stall: the oldest goes.
    if (this.len > MAX) this.skip(this.len - TARGET);
    if (this.len >= TARGET / 2) this.started = true;
  }

  skip(n) {
    this.at = (this.at + n) % SIZE;
    this.len -= n;
  }

  process(_, [[left, right]]) {
    this.fill += (this.len - this.fill) * 0.05;
    const off = Math.max(-1, Math.min(1, (this.fill - TARGET) / TARGET));
    const step = (RATE / sampleRate) * (1 + 0.005 * off);
    for (let i = 0; i < left.length; i++) {
      if (!this.started || this.len < 2) {
        // Nothing to play: fade out rather than click, and wait for more.
        this.started = false;
        this.lastLeft *= 0.995;
        this.lastRight *= 0.995;
      } else {
        const a = this.at * 2;
        const b = ((this.at + 1) % SIZE) * 2;
        this.lastLeft = this.ring[a] + (this.ring[b] - this.ring[a]) * this.frac;
        this.lastRight = this.ring[a + 1] + (this.ring[b + 1] - this.ring[a + 1]) * this.frac;
        this.frac += step;
        while (this.frac >= 1 && this.len >= 2) {
          this.frac -= 1;
          this.skip(1);
        }
      }
      left[i] = this.lastLeft;
      if (right) right[i] = this.lastRight;
    }
    return true;
  }
}

registerProcessor("amigo-sound", Sound);
