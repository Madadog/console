// Finds the other browsers that opened the same link, and gives each a channel
// to talk over. Nothing of what is said goes through a server: public relays
// only pass on the note with which two browsers find each other, sealed with
// the code in the link. See "Playing together" in the README.

import { byNostr, byTorrent } from "./trystero.js";

const APP = "amigo-console";
/** The channel's number, the same on both ends. */
const CHANNEL = 42;
/** Letters and digits that can't be taken for each other. */
const LETTERS = "abcdefghjkmnpqrstuvwxyz23456789";

export function newCode() {
  return Array.from(crypto.getRandomValues(new Uint8Array(14)), (b) => LETTERS[b % LETTERS.length]).join("");
}

export const isCode = (code) => /^[a-z2-9]{14}$/.test(code ?? "");

/** Somebody else's browser. */
class Peer {
  constructor(id, channel) {
    this.id = id;
    this.channel = channel;
    this.waiting = [];
    this.onmessage = null;
    this.onclose = null;
    channel.binaryType = "arraybuffer";
    channel.bufferedAmountLowThreshold = 256 * 1024;
    channel.onopen = () => {
      for (const m of this.waiting.splice(0)) this.send(m);
    };
    channel.onmessage = (e) => e.data instanceof ArrayBuffer && this.onmessage?.(new Uint8Array(e.data));
    channel.onclose = () => this.close();
  }

  /** Whether it went, or will. */
  send(bytes) {
    if (this.closed) return false;
    if (this.channel.readyState === "connecting") return this.waiting.push(bytes) > 0;
    if (this.channel.readyState !== "open") return false;
    try {
      this.channel.send(bytes);
      return true;
    } catch {
      return false;
    }
  }

  /** Something big, in parts, as fast as they get away. */
  async sendAll(parts) {
    for (const part of parts) {
      while (!this.closed && this.channel.bufferedAmount > 1024 * 1024) {
        await new Promise((done) => {
          this.channel.addEventListener("bufferedamountlow", done, { once: true });
          setTimeout(done, 250);
        });
      }
      if (!this.send(part)) return false;
    }
    return true;
  }

  close() {
    if (this.closed) return;
    this.closed = true;
    this.channel.close();
    this.onclose?.();
  }
}

export class Link {
  /** `onpeer(peer)` is called for everyone who turns up, maybe twice. */
  constructor(code, onpeer) {
    this.peers = new Map();
    // For trying it out without the internet.
    const own = JSON.parse(localStorage.getItem("amigo:relays") ?? "{}");
    const ways = [["nostr", byNostr, 7], ["torrent", byTorrent, 4]];
    // Two kinds of relay, as either may be down or blocked.
    this.rooms = ways.filter(([name]) => !own.only || own.only === name).map(([name, join, redundancy]) => {
      const relayConfig = own[name] ? { urls: own[name] } : { redundancy };
      const room = join({ appId: APP, password: code, relayConfig: { ...relayConfig, warnOnRelayFailure: false } }, code);
      room.onError((e) => console.warn(`${name}: ${e.message}`));
      room.onPeerJoin(({ peerId }) => {
        const connection = room.getPeers()[peerId]?.connection;
        if (!connection) return;
        const id = `${name}:${peerId}`;
        this.peers.get(id)?.close();
        const peer = new Peer(id, connection.createDataChannel("amigo", { negotiated: true, id: CHANNEL }));
        this.peers.set(id, peer);
        onpeer(peer);
      });
      room.onPeerLeave(({ peerId }) => {
        const id = `${name}:${peerId}`;
        this.peers.get(id)?.close();
        this.peers.delete(id);
      });
      return room;
    });
  }

  close() {
    for (const p of this.peers.values()) p.close();
    this.peers.clear();
    for (const r of this.rooms) r.leave();
  }
}
