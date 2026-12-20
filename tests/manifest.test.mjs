import test from 'node:test';
import assert from 'node:assert/strict';
import { openLogbook } from '../web/mist/logbook.js';
import { manifests } from '../web/mist/manifest.js';

const dock = { tick: 5000, seed: 0xffffffff, cargo: 2, points: 250, voyage: 3 };
const encode = value => new TextEncoder().encode(JSON.stringify(value));
const decode = packet => JSON.parse(new TextDecoder().decode(packet.bytes));

function memory() {
  let data = null;
  return { getItem: () => data, setItem: (_, value) => { data = value; } };
}

// Only the transport is simulated. Each seat has a separate encrypted store.
async function ship(count = 2) {
  const stores = Array.from({ length: count }, memory);
  const books = await Promise.all(stores.map(storage => openLogbook({ storage })));
  const roster = books.map(({ did }, seat) => ({ id: 'peer-' + seat, seat, did }));
  const wire = [], errors = [], saved = books.map(() => []);
  const links = roster.map(({ id }, i) => ({
    id, crew: roster,
    send(kind, bytes, reliable, to) {
      assert.equal(reliable, true);
      assert.ok(bytes instanceof Uint8Array);
      assert.ok(kind >= 10 && kind <= 14);
      const target = roster.find(m => m.id === to);
      assert.ok(target && (i === 0) !== (target.seat === 0));
      wire.push({ from: id, to: target.seat, kind, bytes });
    },
  }));
  const logs = books.map((book, i) => manifests({
    book, link: links[i], onSaved: e => saved[i].push(e), onError: s => errors.push(s),
  }));
  function deliver({ from, to, kind, bytes }) {
    assert.equal(logs[to].packet(from, kind, bytes), undefined);
  }
  async function settle() {
    for (let i = 0; i < 10; i++) {
      await Promise.all(logs.map(log => log.flush()));
      if (!wire.length) return;
      for (const packet of wire.splice(0)) deliver(packet);
    }
    assert.fail('unexpected packet loop');
  }
  return { stores, books, roster, links, logs, wire, errors, saved, deliver, settle };
}

test('solo snapshots the input, signs with MistSign and stores only ciphertext', async () => {
  const storage = memory(), book = await openLogbook({ storage });
  const saved = [], errors = [];
  const log = manifests({ book, onSaved: e => saved.push(e), onError: e => errors.push(e) });
  const event = { ...dock, extra: 'ignored' };
  assert.equal(log.dock(event), undefined);
  event.cargo++;
  log.dock(dock);
  await log.flush();
  assert.deepEqual(errors, []);
  assert.equal(saved.length, 1);
  const [{ record, proofs }] = saved;
  assert.deepEqual(record, { ...dock, at: record.at, id: record.id, crew: [book.did] });
  assert.equal(proofs.length, 1);
  assert.ok(await book.verify(record, proofs[0]));
  assert.deepEqual(await (await openLogbook({ storage })).entries(), saved);
  for (const field of [book.did, record.id, 'points']) assert.ok(!storage.getItem().includes(field));
});

test('four seats converge across both orders, tick offsets, duplicates and reordered updates', async () => {
  const { books, logs, wire, errors, saved, deliver, settle } = await ship(4);
  logs[1].dock({ ...dock, tick: dock.tick + 20 });
  logs[0].dock(dock);
  await logs[0].flush();
  assert.equal(saved[0][0].proofs.length, 1);
  assert.equal(wire.length, 3);
  for (const p of wire.splice(0)) {
    deliver(p);
    deliver(p);
  }
  await Promise.all(logs.map(l => l.flush()));
  assert.deepEqual(saved.map(list => list.length), [1, 1, 0, 0]);
  logs[2].dock({ ...dock, tick: dock.tick - 20 });
  logs[3].dock(dock);
  await Promise.all(logs.map(l => l.flush()));
  assert.equal(wire.length, 4); // Duplicate OFFER reuses the first guest proof.
  for (const p of wire.splice(0).reverse()) {
    deliver(p);
    deliver(p);
  }
  await logs[0].flush();
  wire.reverse();
  await settle();
  assert.deepEqual(errors, []);
  const entries = await books[0].entries();
  assert.equal(entries.length, 1);
  const [{ record, proofs }] = entries;
  assert.deepEqual(record.crew, books.map(b => b.did));
  assert.deepEqual(proofs.map(p => p.did), record.crew);
  assert.equal(record.tick, dock.tick);
  for (const proof of proofs) assert.ok(await books[0].verify(record, proof));
  for (const [i, book] of books.entries()) {
    assert.deepEqual(await book.entries(), entries);
    assert.deepEqual(saved[i].at(-1), entries[0]);
  }
});

