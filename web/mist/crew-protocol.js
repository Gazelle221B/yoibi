import { isEd25519DidKey } from '@tik-choco/mistseed/identity/core';
import { signPeerProof, verifyPeerProof } from '@tik-choco/mistseed/peer';

const encoder = new TextEncoder();
const decoder = new TextDecoder('utf-8', { fatal: true });
// Version 2 adds two song IDs. Keep old clients in separate rooms.
export const INVITE_VERSION = '2';
export const SONG_COUNT = 14;
export const CONTROL = 128;
export const TIMEOUT = 12_000;
const CLOCK_SKEW = 30_000;

export function checkInvite(value) {
  if (typeof value !== 'string' || !/^[A-Za-z0-9_-]{22,}$/.test(value) || value.length % 4 === 1) {
    throw new TypeError('招待には16バイト以上のbase64url乱数が必要です');
  }
}

export function validDid(value) {
  return typeof value === 'string' && value.length <= 128 && isEd25519DidKey(value);
}

function validId(value) {
  return typeof value === 'string' && /^[A-Za-z0-9_-]{1,128}$/.test(value);
}

async function digest(value) {
  const bytes = await crypto.subtle.digest('SHA-256', encoder.encode(JSON.stringify(value)));
  return btoa(String.fromCharCode(...new Uint8Array(bytes)))
    .replaceAll('+', '-').replaceAll('/', '_').replace(/=+$/, '');
}

export async function shipRoom(code) {
  checkInvite(code);
  return 'yoibi-ship-' + await digest(['yoibi/room/v2', code]);
}

export function frame(kind, payload) {
  const bytes = new Uint8Array(payload.length + 1);
  bytes[0] = kind;
  bytes.set(payload, 1);
  return bytes;
}

// A room name may be visible to the fleet. Bind the *private* invitation as
// well as the full control message to the proof, without sending the code.
async function context(code, role, message) {
  return 'yoibi/crew/v2/' + role + '/' + await digest([code, message]);
}

export async function signedControl({ code, room, id, role, signer }, action, to, at, crew) {
  const message = [action, to, at, crew ?? null];
  const proof = await signPeerProof(signer, {
    peerId: id, room, context: await context(code, role, message),
  });
  return frame(CONTROL, encoder.encode(JSON.stringify([message, proof])));
}

function validRoster(list, from, captainDid, self) {
  if (!Array.isArray(list) || list.length < 2 || list.length > 4) return false;
  const ids = new Set();
  const dids = new Set();
  let previous = -1;
  for (const member of list) {
    if (!member || !validId(member.id) || !validDid(member.did) ||
        !Number.isInteger(member.seat) || member.seat <= previous || member.seat > 3 ||
        ids.has(member.id) || dids.has(member.did)) return false;
    ids.add(member.id);
    dids.add(member.did);
    previous = member.seat;
  }
  return list[0].seat === 0 && list[0].id === from && list[0].did === captainDid &&
    list.some(m => m.id === self.id && m.did === self.did);
}

export class Roll {
  constructor({ role, id, did, code, room, captainDid }) {
    this.captain = role === 'captain';
    this.self = { id, did };
    this.code = code;
    this.room = room;
    this.captainDid = captainDid;
    this.crew = this.captain ? [{ id, did, seat: 0 }] : [];
    this.active = new Map();
    this.seen = new Map();
    this.pending = new Map();
  }

  // Only the other end of an approved star edge can exchange game data.
  targets(to) {
    return [...this.active.keys()].filter(id => to === undefined || id === to);
  }

  drop(id) {
    this.pending.delete(id);
    if (!this.active.delete(id)) return false;
    this.crew = this.captain ? this.crew.filter(m => m.id !== id) : [];
    return true;
  }

  expire(now) {
    for (const [id, at] of this.seen) {
      if (at < now - CLOCK_SKEW) this.seen.delete(id);
    }
    for (const [id, last] of this.active) {
      if (now - last >= TIMEOUT) this.drop(id);
    }
  }

  // Return the next protocol action. The caller handles the actual WebRTC I/O.
  async accept(from, bytes, now = Date.now()) {
    if (bytes[0] !== CONTROL || bytes.length > 4096 || !validId(from) || from === this.self.id) return;
    let data;
    try {
      data = JSON.parse(decoder.decode(bytes.subarray(1)));
    } catch {
      return;
    }
    if (!Array.isArray(data) || !Array.isArray(data[0]) || data[0].length !== 4) return;
    const [message, proof] = data;
    const [action, to, at, list] = message;
    if (!Number.isSafeInteger(at) || Math.abs(now - at) > CLOCK_SKEW ||
        at <= this.seen.get(from) || proof?.delegation !== undefined) return;
    if (this.captain ? action !== 'join' : !['beacon', 'roster', 'full', 'duplicate'].includes(action)) return;
    if (to !== (action === 'beacon' ? '' : this.self.id)) return;
    if (!this.captain && this.crew.length && from !== this.crew[0].id) return;
    // A new roster may arrive while the last heartbeat is being verified.
    // Bound concurrent checks and recheck ordering after the async signature.
    const check = this.pending.get(from) ?? { count: 0 };
    if (check.count >= 4 || (!check.count && this.pending.size >= 32)) return;
    check.count++;
    this.pending.set(from, check);
    let peer;
    try {
      const role = this.captain ? 'guest' : 'captain';
      peer = await verifyPeerProof(proof, {
        room: this.room, peerId: from, contexts: [await context(this.code, role, message)],
      });
      if (!peer || this.pending.get(from) !== check || at <= this.seen.get(from)) return;
    } finally {
      if (--check.count === 0 && this.pending.get(from) === check) this.pending.delete(from);
    }
    this.seen.set(from, at);
    if (this.captain) {
      const existing = this.crew.find(m => m.id === from);
      if (existing && existing.did !== peer.did) return;
      if (!existing) {
        if (this.crew.some(m => m.did === peer.did)) return 'duplicate';
        const seat = [1, 2, 3].find(s => !this.crew.some(m => m.seat === s));
        if (!seat) return 'full';
        this.crew = [...this.crew, { id: from, did: peer.did, seat }].sort((a, b) => a.seat - b.seat);
      }
      this.active.set(from, now);
      return existing ? 'roster' : 'announce';
    }

    if (this.captainDid !== undefined && this.captainDid !== peer.did) return 'mismatch';
    if (this.crew.length && from !== this.crew[0].id) return;
    if (action === 'beacon') return 'join';
    if (action !== 'roster') return action;
    if (!validRoster(list, from, peer.did, this.self)) return;
    this.captainDid = peer.did;
    this.active.set(from, now);
    const roster = list.map(({ id, did, seat }) => ({ id, did, seat }));
    if (JSON.stringify(this.crew) !== JSON.stringify(roster)) this.crew = roster;
    return 'confirmed';
  }
}
