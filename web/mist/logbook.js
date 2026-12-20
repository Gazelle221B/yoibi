import { canonicalJson, parseStrictJson, signFile, verify as verifyFile } from '@tik-choco/mistsign';
import { base64url, decryptBlob, deriveEscrowKeys, encryptBlob, fromBase64url, hex, utf8 } from '@tik-choco/mistvault';
import { exclusive, loadKeys, STORE, tabSigner } from './logbook-keys.js';

import { validNight } from './voyage-night.js';

const FILE = 'yoibi-voyage-v1.json';
const VAULT = 'yoibi.logbook.backup.v1';
const SALT_SIZE = 16;

function content(record, did) {
  const { id, seed, tick, points, cargo, crew, at } = record;
  if (typeof id !== 'string' || !id || !validNight(record) || ![seed, points, cargo].every(Number.isFinite) ||
      ![tick, at].every(Number.isSafeInteger) || !Array.isArray(crew) ||
      !crew.every(member => typeof member === 'string' && member.length > 0) ||
      new Set(crew).size !== crew.length || !crew.includes(did)) {
    throw new Error('Invalid voyage or signer outside crew');
  }
  return utf8(canonicalJson(record));
}

async function verify(record, proof) {
  try {
    const { did, signature } = proof;
    if (Object.keys(proof).length !== 2 || signature.fromId !== did || 'delegation' in signature) return false;
    const outcome = await verifyFile({
      content: content(record, did), contentName: FILE,
      signature: canonicalJson(signature), options: { expect: did },
    });
    return outcome.status === 'verified' && outcome.result.file.nameMatches && outcome.result.signer.leaf === did;
  } catch {
    return false;
  }
}

async function checkEntry({ record, proofs }) {
  if (!Array.isArray(proofs) || !proofs.length || proofs.length > record.crew.length ||
      new Set(proofs.map(p => p.did)).size !== proofs.length) {
    throw new Error('Missing or duplicate voyage signature');
  }
  for (const proof of proofs) {
    if (!await verify(record, proof)) throw new Error('Invalid voyage signature');
  }
  return { record, proofs };
}

// Same voyage ID may gain signatures, never lose one or change its record.
function merge(index, incoming) {
  const { record, proofs } = incoming;
  const current = index.get(record.id);
  if (current && canonicalJson(current.record) !== canonicalJson(record)) {
    throw new Error('Conflicting voyage ID');
  }
  const byDid = new Map((current?.proofs ?? []).map(p => [p.did, p]));
  for (const proof of proofs) {
    if (!byDid.has(proof.did)) byDid.set(proof.did, proof);
  }
  const entry = { record, proofs: record.crew.filter(did => byDid.has(did)).map(did => byDid.get(did)) };
  index.set(record.id, entry);
  return entry;
}

async function vaultKeys(code, salt) {
  if (typeof code !== 'string' || !code.trim()) throw new Error('Vault code required');
  return deriveEscrowKeys(VAULT + '/' + hex(salt), code);
}

export async function openLogbook({ storage = localStorage } = {}) {
  return exclusive(async () => {
    const initial = storage.getItem(STORE);
    const keys = await loadKeys(initial == null ? undefined : initial.split('.', 1)[0]);
    const { encKey, slot } = keys;
    const prefix = slot + '.';

    async function read() {
      const value = storage.getItem(STORE);
      if (!value?.startsWith(prefix)) throw new Error('Logbook missing or replaced');
      const blob = fromBase64url(value.slice(prefix.length));
      return parseStrictJson(await decryptBlob(encKey, slot, 1, blob));
    }

    async function save(entries) {
      const blob = await encryptBlob(encKey, slot, 1, utf8(canonicalJson(entries)));
      storage.setItem(STORE, prefix + base64url(blob));
    }

    if (initial == null) await save([]);
    else await read();
    const signer = await tabSigner(keys);
    const entries = () => exclusive(read);

    // Read the latest snapshot inside the lock. A failed verification, merge,
    // encryption or quota check leaves the previous single storage item intact.
    function commit(additions) {
      return exclusive(async () => {
        const index = new Map((await read()).map(entry => [entry.record.id, entry]));
        for (const entry of additions) merge(index, entry);
        await save([...index.values()]);
        return index;
      });
    }

    return {
      did: signer.did, signer, verify, entries,
      async sign(record) {
        const bytes = await signFile(content(record, signer.did), signer, { name: FILE });
        return { did: signer.did, signature: parseStrictJson(bytes, 'signature') };
      },
      async append(record, proofs) {
        const entry = await checkEntry(JSON.parse(canonicalJson({ record, proofs })));
        const index = await commit([entry]);
        return index.get(entry.record.id);
      },
      async exportVault(code) {
        const salt = crypto.getRandomValues(new Uint8Array(SALT_SIZE));
        const backup = await vaultKeys(code, salt);
        const payload = utf8(canonicalJson({ type: VAULT, entries: await entries() }));
        const blob = await encryptBlob(backup.encKey, backup.slot, 1, payload);
        const bytes = new Uint8Array(salt.length + blob.length);
        bytes.set(salt);
        bytes.set(blob, salt.length);
        return bytes;
      },
      async importVault(code, bytes) {
        if (!(bytes instanceof Uint8Array) || bytes.length < SALT_SIZE + 28) throw new Error('Invalid vault');
        const copy = new Uint8Array(bytes);
        const backup = await vaultKeys(code, copy.subarray(0, SALT_SIZE));
        const payload = parseStrictJson(await decryptBlob(backup.encKey, backup.slot, 1, copy.subarray(SALT_SIZE)));
        if (payload.type !== VAULT || !Array.isArray(payload.entries)) throw new Error('Invalid logbook vault');
        const additions = [];
        for (const entry of payload.entries) additions.push(await checkEntry(entry));
        await commit(additions);
        return additions.length;
      },
    };
  });
}
