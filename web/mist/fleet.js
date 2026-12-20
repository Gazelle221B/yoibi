import {
  DELIVERY_RELIABLE, DELIVERY_UNRELIABLE, DELIVERY_UNRELIABLE_ORDERED, EVENT_RAW, EVENT_AOI_NODES,
  EVENT_AOI_LEFT, EVENT_PEER_DISCONNECTED, EVENT_ALL_CONNECTIONS_LOST,
  EVENT_ROOM_LEFT, EVENT_ROOM_JOIN_FAILED,
} from '@tik-choco/mistlib-web';
import { validDid } from './crew-protocol.js';
import {
  BOUNTY, CONTROL, NEAR, PORT, STATE, TTL, WINDOW, decodeShip, distance, encodeShip,
  position, seaRoom, signEvent, u32, validShip, validTide, verifyEvent,
} from './fleet-protocol.js';

const LIMIT = 12, KEEP = 16, RANGE = 480, LEASE = 12000, BONUS = 50;
const HOLD = 1000;
export const HELLO_DELIVERY = DELIVERY_UNRELIABLE;
export const SIGNAL_COPIES = 2;
const decoder = new TextDecoder();
const active = new WeakSet();

// A sound handle, never an identity or proof.
export function soundTag(id) {
  let hash = 2166136261;
  for (const char of id) hash = Math.imul(hash ^ char.charCodeAt(0), 16777619);
  return (hash >>> 0) || 1;
}

function follows(sample, point, now) {
  // Allow a datagram interval plus network jitter at the wire speed limit.
  return sample && distance(sample, point) <= 1 + 64 * (0.25 + (now - sample.received) / 1000);
}