test('only the locally observed unload is signed, even for authentic captain offers', async () => {
  const { logs, books, wire, deliver, errors } = await ship();
  logs[1].dock(dock);
  logs[0].dock(dock);
  await logs[0].flush();
  const offer = wire.shift();
  const [record, proof] = decode(offer);
  const sign = books[1].sign;
  let signatures = 0;
  books[1].sign = r => { signatures++; return sign(r); };
  for (const change of [
    { seed: 1 }, { tick: dock.tick + 21 }, { cargo: 1 }, { points: 300 },
    { voyage: 4 }, { crew: [...record.crew].reverse() }, { extra: 'unobserved' },
    { at: Date.now() - 60_000 },
  ]) {
    const r = { ...record, ...change };
    r.id = [...record.id.split('/').slice(0, 3), r.seed, r.voyage, r.tick, r.at].join('/');
    deliver({ ...offer, bytes: encode([r, await books[0].sign(r)]) });
  }
  const forged = await books[0].sign({ ...record, points: 999 });
  deliver({ ...offer, bytes: encode([record, forged]) });
  deliver({ ...offer, bytes: encode([record, { ...proof, did: books[1].did }]) });
  deliver({ ...offer, from: 'unknown' });
  deliver({ ...offer, kind: 1 });
  for (const bytes of [new Uint8Array([255]), new Uint8Array(65535), encode(null), encode([{}, null])]) {
    deliver({ ...offer, bytes });
  }
  await logs[1].flush();
  assert.equal(signatures, 0);
  assert.deepEqual(await books[1].entries(), []);
  assert.deepEqual(wire, []);
  deliver(offer);
  await logs[1].flush();
  assert.equal(signatures, 1);
  assert.deepEqual(errors, []);
});

test('captain accepts only current seat proofs for an issued voyage and never waits for missing seats', async () => {
  const { logs, books, links, roster, wire, deliver, settle, errors } = await ship(3);
  logs[0].dock(dock);
  logs[0].dock({ ...dock, tick: 10000, voyage: 4 });
  await logs[0].flush();
  assert.equal(wire.length, 4);
  const [first, , next] = wire.splice(0);
  const [record] = decode(first);
  const [other] = decode(next);
  logs[1].dock(dock);
  deliver(first);
  await logs[1].flush();
  const reply = wire.shift();
  const [, proof] = decode(reply);
  deliver({ ...reply, from: roster[2].id });
  deliver({ ...reply, bytes: encode([other.id, proof]) });
  deliver({ ...reply, bytes: encode([record.id, await books[2].sign(record)]) });
  await logs[0].flush();
  assert.deepEqual((await books[0].entries()).map(e => e.proofs.length), [1, 1]);
  links[0].crew = roster.slice(0, 2);
  deliver(reply);
  await settle();
  assert.deepEqual((await books[0].entries()).map(e => e.proofs.length), [2, 1]);
  assert.deepEqual(errors, []);
});

test('no pre-join observations, cross-embark requests, disconnected replies or work after close', async () => {
  const { logs, books, links, roster, wire, deliver, settle, errors } = await ship();
  logs[0].dock(dock);
  await logs[0].flush();
  const offer = wire.shift();
  links[1].crew = [];
  logs[1].dock(dock);
  deliver(offer);
  links[1].crew = roster;
  deliver(offer);
  await logs[1].flush();
  assert.deepEqual(await books[1].entries(), []);
  links[1].crew = [{ ...roster[0], id: 'other' }, roster[1]];
  logs[1].dock(dock);
  deliver({ ...offer, from: 'other' });
  await logs[1].flush();
  assert.deepEqual(await books[1].entries(), []);
  logs[1].close();
  links[1].crew = roster;
  logs[1].dock(dock);
  deliver(offer);
  const [record] = decode(offer);
  links[0].crew = roster.slice(0, 1);
  logs[0].packet(roster[1].id, 11, encode([record.id, await books[1].sign(record)]));
  await settle();
  assert.deepEqual(await books[1].entries(), []);
  assert.equal((await books[0].entries())[0].proofs.length, 1);
  assert.deepEqual(errors, []);
});

