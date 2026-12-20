import test from 'node:test';
import assert from 'node:assert/strict';
import { createDidIdentity, didSignerFromIdentity } from '@tik-choco/mistseed/identity/core';
import { MistNode, EVENT_ROOM_JOINED } from '@tik-choco/mistlib-web';
import { embark } from '../web/mist/crew.js';
import { createShipNode, subscribe } from '../web/mist/crew-node.js';
import { CONTROL, Roll, TIMEOUT, frame, shipRoom, signedControl } from '../web/mist/crew-protocol.js';

const invite = () => Buffer.from(crypto.getRandomValues(new Uint8Array(16))).toString('base64url');

async function peer(role, code) {
  const signer = await didSignerFromIdentity(await createDidIdentity());
  return { id: crypto.randomUUID(), did: signer.did, signer, role, code, room: await shipRoom(code) };
}

function member({ id, did }, seat) {
  return { id, did, seat };
}

test('private room and shared sea are independent, with no default STUN or public relay', async () => {
  const code = invite(), sea = invite();
  const room = await shipRoom(code);
  assert.equal(await shipRoom(code), room);
  assert.notEqual(await shipRoom(sea), room);
  assert.ok(!room.includes(code));
  // Read actual normalized SDK options without starting signaling.
  const node = createShipNode(crypto.randomUUID(), sea, 'ws://127.0.0.1:8312/relay');
  assert.ok(node instanceof MistNode);
  const { signaling, iceServers } = node.config;
  assert.deepEqual(iceServers, []);
  assert.equal(signaling.mode, 'nostr');
  assert.deepEqual(signaling.nostr.relays, ['ws://127.0.0.1:8312/relay']);
  assert.equal(signaling.nostr.inviteCode, sea);
  assert.ok(!JSON.stringify(node.config).includes(code));
  const local = createShipNode(crypto.randomUUID(), code);
  assert.equal(local.config.signaling.nostr.relays.length, 1);
  assert.equal(new URL(local.config.signaling.nostr.relays[0]).hostname, '127.0.0.1');
  assert.throws(() => createShipNode(crypto.randomUUID(), sea, 'https://localhost'));
});

test('embark rejects malformed credentials and roles before starting a node', async () => {
  const guest = await peer('guest', invite());
  const options = { role: 'guest', code: guest.code, book: guest };
  for (const change of [
    { code: '' }, { code: invite().slice(0, 21) }, { sea: '!' + invite() },
    { captainDid: '' }, { captainDid: 'did:key:bad' }, { book: {} }, { role: 'crew' },
  ]) await assert.rejects(embark({ ...options, ...change }), TypeError);
});

test('peer proof binds role, invitation, room, transport sender, timestamp and destination', async () => {
  const code = invite();
  const captain = await peer('captain', code), guest = await peer('guest', code);
  const roll = new Roll(captain);
  const now = Date.now();
  const join = (who, target = captain.id, at = now) => signedControl(who, 'join', target, at);
  const good = await join(guest);
  assert.ok(!Buffer.from(good).includes(code));
  assert.equal(await roll.accept(crypto.randomUUID(), good, now), undefined);
  for (const invalid of [
    await join({ ...guest, role: 'captain' }),
    await join({ ...guest, code: invite() }),
    await join({ ...guest, room: await shipRoom(invite()) }),
    await join(guest, crypto.randomUUID()),
    await join(guest, captain.id, now - 60_000),
    await join(guest, captain.id, now + 60_000),
    Uint8Array.of(CONTROL, 255), frame(CONTROL, new Uint8Array(4096)),
  ]) assert.equal(await roll.accept(guest.id, invalid, now), undefined);
  const tampered = JSON.parse(new TextDecoder().decode(good.subarray(1)));
  tampered[0][2]++;
  assert.equal(await roll.accept(guest.id, frame(CONTROL, Buffer.from(JSON.stringify(tampered))), now), undefined);
  assert.deepEqual(roll.targets(), []);
  assert.equal(await roll.accept(guest.id, good, now), 'announce');
  assert.equal(await roll.accept(guest.id, good, now + 1000), undefined);
  const impostor = { ...await peer('guest', code), id: guest.id };
  assert.equal(await roll.accept(guest.id, await join(impostor, captain.id, now + 1), now + 1), undefined);
  assert.deepEqual(roll.crew, [member(captain, 0), member(guest, 1)]);
  roll.expire(now + TIMEOUT);
  assert.deepEqual(roll.targets(), []);
  assert.equal(await roll.accept(guest.id, good, now + TIMEOUT), undefined);
});