export async function joinFleet({ link, sea, book, seed, onStatus = () => {}, onSignal = () => {}, onCallDrop }) {
  const captain = link?.crew?.[0];
  if (captain?.seat !== 0 || captain.id !== link.id || captain.did !== book?.did ||
      !validDid(book.did) || book.signer?.did !== book.did || !u32(seed)) {
    throw new TypeError('船団には船長の署名鍵と海図のシードが必要です');
  }
  const { node, id } = link;
  const room = await seaRoom(sea);
  if (room === link.room || node.config?.signaling?.nostr?.inviteCode !== sea ||
      !node.isRoomJoined(link.room) || active.has(node)) throw new Error('船と海域の参加情報が一致しません');
  const { aoiRange } = node.getConfig();
  if (!Number.isFinite(aoiRange) || !node.setConfig({ aoiRange: RANGE })) throw new Error('海域のAOI設定に失敗しました');
  active.add(node);
  const identity = { sea, room, id, seed, signer: book.signer };
  const peers = new Map(), seen = new Map(), heard = new Map(), greeted = new Map();
  let overflow = 0, held = 0, expired = 0;
  let epoch = 0;
  let local, closed = false, ready = false, off, lastSend = -Infinity;
  let lastSignal = -Infinity, hint = 0, txBytes = 0, rxBytes = 0, bonus = 0;
  let lastError, firstVerifiedAt = 0;
  link.fleetBonus = 0;

  function report(error) {
    const message = String(error?.message ?? error);
    if (!closed && lastError !== message) onStatus(message);
    lastError = message;
  }

  function current(p) { return !closed && peers.get(p.id) === p; }

  // Optional lab observer. A diagnostic parse never authenticates a message,
  // changes a peer's lease or delivers an event.
  function dropped(id, bytes, reason) {
    if (!onCallDrop || bytes[0] !== CONTROL || bytes.length > 1024) return;
    try {
      const [[kind,,,at]] = JSON.parse(decoder.decode(bytes.subarray(1)));
      if (kind === 'signal') onCallDrop(id, at, reason);
    } catch { /* malformed control packet */ }
  }

  function send(p, bytes, delivery) {
    if (!current(p)) return;
    try {
      node.sendMessage(p.id, bytes, delivery, room);
      txBytes += bytes.length;
      return true;
    } catch (error) { report(error); }
  }

  // Serialise signing per destination so reliable events retain causal order.
  function event(p, type, args = [], at = Math.max(Date.now(), p.stamp + 1)) {
    p.stamp = Math.max(at, p.stamp);
    const version = epoch;
    const signing = { ...identity };
    const message = [type, seed, p.id, at, ...args];
    p.out = p.out.then(async () => {
      if (!current(p) || epoch !== version) return;
      const bytes = await signEvent(signing, message);
      if (epoch !== version || (type === 'signal' && Date.now() - at > HOLD)) return;
      if ((type === 'bank' || type === 'ack') && !p.visible) return;
      // A new signed lease supersedes an old one. Never let a missed
      // discovery beacon hold ordered calls and receipts behind a gap.
      const sent = send(p, bytes, type === 'hello' ? HELLO_DELIVERY : DELIVERY_RELIABLE);
      if (sent && type === 'signal' && p.visible && current(p)) {
        const again = Date.now() + 250;
        // The first copy may itself have waited for a position. Never extend
        // the original deadline and never sign a second call on a retry.
        if (again <= at + HOLD) {
          (p.retries ??= []).push({ bytes, again, at });
          if (p.retries.length > 4) p.retries.shift();
        }
      }
      return sent;
    }).catch(report);
    return at;
  }

  function unlink(p) {
    p.pair = p.mine = p.theirs = p.pending = p.arrival = undefined;
  }

  function fresh(p, now) {
    if (!p.ship || now - p.ship.received >= TTL || now >= p.expires ||
        !local || distance(local, p.ship) > RANGE) {
      unlink(p);
      p.ship = p.loaded = undefined;
      return false;
    }
    if (distance(local, p.ship) > NEAR || !local.hp || !p.ship.hp) unlink(p);
    return true;
  }

  // Keep four additional leases warm at the edge of the nearest twelve.
  // Only the visible twelve may form links, appear on deck or earn points.
  function rank(now) {
    const candidates = Array.from(peers.values());
    if (candidates.length > LIMIT) {
      for (const p of candidates) {
        const best = p.ship && now - p.ship.received < TTL && p.expires > now ? p.ship : p.aoi;
        p.distance = distance(local, best);
      }
      candidates.sort((a,b) => a.distance - b.distance || a.id.localeCompare(b.id));
    }
    for (let i = 0; i < candidates.length; i++) {
      const p = candidates[i], visible = i < LIMIT;
      if (visible === p.visible) continue;
      if (!visible) { unlink(p); p.retries = undefined; }
      p.visible = visible;
      // Signed calls have their own one-second delivery deadline. Preserve
      // the rank at the original call time even if a newer hello overtakes it.
      if (p.changes.at(-1)?.[0] === now) p.changes.pop();
      p.changes.push([now, visible]);
      while (p.changes.length > 2 && p.changes[1][0] < now - HOLD) p.changes.shift();
      if (p.changes.length > 32) p.changes.shift();
    }
  }

  function visibleAt(p, at) {
    return p.changes.findLast(([time]) => time <= at)?.[1] === true;
  }

  function connect(p, now) {
    if (!p.visible || !fresh(p, now)) return;
    const { mine, theirs } = p;
    if (!mine || !theirs || Math.abs(mine.at - theirs.at) > WINDOW ||
        distance(mine, theirs) > NEAR) return;
    p.pair = [mine.at, theirs.at];
  }

  function present(p, now) {
    const { x, z, yaw, speed, cargo, hp, dim, received } = p.ship;
    const ageMs = Math.max(0, now - received);
    const delta = speed * Math.min(ageMs, 350) / 1000;
    return {
      id: p.id, tag: p.tag, x: x + Math.sin(yaw) * delta, z: z - Math.cos(yaw) * delta,
      yaw, speed, cargo, hp, dim, linked: !!p.pair, ageMs, sentAt: p.ship.at,
      tide: p.tide, song: p.ship.song, second: (p.ship.second ?? 0) + ageMs / 1000,
    };
  }

  function award() {
    bonus += BONUS;
    link.fleetBonus = bonus;
  }

  // Each captain can bank once per voyage per lit edge. The receiver checks
  // its own pre-unload sample, then signs the same receipt back to the sender.
  function receipt(p, type, args, now) {
    if (!p.pair) return;
    if (type === 'ack') {
      if (!p.pending || now - p.pending.at > WINDOW ||
          !p.pending.args.every((v, i) => v === args[i])) return;
      p.pending = undefined;
      award();
      return;
    }
    const [mine, theirs, voyages, score, cargo, x, z] = args;
    const before = p.loaded;
    if (p.pair[0] !== theirs || p.pair[1] !== mine || !before || now - before.received >= TTL ||
        voyages <= p.banked || voyages !== before.voyages + 1 || cargo !== before.cargo ||
        score !== before.score + BOUNTY[cargo] || !follows(before, { x, z }, now) ||
        distance(local, { x, z }) > NEAR) return;
    p.arrival = { args, at: now };
    confirmArrival(p, now);
  }

  // Reliable receipts and lossy snapshots travel on different channels.
  // Require both the witnessed load and a matching post-unload transition.
  function confirmArrival(p, now) {
    if (!p.arrival || now - p.arrival.at >= TTL) return;
    const { args } = p.arrival;
    const [, , voyages, score, , x, z] = args;
    if (p.ship.cargo || p.ship.voyages !== voyages || p.ship.score !== score ||
        distance(p.ship, { x, z }) > 1 + 64 * (0.25 + Math.abs(now - p.arrival.at) / 1000)) return;
    p.banked = voyages;
    p.loaded = p.arrival = undefined;
    event(p, 'ack', args);
    p.out.then(sent => { if (sent && current(p) && p.visible) award(); });
  }

  function deliver(p, now) {
    if (p.call && now - p.call.at > HOLD) { p.call = undefined; expired++; }
    if (p.waiting && now - p.waiting.at > HOLD) {
      onCallDrop?.(p.id, p.waiting.at, 'expired');
      p.waiting = undefined; expired++;
    }
    if ((!p.call && !p.waiting) || !fresh(p, now)) return;
    if (p.call) {
      const { kind, x, z, at } = p.call;
      p.call = undefined;
      event(p, 'signal', [kind, x, z], at);
      if (p.visible) {
        p.mine = { at, x, z };
        connect(p, now);
      }
    }
    if (p.waiting) {
      const msg = p.waiting;
      p.waiting = undefined;
      const [kind, x, z] = msg.args;
      if (p.did !== msg.did || !follows(p.ship, { x, z }, now)) {
        onCallDrop?.(p.id, msg.at, p.did !== msg.did ? 'identity' : 'position');
        return;
      }
      if (p.visible) {
        p.theirs = { x, z, at: msg.at };
        connect(p, now);
      }
      // At most five distinct timestamps fit the one-second inclusive
      // window. Cache only fully accepted packets on this peer instance.
      (p.accepted ??= []).push({ at: msg.at, bytes: msg.bytes });
      if (p.accepted.length > 5) p.accepted.shift();
      onSignal({ ...present(p, now), kind, signedAt: msg.at });
    }
  }

  async function receive(p, bytes) {
    if (!current(p)) return dropped(p.id, bytes, 'replaced');
    const version = epoch;
    const msg = await verifyEvent({ ...identity }, p.id, bytes, Date.now());
    const now = Date.now();
    if (epoch !== version || !msg || !current(p) || msg.did === book.did ||
        (p.did && p.did !== msg.did) || now - msg.at > WINDOW) {
      return dropped(p.id, bytes, !current(p) ? 'replaced' : 'verification');
    }
    if (msg.type === 'signal') {
      if (now - msg.at > HOLD) return onCallDrop?.(p.id, msg.at, 'expired');
      if (msg.at - (heard.get(p.id) ?? 0) < 250) return onCallDrop?.(p.id, msg.at, 'replay');
      if (!visibleAt(p, msg.at)) {
        return onCallDrop?.(p.id, msg.at, msg.at < p.since ? 'laterLease' : 'rank');
      }
      heard.set(p.id, msg.at);
      p.waiting = { ...msg, bytes: bytes.slice() };
      if (!fresh(p, now)) held++;
      deliver(p, now);
      return;
    }
    if (msg.type === 'hello') {
      if (msg.at <= (greeted.get(p.id) ?? 0)) return;
      for (const other of peers.values()) {
        if (other !== p && other.did === msg.did && other.expires > now) return;
      }
      p.tide = msg.args[0];
      p.did = msg.did;
      firstVerifiedAt ||= now;
      p.expires = now + LEASE;
      greeted.set(p.id, msg.at);
      return;
    }
    if (msg.at <= (seen.get(p.id) ?? 0) || !p.visible || !fresh(p, now)) return;
    seen.set(p.id, msg.at);
    receipt(p, msg.type, msg.args, now);
  }

  function raw(p, bytes) {
    rxBytes += bytes.length;
    const now = Date.now();
    if (bytes[0] === STATE) {
      if (!p.did || p.expires <= now || !local) return;
      const ship = decodeShip(bytes, seed, now);
      if (!ship || ship.at <= p.lastState || distance(local, ship) > RANGE) return;
      fresh(p, now);
      p.lastState = ship.at;
      p.ship = { ...ship, received: now };
      if (ship.cargo && Math.hypot(ship.x, ship.z) >= PORT - 0.04) p.loaded = p.ship;
      if (peers.size > LIMIT) rank(now);
      deliver(p, now);
      if (p.visible && fresh(p, now)) confirmArrival(p, now);
    } else if (bytes[0] === CONTROL && bytes.length <= 1024) {
      if (p.accepted?.some(m => now - m.at <= HOLD && m.bytes.length === bytes.length &&
          m.bytes.every((b,i) => b === bytes[i]))) return;
      if (p.queued >= 8) { overflow++; return dropped(p.id, bytes, 'overflow'); }
      p.queued++;
      p.in = p.in.then(() => receive(p, bytes)).catch(report).finally(() => p.queued--);
    }
  }

  // MistEngine emits this room's full AOI each tick, including non-direct
  // overlay neighbors. Select by distance before doing any DID verification.
  function select(bytes) {
    if (!local) return;
    let list;
    try { list = JSON.parse(decoder.decode(bytes)); } catch { return; }
    if (!Array.isArray(list)) return;
    const near = list.filter(n => typeof n?.id === 'string' && n.id !== id &&
      /^[A-Za-z0-9_-]{1,128}$/.test(n.id) && position(n) && distance(local, n) <= RANGE)
      .sort((a, b) => distance(local, a) - distance(local, b) || a.id.localeCompare(b.id))
      .slice(0, KEEP);
    const ids = new Set(near.map(n => n.id));
    for (const key of peers.keys()) if (!ids.has(key)) peers.delete(key);
    for (const n of near) {
      const key = n.id;
      if (!peers.has(key)) peers.set(key, {
        id: key, tag: soundTag(key), stamp: 0, lastState: 0, expires: 0, changes: [], since: Date.now(),
        hello: -Infinity, banked: 0, in: Promise.resolve(), out: Promise.resolve(), queued: 0,
      });
      peers.get(key).aoi = { x: n.x, z: n.z };
    }
    rank(Date.now());
  }

  function handle(type, from, bytes) {
    if (!ready || closed) return;
    if (type === EVENT_AOI_NODES) select(bytes);
    else if (type === EVENT_AOI_LEFT || type === EVENT_PEER_DISCONNECTED) {
      if (peers.delete(from)) rank(Date.now());
    } else if ([EVENT_ALL_CONNECTIONS_LOST, EVENT_ROOM_LEFT, EVENT_ROOM_JOIN_FAILED].includes(type)) {
      peers.clear();
      report('船団との通信が途切れました');
    } else if (type === EVENT_RAW && peers.has(from)) raw(peers.get(from), bytes);
    else if (type === EVENT_RAW) dropped(from, bytes, 'absent');
  }

  function update(state) {
    if (closed || !validShip(state) || !validTide(state.tide ?? state.voyages) ||
        (state.seed !== undefined && state.seed !== seed)) return;
    const now = Date.now();
    const before = local;
    local = { ...state, tide: state.tide ?? state.voyages };
    if (peers.size > LIMIT && now - lastSend >= 250) rank(now);
    const tideChanged = before?.tide !== local.tide;
    if (tideChanged) for (const p of peers.values()) {
      p.hello = now; event(p, 'hello', [local.tide]);
    }
    if (before?.cargo && !state.cargo && Math.hypot(before.x, before.z) > PORT &&
        Math.hypot(state.x, state.z) <= PORT &&
        state.voyages === before.voyages + 1 && state.score === before.score + BOUNTY[before.cargo]) {
      for (const p of peers.values()) {
        if (!p.visible || !fresh(p, now) || !p.pair) continue;
        const args = [...p.pair, state.voyages, state.score, before.cargo, state.x, state.z];
        p.pending = { at: now, args };
        event(p, 'bank', args);
      }
    }
    if (now - lastSend < 250) return;
    lastSend = now;
    for (const [key, at] of seen) if (now - at > WINDOW) seen.delete(key);
    for (const [key, at] of heard) if (now - at > HOLD) heard.delete(key);
    for (const [key, at] of greeted) if (now - at > WINDOW) greeted.delete(key);
    try { node.updatePosition(state.x, 0, state.z, room); } catch (error) { report(error); }
    const bytes = encodeShip(state, seed, now, now - lastSignal < 1000 ? hint : 0);
    for (const p of peers.values()) {
      const streaming = fresh(p, now) && now - p.ship.received <= HOLD;
      deliver(p, now);
      while (p.retries?.length && p.retries[0].again <= now) {
        const retry = p.retries.shift();
        if (p.visible && streaming && now - retry.at <= HOLD) send(p, retry.bytes, DELIVERY_RELIABLE);
      }
      if (now - p.hello >= (streaming ? 4000 : 500)) {
        p.hello = now;
        event(p, 'hello', [local.tide]);
      }
      if (p.expires > now) send(p, bytes, DELIVERY_UNRELIABLE_ORDERED);
    }
    return now;
  }

  function signal(kind = 1) {
    const now = Date.now();
    if (closed || !local || !u32(kind) || kind < 1 || kind > 4 || now - lastSignal < 250) return;
    lastSignal = now;
    hint = kind;
    const { x, z } = local;
    for (const p of peers.values()) {
      if (!p.visible) continue;
      p.call = { kind, x, z, at: now };
      if (!fresh(p, now)) held++;
      deliver(p, now);
    }
  }

  function ships() {
    const now = Date.now();
    return Array.from(peers.values()).filter(p => p.visible && fresh(p, now)).map(p => present(p, now));
  }

  // Snapshot the selection and verification stages separately from ships()
  // so an empty sea can be distinguished from a pending signed greeting.
  function contacts() {
    const now = Date.now();
    return Array.from(peers.values()).filter(p => p.visible).map(p => [p.id, p.expires > now]);
  }
  function stats() {
    const list = ships();
    return { peers: list.length, links: list.filter(s => s.linked).length, bonus, txBytes, rxBytes, aoi: Math.min(LIMIT, peers.size),
      retained: peers.size, keep: KEEP, held, expired, overflow, firstVerifiedAt };
  }

  // Keep the sea room and earned points, but discard every previous-night
  // observation and asynchronous task before accepting the next chart.
  function nextNight(newSeed) {
    if (closed || !u32(newSeed) || newSeed === seed) return false;
    epoch++;
    seed = newSeed;
    identity.seed = newSeed;
    peers.clear(); seen.clear(); heard.clear(); greeted.clear(); local = undefined; firstVerifiedAt = 0;
    lastSend = lastSignal = -Infinity; hint = 0; lastError = undefined;
    return true;
  }

  function close() {
    if (closed) return;
    closed = true;
    off?.();
    peers.clear();
    seen.clear();
    heard.clear();
    greeted.clear();
    active.delete(node);
    if (node.isRoomJoined(room)) node.leaveRoom(room);
    if (node.isRoomJoined(link.room) && node.getConfig().aoiRange === RANGE) node.setConfig({ aoiRange });
  }

  try {
    off = link.subscribeRoom(room, handle);
    await node.joinRoomAsync(room);
    ready = true;
  } catch (error) {
    close();
    throw error;
  }
  return { update, signal, ships, contacts, stats, nextNight, close };
}