test('disconnect during captain verification stops countersigning', async () => {
  const { logs, links, books, wire, deliver } = await ship();
  const verify = books[1].verify;
  books[1].verify = async (...args) => {
    const ok = await verify(...args);
    links[1].crew = [];
    return ok;
  };
  logs[1].dock(dock);
  logs[0].dock(dock);
  await logs[0].flush();
  deliver(wire.shift());
  await logs[1].flush();
  assert.deepEqual(links[1].crew, []);
  assert.deepEqual(wire, []);
  assert.deepEqual(await books[1].entries(), []);
});

test('failed vault writes report a string, send nothing and leave the queue usable', async () => {
  const { logs, stores, wire, errors, saved } = await ship();
  const write = stores[0].setItem;
  stores[0].setItem = () => { throw new Error('quota exceeded'); };
  logs[0].dock(dock);
  await logs[0].flush();
  assert.deepEqual(errors, ['quota exceeded']);
  assert.deepEqual(saved[0], []);
  assert.deepEqual(wire, []);
  stores[0].setItem = write;
  logs[0].dock(dock);
  await logs[0].flush();
  assert.equal(saved[0].length, 1);
  assert.equal(wire.length, 1);
});

test('guest checks redistributed proofs against its own signed record, ignores invalid and stale updates', async () => {
  const { logs, books, wire, deliver, errors, saved } = await ship(3);
  for (const log of logs) log.dock(dock);
  await logs[0].flush();
  for (const offer of wire.splice(0)) deliver(offer);
  await Promise.all(logs.map(l => l.flush()));
  for (const reply of wire.splice(0)) deliver(reply);
  await logs[0].flush();
  const update = wire.find(p => p.to === 1);
  const [id, proofs] = decode(update);
  const { record } = saved[1][0];
  const wrong = await books[2].sign({ ...record, seed: 2 });
  deliver({ ...update, bytes: encode([id, [wrong]]) });
  deliver({ ...update, bytes: encode([id, [null]]) });
  deliver({ ...update, bytes: encode([id, [proofs[2], proofs[2]]]) });
  deliver({ ...update, from: 'peer-2' });
  deliver({ ...update, bytes: encode(['unknown', proofs]) });
  await logs[1].flush();
  assert.deepEqual(saved[1].map(e => e.proofs.length), [2]);
  assert.deepEqual(await books[1].entries(), saved[1]);
  deliver(update);
  deliver(update);
  await logs[1].flush();
  assert.deepEqual(saved[1].map(e => e.proofs.length), [2, 3]);
  assert.deepEqual(await books[1].entries(), await books[0].entries());
  assert.deepEqual(errors, []);
});

test('four seats preserve the witnessed night totals and dawn across encrypted reopen', async () => {
  const { logs, books, stores, settle, errors } = await ship(4);
  const night = { ...dock, nightLamps: 20, nightScore: 2625 };
  for (const [i, log] of logs.entries()) log.dock({ ...night, tick: night.tick - i });
  await settle();
  assert.deepEqual(errors, []);
  const entries = await books[0].entries();
  assert.equal(entries.length, 1);
  assert.equal(entries[0].record.nightLamps, 20);
  assert.equal(entries[0].record.nightScore, 2625);
  assert.ok(entries[0].record.id.startsWith('yoibi/v2/'));
  assert.equal(entries[0].proofs.length, 4);
  for (const storage of stores) assert.deepEqual(await (await openLogbook({ storage })).entries(), entries);
});

