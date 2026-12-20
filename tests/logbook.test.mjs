import test from 'node:test';
import assert from 'node:assert/strict';
import { verify as verifyFile, canonicalJson } from '@tik-choco/mistsign';
import { signStringWithDidIdentity, verifyStringWithDid } from '@tik-choco/mistseed/identity/core';
import { decryptBlob, deriveEscrowKeys, encryptBlob, hex, utf8 } from '@tik-choco/mistvault';
import { openLogbook } from '../web/mist/logbook.js';

function memory() {
  const data = new Map();
  return {
    data,
    getItem: key => data.get(key) ?? null,
    setItem: (key, value) => data.set(key, String(value)),
  };
}

const open = (storage = memory()) => openLogbook({ storage });
const voyage = (...crew) => ({
  id: '夜航/42', seed: 13, tick: 1002, points: 125.5, cargo: 3, crew,
  at: 1740194000123, weather: { wind: [1, -2], state: '凪' },
});

test('game-only persistent DID, MistSeed peer signer and genuine detached MistSign proof', async () => {
  const storage = memory();
  const [a, again] = await Promise.all([open(storage), open(storage)]);
  const b = await open();
  assert.equal(a.did, again.did);
  assert.notEqual(a.did, b.did);
  assert.equal(a.did, a.signer.did);
  assert.ok(await verifyStringWithDid(a.did, 'peer', await signStringWithDidIdentity(a.signer, 'peer')));
  const record = voyage(a.did, b.did);
  const first = JSON.parse(JSON.stringify(await a.sign(record)));
  const result = await verifyFile({
    signature: JSON.stringify(first.signature), content: utf8(canonicalJson(record)), options: { expect: a.did },
  });
  assert.equal(result.status, 'verified');
  assert.ok(await b.verify(Object.fromEntries(Object.entries(record).reverse()), first));
  const pending = a.append(record, [first]);
  record.weather.wind[0] = 200;
  first.did = b.did;
  const saved = await pending;
  assert.deepEqual(saved.record, voyage(a.did, b.did));
  assert.equal(saved.proofs[0].did, a.did);
  assert.deepEqual(await (await open(storage)).entries(), [saved]);
  saved.record.points = 0;
  assert.equal((await again.entries())[0].record.points, 125.5);
  assert.deepEqual([...storage.data.keys()], ['yoibi.logbook.v1']);
  const raw = [...storage.data.values()][0];
  for (const text of [a.did, record.id, 'privateKey', 'points']) assert.ok(!raw.includes(text));
});

test('concurrent writes merge signatures in crew order, deduplicate and reject ID conflicts', async () => {
  const storage = memory();
  const [a, local, b] = await Promise.all([open(storage), open(storage), open()]);
  const record = voyage(a.did, b.did);
  const [one, two] = await Promise.all([a.sign(record), b.sign(record)]);
  const next = { ...record, id: 'next' };
  const nextProof = await a.sign(next);
  await Promise.all([local.append(record, [two]), a.append(next, [nextProof]), a.append(record, [one])]);
  assert.deepEqual((await a.append(record, [one])).proofs, [one, two]);
  const before = await local.entries();
  assert.equal(before.length, 2);
  const conflict = { ...record, tick: 1003 };
  await assert.rejects(a.append(conflict, [await a.sign(conflict)]), /Conflicting/);
  assert.deepEqual(await a.entries(), before);
});

test('rejects changed data, wrong signer, non-crew, invalid fields, missing and repeated proofs', async () => {
  const [a, b, outsider] = await Promise.all([open(), open(), open()]);
  const record = voyage(a.did, b.did);
  const proof = await a.sign(record);
  await assert.rejects(outsider.sign(record));
  for (const altered of [
    { ...record, points: 200 }, { ...record, extra: true }, { ...record, crew: [b.did] },
    { ...record, weather: { ...record.weather, wind: [1, 0] } },
  ]) {
    assert.equal(await a.verify(altered, proof), false);
    await assert.rejects(a.append(altered, [proof]));
  }
  for (const bad of [null, {}, { ...proof, did: b.did },
    { ...proof, signature: { ...proof.signature, signature: 'bogus' } }]) {
    assert.equal(await b.verify(record, bad), false);
    await assert.rejects(a.append(record, [bad]));
  }
  for (const bad of [{ tick: 0.5 }, { at: 1.5 }, { seed: NaN }, { crew: [a.did, a.did] }]) {
    await assert.rejects(a.sign({ ...record, ...bad }));
  }
  await assert.rejects(a.append(record, []));
  await assert.rejects(a.append(record, [proof, proof]));
  assert.deepEqual(await a.entries(), []);
});

