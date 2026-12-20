import { didKeyFromEd25519PublicKey, didSignerFromCryptoKey } from '@tik-choco/mistseed/identity/core';
import { hex } from '@tik-choco/mistvault';

export const STORE = 'yoibi.logbook.v1';

async function identity() {
  const pair = await crypto.subtle.generateKey('Ed25519', false, ['sign', 'verify']);
  const raw = await crypto.subtle.exportKey('raw', pair.publicKey);
  return { did: didKeyFromEd25519PublicKey(new Uint8Array(raw)), privateKey: pair.privateKey };
}

// Only an opaque slot and authenticated ciphertext go into Web Storage.
// IndexedDB can structured-clone non-extractable keys. Node's injected memory
// stores keep their keys in this process for the same lifetime as the tests.
const memory = new Map();

async function deviceKeys(slot, create) {
  if (!globalThis.indexedDB) {
    if (typeof window !== 'undefined') throw new Error('IndexedDB unavailable');
    if (create) memory.set(slot, create);
    return memory.get(slot);
  }
  return new Promise((resolve, reject) => {
    const open = indexedDB.open(STORE, 1);
    open.onupgradeneeded = () => open.result.createObjectStore('keys');
    open.onerror = () => reject(open.error);
    open.onsuccess = () => {
      const db = open.result;
      try {
        const tx = db.transaction('keys', create ? 'readwrite' : 'readonly');
        const store = tx.objectStore('keys');
        const request = create ? store.add(create, slot) : store.get(slot);
        tx.oncomplete = () => resolve(create ?? request.result);
        tx.onabort = () => reject(tx.error);
      } catch (error) {
        reject(error);
      } finally {
        db.close();
      }
    };
  });
}

export async function loadKeys(slot) {
  if (slot === undefined) {
    slot = hex(crypto.getRandomValues(new Uint8Array(16)));
    const encKey = await crypto.subtle.generateKey({ name: 'AES-GCM', length: 256 }, false, ['encrypt', 'decrypt']);
    const keys = await deviceKeys(slot, { encKey, ...await identity() });
    return { slot, ...keys };
  }
  if (!/^[a-f0-9]{32}$/.test(slot)) throw new Error('Invalid logbook slot');
  const keys = await deviceKeys(slot);
  if (!keys) throw new Error('Logbook device keys unavailable');
  return { slot, ...keys };
}

// The first tab uses the device DID. Other simultaneous tabs get independent
// game-only signers, even when the browser copied the opener's sessionStorage.
const signers = new Map();
export async function tabSigner({ slot, did, privateKey }) {
  if (signers.has(slot)) return signers.get(slot);
  const locks = globalThis.navigator?.locks;
  if (locks) {
    const primary = await new Promise((resolve, reject) => {
      locks.request(STORE + '.signer.' + slot, { ifAvailable: true }, lock => {
        resolve(!!lock);
        // The user agent releases this lock when the document is destroyed.
        if (lock) return new Promise(() => {});
      }).catch(reject);
    });
    if (!primary) ({ did, privateKey } = await identity());
  }
  const signer = Object.freeze(didSignerFromCryptoKey(did, privateKey));
  signers.set(slot, signer);
  return signer;
}

let pending = Promise.resolve();
export function exclusive(action) {
  const locks = globalThis.navigator?.locks;
  if (locks) return locks.request(STORE, action);
  const result = pending.then(action);
  pending = result.catch(() => {});
  return result;
}