test('night counters require matching local observations and cannot be downgraded to v1', async () => {
  const { logs, books, wire, deliver } = await ship();
  const night = { ...dock, nightLamps: 8, nightScore: 175 };
  logs[1].dock(night);
  logs[0].dock(night);
  await logs[0].flush();
  const offer = wire.shift();
  const [record] = decode(offer);
  const sign = books[1].sign;
  let signatures = 0;
  books[1].sign = r => { signatures++; return sign(r); };
  for (const change of [{ nightLamps: 9 }, { nightScore: 176 }]) {
    const altered = { ...record, ...change };
    deliver({ ...offer, bytes: encode([altered, await books[0].sign(altered)]) });
  }
  const legacy = { ...record, id: record.id.replace('yoibi/v2/', 'yoibi/v1/') };
  delete legacy.nightLamps;
  delete legacy.nightScore;
  deliver({ ...offer, bytes: encode([legacy, await books[0].sign(legacy)]) });
  await logs[1].flush();
  assert.equal(signatures, 0);
  assert.deepEqual(await books[1].entries(), []);
  deliver(offer);
  await logs[1].flush();
  assert.equal(signatures, 1);
  assert.equal((await books[1].entries())[0].record.nightScore, 175);
});

test('malformed or partial night observations never become signed records', async () => {
  const { logs, books, wire } = await ship();
  for (const fields of [
    { nightLamps: 4 }, { nightScore: 50 }, { nightLamps: 21, nightScore: 50 },
    { nightLamps: -1, nightScore: 50 }, { nightLamps: 4.5, nightScore: 50 },
    { nightLamps: 4, nightScore: -1 }, { nightLamps: 4, nightScore: 2 ** 32 },
  ]) logs[0].dock({ ...dock, ...fields });
  await logs[0].flush();
  assert.deepEqual(await books[0].entries(), []);
  assert.deepEqual(wire, []);
});

for (const night of [false, true]) {
  test(`bounded retries recover dropped offer, reply and final update (${night ? 'v2' : 'v1'})`, async () => {
    const { logs, books, wire, deliver, settle, errors } = await ship(3);
    const event = night ? { ...dock, nightLamps: 8, nightScore: 175 } : dock;
    const signs = books.map(() => 0);
    books.forEach((book, i) => {
      const sign = book.sign;
      book.sign = record => { signs[i]++; return sign(record); };
    });
    logs.forEach(l => l.dock(event));
    await logs[0].flush();
    wire.length = 0; // Drop initial offers.
    logs[0].retry(1000);
    await logs[0].flush();
    assert.equal(wire.length, 2);
    for (const p of wire.splice(0)) deliver(p);
    await Promise.all(logs.map(l => l.flush()));
    wire.length = 0; // Drop the guests' signatures.
    logs[0].retry(2000);
    await logs[0].flush();
    for (const p of wire.splice(0)) deliver(p);
    await Promise.all(logs.map(l => l.flush()));
    for (const p of wire.splice(0)) deliver(p);
    await logs[0].flush();
    wire.length = 0; // Drop final distribution.
    logs[0].retry(3000);
    await logs[0].flush();
    assert.ok(wire.every(p => p.kind === 12));
    await settle();
    const complete = await books[0].entries();
    assert.equal(complete.length, 1);
    assert.equal(complete[0].proofs.length, 3);
    for (const b of books) assert.deepEqual(await b.entries(), complete);
    assert.deepEqual(signs, [1, 1, 1]);
    assert.deepEqual(errors, []);
    logs[0].retry(4000);
    await logs[0].flush();
    assert.equal(wire.length, 0); // Confirmed versions stay quiet.
  });
}

test('retry work is bounded, uses monotonic intervals and stops for replaced seats or close', async () => {
  const { logs, links, roster, wire } = await ship();
  logs[0].dock(dock);
  await logs[0].flush();
  wire.length = 0;
  for (const time of [NaN, Infinity, -1]) logs[0].retry(time);
  await logs[0].flush();
  assert.equal(wire.length, 0);
  logs[0].retry(1000);
  logs[0].retry(999);
  logs[0].retry(1999);
  await logs[0].flush();
  assert.equal(wire.length, 1);
  links[0].crew = [roster[0], { ...roster[1], id: 'replacement' }];
  logs[0].retry(2000);
  await logs[0].flush();
  assert.equal(wire.length, 1);
  links[0].crew = roster;
  for (let n = 3; n < 40; n++) logs[0].retry(n * 1000);
  await logs[0].flush();
  assert.equal(wire.length, 23); // 24 rounds, including the unavailable seat.
  logs[0].close();
  logs[0].retry(50000);
  await logs[0].flush();
  assert.equal(wire.length, 23);
});