test('MistVault accepts a custom code, imports partial countersignatures and preserves target identity', async () => {
  const [a, b] = await Promise.all([open(), open()]);
  const storage = memory();
  const target = await open(storage);
  const record = voyage(a.did, b.did);
  const [one, two] = await Promise.all([a.sign(record), b.sign(record)]);
  await a.append(record, [one]);
  await target.append(record, [two]);
  const code = '灯台 03 / navigation';
  const bytes = await a.exportVault(code);
  assert.ok(bytes instanceof Uint8Array);
  assert.notDeepEqual(bytes, await a.exportVault(code));
  assert.equal(await target.importVault(code, bytes), 1);
  assert.equal(await target.importVault(code, bytes), 1);
  const again = await open(storage);
  assert.equal(again.did, target.did);
  assert.deepEqual(await again.entries(), [{ record, proofs: [one, two] }]);
  const restored = await open();
  await restored.importVault(code, await again.exportVault(code));
  assert.deepEqual(await restored.entries(), await again.entries());
  for (const proof of (await restored.entries())[0].proofs) assert.ok(await restored.verify(record, proof));
});

test('wrong code, tampering, re-sealed invalid signatures and quota errors leave the snapshot unchanged', async () => {
  const storage = memory();
  const [a, target] = await Promise.all([open(), open(storage)]);
  const record = voyage(a.did);
  const other = { ...record, id: 'second' };
  await a.append(record, [await a.sign(record)]);
  await a.append(other, [await a.sign(other)]);
  const keep = { ...voyage(target.did), id: 'keep' };
  await target.append(keep, [await target.sign(keep)]);
  const before = await target.entries();
  const raw = new Map(storage.data);
  const code = 'bayside-11';
  const bytes = await a.exportVault(code);
  await assert.rejects(a.exportVault('  '));
  await assert.rejects(target.importVault('wrong', bytes));
  await assert.rejects(target.importVault(code, bytes.slice(0, 27)));
  for (const offset of [0, 16, bytes.length - 1]) {
    const bad = bytes.slice();
    bad[offset] ^= 1;
    await assert.rejects(target.importVault(code, bad));
  }
  // Even someone with the backup code cannot change a signed voyage.
  const salt = bytes.slice(0, 16);
  const { encKey, slot } = await deriveEscrowKeys('yoibi.logbook.backup.v1/' + hex(salt), code);
  const plain = await decryptBlob(encKey, slot, 1, bytes.slice(16));
  const payload = JSON.parse(new TextDecoder().decode(plain));
  assert.deepEqual(Object.keys(payload).sort(), ['entries', 'type']);
  assert.deepEqual(payload.entries, await a.entries());
  payload.entries[1].record.points++;
  const forged = await encryptBlob(encKey, slot, 1, utf8(JSON.stringify(payload)));
  await assert.rejects(target.importVault(code, Uint8Array.from([...salt, ...forged])), /signature/);
  storage.setItem = () => { throw new Error('QuotaExceededError'); };
  await assert.rejects(target.importVault(code, bytes), /Quota/);
  await assert.rejects(target.append(record, [await a.sign(record)]), /Quota/);
  assert.deepEqual(storage.data, raw);
  assert.deepEqual(await target.entries(), before);
});

test('corrupt local ciphertext is never silently reset or overwritten', async () => {
  const storage = memory();
  const book = await open(storage);
  const record = voyage(book.did);
  const proof = await book.sign(record);
  await book.append(record, [proof]);
  const [[key, good]] = storage.data;
  const corrupt = good.slice(0, -4) + (good.at(-4) === 'A' ? 'B' : 'A') + good.slice(-3);
  storage.setItem(key, corrupt);
  await assert.rejects(open(storage));
  await assert.rejects(book.entries());
  await assert.rejects(book.append(record, [proof]));
  assert.equal(storage.getItem(key), corrupt);
  storage.setItem(key, good);
  assert.deepEqual(await book.entries(), [{ record, proofs: [proof] }]);
});

test('night metadata survives vault export and import without changing older signed bytes', async () => {
  const source = await open(), target = await open();
  const old = voyage(source.did);
  const night = { ...voyage(source.did), id: 'yoibi/v2/dawn', nightLamps: 20, nightScore: 2625 };
  const oldProof = await source.sign(old);
  await source.append(old, [oldProof]);
  await source.append(night, [await source.sign(night)]);
  await target.importVault('night archive', await source.exportVault('night archive'));
  const entries = await target.entries();
  assert.deepEqual(entries, await source.entries());
  assert.deepEqual(entries[0], { record: old, proofs: [oldProof] });
  assert.ok(await target.verify(entries[0].record, entries[0].proofs[0]));
  assert.equal(entries[1].record.nightLamps, 20);
  for (const fields of [{ nightLamps: 20 }, { nightLamps: 21, nightScore: 0 }, { nightScore: 50 }]) {
    await assert.rejects(source.sign({ ...old, ...fields }), /Invalid voyage/);
  }
});
