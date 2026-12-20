import { parseStrictJson } from '@tik-choco/mistsign';
import { u32 } from './fleet-protocol.js';
import { hasNight, validNight } from './voyage-night.js';

const OFFER = 10, REPLY = 11, UPDATE = 12, ACK = 13;
const encoder = new TextEncoder();
const LIMIT = 8, SKEW = 30_000;

function validDock(d) {
  return d && Number.isSafeInteger(d.tick) && d.tick >= 0 && u32(d.seed) &&
    u32(d.cargo) && d.cargo >= 1 && d.cargo <= 4 && u32(d.points) && u32(d.voyage) && validNight(d);
}

function matches(a, b) {
  return a.seed === b.seed && a.voyage === b.voyage && a.cargo === b.cargo &&
    a.points === b.points && a.nightLamps === b.nightLamps && a.nightScore === b.nightScore &&
    Math.abs(a.tick - b.tick) <= 20;
}

// The signed ID binds the seat assignments and fresh embark transport IDs.
// No invitation, room secret or caller-supplied free text goes into a record.
function shipId(roster) {
  return roster.map(m => m.seat + ':' + m.id).join('.');
}

function voyageId(roster, d) {
  return [hasNight(d) ? 'yoibi/v2' : 'yoibi/v1', shipId(roster), d.seed, d.voyage, d.tick, d.at].join('/');
}

function validOffer(record, roster) {
  return validDock(record) && Object.keys(record).length === (hasNight(record) ? 10 : 8) &&
    Number.isSafeInteger(record.at) && Math.abs(Date.now() - record.at) <= SKEW &&
    record.id === voyageId(roster, record) && Array.isArray(record.crew) &&
    record.crew.length === roster.length && roster.every((m, i) => m.did === record.crew[i]);
}

function remember(list, item) {
  list.unshift(item);
  if (list.length > LIMIT) list.pop();
}

