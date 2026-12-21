import { signPeerProof, verifyPeerProof } from '@tik-choco/mistseed/peer';
import { checkInvite, frame, SONG_COUNT } from './crew-protocol.js';

const encoder = new TextEncoder();
const decoder = new TextDecoder('utf-8', { fatal: true });
const TAU = 2 * Math.PI;
export const STATE = 0x51, CONTROL = 0x52;
export const BOUNTY = [0, 100, 250, 450, 700]; // chart::bounty
export const NEAR = 300, PORT = 44, WINDOW = 6000, TTL = 3000;
export const validTide = n => Number.isInteger(n) && n >= 0 && n <= 1999999;
export const u32 = n => Number.isInteger(n) && n >= 0 && n <= 0xffffffff;
export const distance = (a, b) => Math.hypot(a.x - b.x, a.z - b.z);
export const position = ({ x, z }) => Number.isFinite(x) && Number.isFinite(z) &&
  Math.hypot(x, z) <= 1080.04; // chart::BOUNDARY + radial rounding at 5 cm

export function validShip(s) {
  return !!s && position(s) && Number.isFinite(s.yaw) &&
    Number.isFinite(s.speed) && s.speed >= 0 && s.speed <= 64 &&
    Number.isFinite(s.hp) && s.hp >= 0 && s.hp <= 100 &&
    u32(s.cargo) && s.cargo < BOUNTY.length && typeof s.dim === 'boolean' &&
    u32(s.score) && u32(s.voyages);
}

// 32 bytes, plus a three-byte cue only while the crew sings. All takes
// are local. No part of the song itself travels over a data channel.
// Signal hints are presentation only; a signed event alone can sound or link.
export function encodeShip(s, seed, at, hint = 0) {
  const singing = Number.isInteger(s.song) && s.song >= 0 && s.song < SONG_COUNT &&
    Number.isFinite(s.second) && s.second >= 0 && s.second < 60;
  const bytes = new Uint8Array(singing ? 35 : 32);
  const v = new DataView(bytes.buffer);
  bytes.set([STATE, s.cargo, Math.round(s.hp * 2), hint * 2 + Number(s.dim)]);
  v.setUint32(4, seed, true);
  v.setFloat64(8, at, true);
  v.setInt16(16, Math.round(s.x * 20), true);
  v.setInt16(18, Math.round(s.z * 20), true);
  v.setUint16(20, Math.round(s.yaw % TAU / TAU * 65536), true);
  v.setUint16(22, Math.round(s.speed * 100), true);
  v.setUint32(24, s.score, true);
  v.setUint32(28, s.voyages, true);
  if (singing) {
    v.setUint8(32, s.song);
    v.setUint16(33, Math.round(s.second * 1000), true);
  }
  return bytes;
}

export function decodeShip(bytes, seed, now) {
  if ((bytes.length !== 32 && bytes.length !== 35) || bytes[0] !== STATE || bytes[3] > 9) return;
  const v = new DataView(bytes.buffer, bytes.byteOffset, bytes.length);
  const at = v.getFloat64(8, true);
  if (v.getUint32(4, true) !== seed || !Number.isSafeInteger(at) ||
      now - at >= TTL || at - now > 1500) return;
  const ship = {
    at, cargo: bytes[1], hp: bytes[2] / 2, dim: !!(bytes[3] & 1),
    x: v.getInt16(16, true) / 20, z: v.getInt16(18, true) / 20,
    yaw: v.getInt16(20, true) * TAU / 65536, speed: v.getUint16(22, true) / 100,
    score: v.getUint32(24, true), voyages: v.getUint32(28, true),
  };
  if (bytes.length === 35) {
    ship.song = bytes[32];
    ship.second = v.getUint16(33, true) / 1000;
    if (ship.song >= SONG_COUNT || ship.second >= 60) return;
  }
  if (validShip(ship)) return ship;
}

async function digest(parts) {
  const hash = await crypto.subtle.digest('SHA-256', encoder.encode(JSON.stringify(parts)));
  return btoa(String.fromCharCode(...new Uint8Array(hash)))
    .replaceAll('+', '-').replaceAll('/', '_').replace(/=+$/, '');
}

export async function seaRoom(sea) {
  checkInvite(sea);
  return 'yoibi-sea-' + await digest(['yoibi/sea/v2', sea]);
}

// Include the private invitation in the digest, never in the packet. The SDK
// separately binds the digest to the transport peer ID and the actual room.
async function context(sea, message) {
  return 'yoibi/fleet/v3/' + await digest([sea, message]);
}

export async function signEvent(identity, message) {
  const { signer, room, id, sea } = identity;
  const proof = await signPeerProof(signer, {
    room, peerId: id, context: await context(sea, message),
  });
  return frame(CONTROL, encoder.encode(JSON.stringify([message, proof])));
}

export async function verifyEvent(identity, from, bytes, now) {
  if (bytes[0] !== CONTROL || bytes.length > 1024) return;
  let data;
  try { data = JSON.parse(decoder.decode(bytes.subarray(1))); } catch { return; }
  if (!Array.isArray(data) || data.length !== 2) return;
  const [message, proof] = data;
  if (!Array.isArray(message) || proof?.delegation !== undefined) return;
  const [type, seed, to, at, ...args] = message;
  if (seed !== identity.seed || to !== identity.id || !Number.isSafeInteger(at) ||
      now - at > WINDOW || at - now > 1500 || !args.every(Number.isFinite)) return;
  if (type === 'hello') {
    if (args.length !== 1 || !validTide(args[0])) return;
  } else if (type === 'signal') {
    const [kind, x, z] = args;
    if (args.length !== 3 || !u32(kind) || kind < 1 || kind > 4 || !position({ x, z })) return;
  } else if (type === 'bank' || type === 'ack') {
    const [mine, theirs, voyages, score, cargo, x, z] = args;
    if (args.length !== 7 || !Number.isSafeInteger(mine) || !Number.isSafeInteger(theirs) ||
        !u32(voyages) || !voyages || !u32(score) || !u32(cargo) || !BOUNTY[cargo] ||
        Math.hypot(x, z) > PORT) return;
  } else return;
  const peer = await verifyPeerProof(proof, {
    room: identity.room, peerId: from, contexts: [await context(identity.sea, message)],
  });
  if (peer) return { type, at, args, did: peer.did };
}