test('four seats, one per DID, star targets, leave, timeout, and fresh peer ID rejoin', async () => {
  const code = invite(), captain = await peer('captain', code);
  const [a, b, c, d] = await Promise.all(Array.from({ length: 4 }, () => peer('guest', code)));
  const roll = new Roll(captain);
  const now = Date.now();
  async function join(guest, offset) {
    const at = now + offset;
    return roll.accept(guest.id, await signedControl(guest, 'join', captain.id, at), at);
  }
  for (const guest of [a, b, c]) assert.equal(await join(guest, 0), 'announce');
  assert.deepEqual(roll.targets(), [a.id, b.id, c.id]);
  assert.deepEqual(roll.targets(c.id), [c.id]);
  assert.equal(await join(d, 1), 'full');
  assert.deepEqual(roll.targets(d.id), []);
  const reconnect = { ...b, id: crypto.randomUUID() };
  assert.equal(await join(reconnect, 2), 'duplicate');
  assert.ok(roll.drop(b.id));
  assert.equal(await join(reconnect, 3), 'announce');
  assert.deepEqual(roll.crew, [member(captain, 0), member(a, 1), member(reconnect, 2), member(c, 3)]);
  assert.equal(await join(c, 5000), 'roster');
  roll.expire(now + TIMEOUT + 4);
  assert.deepEqual(roll.targets(), [c.id]);
  assert.equal(await join(d, TIMEOUT + 5), 'announce');
  assert.deepEqual(roll.crew, [member(captain, 0), member(d, 1), member(c, 3)]);
});

test('guest requires the invited captain and a signed, consistent roster including itself', async () => {
  const code = invite();
  const captain = await peer('captain', code), fake = await peer('captain', code);
  const guest = await peer('guest', code), other = await peer('guest', code);
  const roll = new Roll({ ...guest, captainDid: captain.did });
  let at = Date.now();
  const accept = async (from, list) => {
    const packet = await signedControl(from, list ? 'roster' : 'beacon', list ? guest.id : '', ++at, list);
    return roll.accept(from.id, packet, at);
  };
  assert.equal(await accept(fake), 'mismatch');
  assert.equal(await accept(fake, [member(fake, 0), member(guest, 1)]), 'mismatch');
  assert.equal(await accept(captain), 'join');
  const list = [member(captain, 0), member(guest, 1), member(other, 3)];
  for (const invalid of [
    [member(captain, 0), member(other, 1)],
    [member(fake, 0), member(guest, 1)],
    [member(captain, 0), member(guest, 0)],
    [member(captain, 0), member(guest, 4)],
    [...list, member(guest, 2)], [...list, member(fake, 3)],
    [member(captain, 0), member(guest, 1), member({ ...guest, id: other.id }, 2)],
  ]) assert.equal(await accept(captain, invalid), undefined);
  const packet = await signedControl(captain, 'roster', guest.id, ++at, list);
  const modified = JSON.parse(new TextDecoder().decode(packet.subarray(1)));
  modified[0][3][1].seat = 2;
  assert.equal(await roll.accept(captain.id, frame(CONTROL, Buffer.from(JSON.stringify(modified))), at), undefined);
  assert.deepEqual(roll.crew, []);
  assert.deepEqual(roll.targets(), []);
  assert.equal(await roll.accept(captain.id, packet, at), 'confirmed');
  assert.deepEqual(roll.crew, list);
  assert.deepEqual(roll.targets(), [captain.id]);
  assert.deepEqual(roll.targets(other.id), []);
  roll.expire(at + TIMEOUT);
  assert.deepEqual(roll.crew, []);
  assert.deepEqual(roll.targets(), []);
});

test('disconnect during asynchronous verification cannot revive membership', async () => {
  const code = invite(), captain = await peer('captain', code), guest = await peer('guest', code);
  const roll = new Roll(captain);
  const packet = await signedControl(guest, 'join', captain.id, Date.now());
  const pending = roll.accept(guest.id, packet);
  roll.drop(guest.id);
  assert.equal(await pending, undefined);
  assert.deepEqual(roll.targets(), []);
});

test('framing preserves binary data including subarray offsets', () => {
  const payload = Uint8Array.of(1, 0, 255, 128, 2);
  const bytes = frame(127, payload.subarray(1, 4));
  payload.fill(0);
  assert.deepEqual(bytes, Uint8Array.of(127, 0, 255, 128));
});

test('the SDK callback routes each room independently and can detach only the fleet', () => {
  const node = createShipNode(crypto.randomUUID(), invite());
  const ship = crypto.randomUUID(), fleet = crypto.randomUUID();
  const rooms = [];
  subscribe(node, ship, () => rooms.push(ship));
  const detachFleet = subscribe(node, fleet, () => rooms.push(fleet));
  // Exercise only the installed wrapper callback slot, with no transport.
  const joined = room => node._onEvent(EVENT_ROOM_JOINED, node.nodeId, new Uint8Array(), room);
  joined(undefined);
  joined(fleet);
  joined(ship);
  detachFleet();
  joined(fleet);
  joined(ship);
  assert.deepEqual(rooms, [fleet, ship, ship]);
});

test('unpinned guest retains the approved DID across a captain reconnect', async () => {
  const code = invite(), captain = await peer('captain', code), guest = await peer('guest', code);
  const roll = new Roll(guest);
  let at = Date.now();
  async function admit(who) {
    const list = [member(who, 0), member(guest, 2)];
    const packet = await signedControl(who, 'roster', guest.id, ++at, list);
    return roll.accept(who.id, packet, at);
  }
  assert.equal(await admit(captain), 'confirmed');
  assert.ok(roll.drop(captain.id));
  assert.equal(await admit(await peer('captain', code)), 'mismatch');
  const next = { ...captain, id: crypto.randomUUID() };
  assert.equal(await admit(next), 'confirmed');
  assert.deepEqual(roll.targets(), [next.id]);
  assert.deepEqual(roll.targets(captain.id), []);
});