// Create once per embark (omit link for solo). Forward onPacket to packet,
// call dock({tick,seed,cargo,points,voyage}) once per witnessed unload, and
// close before leaving. Neither entry point waits for I/O. flush drains this
// instance's queued work only, never the network or missing crew signatures.
export function manifests({ book, link = null, onSaved = () => {}, onError = () => {} }) {
  const solo = link ? null : [{ seat: 0, did: book.did, id: crypto.randomUUID() }];
  const observations = [], offers = [], signed = [];
  let closed = false, queued = 0, tail = Promise.resolve();

  function enqueue(action) {
    tail = tail.then(() => {
      if (!closed) return action();
    }).catch(error => {
      if (!closed) onError(String(error?.message ?? error));
    });
  }

  function rosterNow() {
    const roster = solo ?? link.crew;
    if (roster[0]?.seat === 0 && roster.some(m => m.did === book.did && (solo || m.id === link.id))) {
      return roster;
    }
  }

  function present(member) {
    return !closed && rosterNow()?.some(m =>
      m.id === member.id && m.did === member.did && m.seat === member.seat);
  }

  function send(member, kind, payload) {
    if (present(member)) link.send(kind, encoder.encode(JSON.stringify(payload)), true, member.id);
  }

  const mask = state => state.roster.reduce((bits, m) =>
    bits | (state.proofs.some(p => p.did === m.did) ? 1 << m.seat : 0), 0);
  const exact = (a, b) => Object.keys(a).length === Object.keys(b).length &&
    Object.keys(a).every(k => k === 'crew' ? JSON.stringify(a[k]) === JSON.stringify(b[k]) : a[k] === b[k]);
  function acknowledge(state) {
    send(state.roster[0], ACK, [state.record.id, mask(state)]);
  }

  // append verifies each detached proof, merges by DID and encrypts atomically.
  // Keep protocol acknowledgements separate from entries shared across tabs.
  async function save(state, proofs) {
    const entry = await book.append(state.record, proofs);
    if (closed) return false;
    if (!state.proofs.length) {
      state.acks = new Map(); state.rounds = 0; state.retryAt = null;
      remember(signed, state);
    }
    state.proofs.push(...proofs);
    onSaved(entry);
    return !closed;
  }

  async function captainDock(d, roster) {
    const record = { ...d, id: voyageId(roster, d), crew: roster.map(m => m.did) };
    const proof = await book.sign(record);
    if (closed || !await save({ record, roster, proofs: [] }, [proof])) return;
    for (const member of roster.slice(1)) send(member, OFFER, [record, proof]);
  }

  // Offers and local observations can arrive in either order. A verified
  // proposal alone is never a reason to sign or persist anything on a guest.
  async function pair() {
    const roster = rosterNow();
    if (!roster) return;
    for (const { record, proof } of offers) {
      if (!validOffer(record, roster)) continue;
      const seen = observations.find(d => matches(d, record) &&
        Math.abs(d.at - record.at) <= SKEW && d.ship === shipId(roster));
      if (!seen) continue;
      const mine = await book.sign(record);
      if (!present(roster[0])) return;
      if (await save({ record, roster, proofs: [] }, [proof, mine])) {
        observations.splice(observations.indexOf(seen), 1);
        send(roster[0], REPLY, [record.id, mine]);
      }
      return;
    }
  }

  function dock(event) {
    if (closed || !validDock(event)) return;
    const roster = rosterNow();
    if (!roster) return;
    const { tick, seed, points, cargo, voyage } = event;
    const d = { tick, seed, points, cargo, voyage, at: Date.now() };
    if (hasNight(event)) Object.assign(d, { nightLamps: event.nightLamps, nightScore: event.nightScore });
    enqueue(() => {
      if (signed.some(s => matches(s.record, d))) return;
      if (roster[0].did === book.did) return captainDock(d, roster);
      const ship = shipId(roster);
      if (!present(roster[0]) || observations.some(o => o.ship === ship && matches(o, d))) return;
      remember(observations, { ...d, ship });
      return pair();
    });
  }

  async function receive(sender, kind, bytes) {
    if (!present(sender)) return;
    let data;
    try { data = parseStrictJson(bytes); } catch { return; }
    if (!Array.isArray(data) || data.length !== 2) return;
    const [first, value] = data;
    if (kind === OFFER) {
      const record = first, proof = value;
      if (!validOffer(record, rosterNow()) || proof?.did !== sender.did ||
          !await book.verify(record, proof) || !present(sender)) return;
      const previous = signed.find(s => matches(s.record, record));
      if (previous) {
        if (exact(previous.record, record)) {
          const mine = previous.proofs.find(p => p.did === book.did);
          if (mine) send(sender, REPLY, [record.id, mine]);
        }
        return;
      }
      if (offers.some(o => exact(o.record, record))) return;
      remember(offers, { record, proof });
      return pair();
    }

    const state = signed.find(s => s.record.id === first);
    if (!state || !state.roster.some(m => m.id === sender.id && m.did === sender.did)) return;
    const known = did => state.proofs.some(p => p.did === did);
    if (kind === ACK) {
      if (Number.isInteger(value) && value === mask(state)) state.acks.set(sender.id, value);
      return;
    }
    if (kind === REPLY) {
      if (value?.did !== sender.did ||
          !await book.verify(state.record, value) || !present(sender)) return;
      if (known(sender.did)) {
        send(sender, UPDATE, [first, state.proofs]);
        return;
      }
      if (!await save(state, [value])) return;
      // Only acknowledged guests get updates. Late signers catch up in one
      // message, and the first guest already has both initial signatures.
      if (state.proofs.length > 2) {
        for (const member of state.roster.slice(1)) {
          if (known(member.did)) send(member, UPDATE, [first, state.proofs]);
        }
      }
    } else {
      if (!Array.isArray(value) || value.length > state.roster.length) return;
      const additions = value.filter(p => !known(p?.did));
      if (!additions.length) { acknowledge(state); return; }
      if (new Set(additions.map(p => p?.did)).size !== additions.length) return;
      for (const proof of additions) {
        if (!await book.verify(state.record, proof) || !present(sender)) return;
      }
      if (await save(state, additions)) acknowledge(state);
    }
  }

  function packet(from, kind, bytes) {
    if (closed || !link || ![OFFER, REPLY, UPDATE, ACK].includes(kind) ||
        !(bytes instanceof Uint8Array) || !bytes.length || bytes.length > 16384 || queued >= 32) return;
    const roster = rosterNow();
    const sender = roster?.find(m => m.id === from);
    if (!sender || from === link.id) return;
    if ((kind === REPLY || kind === ACK) ? roster[0].id !== link.id : sender.seat !== 0) return;
    const copy = new Uint8Array(bytes);
    queued++;
    enqueue(() => receive(sender, kind, copy).finally(() => queued--));
  }

  // The caller supplies a monotonic clock. No timer survives an embark.
  // Retry only the original seats for at most 24 rounds and within freshness.
  function retry(now) {
    if (closed || !link || !Number.isFinite(now) || now < 0 || queued >= 32) return;
    const due = signed.filter(s => s.roster[0].id === link.id && s.rounds < 24 &&
      Math.abs(Date.now() - s.record.at) <= SKEW &&
      (s.retryAt === null || now >= s.retryAt));
    for (const state of due) {
      state.retryAt = now + 1000; state.rounds++;
      enqueue(() => {
        const captain = state.proofs.find(p => p.did === state.roster[0].did);
        for (const member of state.roster.slice(1)) {
          if (!state.proofs.some(p => p.did === member.did)) send(member, OFFER, [state.record, captain]);
          else if (state.acks.get(member.id) !== mask(state)) send(member, UPDATE, [state.record.id, state.proofs]);
        }
      });
    }
  }

  function close() {
    closed = true;
    observations.length = offers.length = signed.length = 0;
  }

  async function flush() {
    let work;
    do {
      work = tail;
      await work;
    } while (work !== tail);
  }

  return { dock, packet, retry, close, flush };
}
