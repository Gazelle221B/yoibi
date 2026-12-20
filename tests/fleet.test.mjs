import test from 'node:test';
import assert from 'node:assert/strict';
import { setTimeout as delay } from 'node:timers/promises';
import { createDidIdentity, didSignerFromIdentity } from '@tik-choco/mistseed/identity/core';
import {
  EVENT_RAW, EVENT_AOI_NODES, EVENT_AOI_LEFT, EVENT_PEER_DISCONNECTED, EVENT_ALL_CONNECTIONS_LOST,
  DELIVERY_RELIABLE, DELIVERY_UNRELIABLE, DELIVERY_UNRELIABLE_ORDERED,
} from '@tik-choco/mistlib-web';
import { createShipNode, subscribe } from '../web/mist/crew-node.js';
import { joinFleet } from '../web/mist/fleet.js';
import {
  CONTROL, STATE, decodeShip, encodeShip, seaRoom, signEvent, validShip, verifyEvent,
} from '../web/mist/fleet-protocol.js';

const invite = () => Buffer.from(crypto.getRandomValues(new Uint8Array(16))).toString('base64url');
const seed = 0xfba0234c;
const ship = (x, cargo = 0) => ({
  x, z: 0, speed: 0, yaw: 0, hp: 95, cargo, dim: false, score: 0, voyages: 0,
});
const json = data => new TextEncoder().encode(JSON.stringify(data));
const control = pkt => JSON.parse(new TextDecoder().decode(pkt.bytes.subarray(1)))[0];
async function until(condition) {
  for (let i = 0; i < 200; i++) {
    if (condition()) return;
    await delay(5);
  }
  assert.fail('asynchronous event timed out');
}

// Real ShipNode room dispatcher and MistSeed, in-memory replacement for WASM I/O.
async function harness(t, ax = 50, bx = 150) {
  let now = Date.now();
  t.mock.method(Date, 'now', () => now);
  const sea = invite(), room = await seaRoom(sea);
  const clients = new Map(), packets = [], errors = [];
  async function add(state) {
    const id = crypto.randomUUID();
    const signer = await didSignerFromIdentity(await createDidIdentity());
    const book = { signer, did: signer.did };
    const node = createShipNode(id, sea);
    const crewRoom = 'crew-' + id;
    const joined = new Set([crewRoom]), signals = [], positions = [];
    let aoiRange = 10;
    Object.assign(node, {
      getConfig: () => ({ aoiRange }),
      setConfig(c) { aoiRange = c.aoiRange; return true; },
      isRoomJoined: r => joined.has(r),
      async joinRoomAsync(r) { joined.add(r); },
      leaveRoom(r) { joined.delete(r); },
      updatePosition(...args) { positions.push(args); },
      sendMessage(to, bytes, delivery, r) {
        packets.push({ from: id, to, bytes, delivery, room: r });
        clients.get(to)?.emit(EVENT_RAW, id, bytes, r);
      },
    });
    const link = {
      id, node, room: crewRoom, crew: [{ id, did: signer.did, seat: 0 }],
      subscribeRoom: (r, fn) => subscribe(node, r, fn),
    };
    const options = { link, sea, book, seed, onStatus: e => errors.push(e), onSignal: s => signals.push(s) };
    const fleet = await joinFleet(options);
    const item = {
      id, link, state, signals, positions, fleet, joined, options, identity: { id, signer, room, sea, seed },
      emit: (type, from, bytes, r = room) => node._onEvent(type, from, bytes, r),
      update: () => fleet.update(item.state),
    };
    clients.set(id, item);
    return item;
  }
  const a = await add(ship(ax, 1)), b = await add(ship(bx));
  const advance = ms => { now += ms; };
  const step = ms => { advance(ms); a.update(); b.update(); };
  const aoi = json([a, b].map(({ id, state }) => ({ id, x: state.x, y: 0, z: state.z })));
  step(0);
  for (const c of clients.values()) c.emit(EVENT_AOI_NODES, 'rust', aoi);
  step(250);
  await until(() => packets.length === 2);
  // While signatures resolve no state can be emitted. Advance at frame intervals.
  await until(() => {
    if (a.fleet.stats().peers && b.fleet.stats().peers) return true;
    step(250);
    return false;
  });
  t.after(() => {
    a.fleet.close();
    b.fleet.close();
    assert.deepEqual(errors, []);
  });
  return { a, b, packets, errors, sea, room, advance, step };
}

test('32-byte little-endian roundtrip, bounds, clock, seed and offset', () => {
  const s = { ...ship(99.125, 4), z: -777.11, hp: 58.4, yaw: -1.2, dim: true, speed: 10.44 };
  const now = Date.now(), bytes = encodeShip(s, seed, now, 4);
  const buf = new Uint8Array(37);
  buf.set(bytes, 5);
  const decoded = decodeShip(buf.subarray(5), seed, now);
  assert.equal(bytes.length, 32);
  assert.ok(Math.abs(decoded.x - s.x) < 0.026);
  assert.ok(Math.abs(decoded.z - s.z) < 0.026);
  assert.ok(Math.abs(decoded.yaw - s.yaw) < 0.00005);
  assert.equal(decoded.hp, 58.5);
  assert.equal(decoded.speed, s.speed);
  assert.equal(decoded.dim, true);
  for (const bad of [{ cargo: 5 }, { z: NaN }, { speed: -1 }, { speed: 65 }, { score: -1 },
    { hp: 101 }, { voyages: 0.5 }, { yaw: Infinity }, { z: 1080 }, { dim: 1 }]) {
    assert.ok(!validShip({ ...s, ...bad }));
  }
  assert.ok(!decodeShip(bytes, seed + 1, now));
  assert.ok(!decodeShip(bytes, seed, now + 3000));
  assert.ok(!decodeShip(bytes, seed, now - 1501));
  assert.ok(!decodeShip(bytes.subarray(1), seed, now));
  for (const i of [0, 1, 2, 3, 23]) {
    const bad = bytes.slice();
    bad[i] = 255;
    assert.ok(!decodeShip(bad, seed, now));
  }
});

test('private sea, room-bound captain, AOI nearest 12, throttled traffic and teardown', async t => {
  const { a, b, room, packets, sea, step } = await harness(t);
  assert.ok(!room.includes(sea));
  assert.notEqual(await seaRoom(invite()), room);
  await assert.rejects(seaRoom('bad'));
  await assert.rejects(joinFleet(a.options));
  await assert.rejects(joinFleet({ ...a.options, link: { ...a.link, crew: [] } }));
  assert.deepEqual(a.positions.at(-1), [50, 0, 0, room]);
  assert.equal(a.link.node.getConfig().aoiRange, 480);
  assert.ok(packets.every(p => p.room === room && p.to && !Buffer.from(p.bytes).includes(sea)));
  assert.ok(packets.every(p => p.bytes[0] === STATE ?
    p.bytes.length === 32 && p.delivery === DELIVERY_UNRELIABLE_ORDERED :
    control(p)[0] === 'hello' && p.delivery === DELIVERY_UNRELIABLE));
  const previous = packets.length;
  for (let i = 0; i < 249; i++) step(1);
  assert.equal(packets.length, previous);
  step(1);
  assert.equal(packets.length, previous + 2);
  const list = Array.from({ length: 16 }, (_, i) => ({ id: 'c' + i, x: 51 + i, z: 0 }));
  list.unshift({ id: b.id, x: 150, z: 0 });
  a.emit(EVENT_AOI_NODES, '', json(list), a.link.room);
  assert.equal(a.fleet.stats().peers, 1);
  a.emit(EVENT_AOI_NODES, '', json(list));
  assert.equal(a.fleet.stats().aoi, 12);
  assert.equal(a.fleet.stats().peers, 0);
  a.fleet.close();
  a.fleet.close();
  assert.deepEqual([...a.joined], [a.link.room]);
  assert.equal(a.link.node.getConfig().aoiRange, 10);
  assert.ok(Object.values(a.fleet.stats()).every(Number.isFinite));
});

test('signed events bind raw sender, invite, room, seed, recipient, kind and maritime limits', async t => {
  const { a, b } = await harness(t);
  const now = Date.now(), valid = ['signal', seed, b.id, now, 4, 50, 0];
  const verify = (bytes, identity = b.identity, from = a.id) => verifyEvent(identity, from, bytes, now);
  const bytes = await signEvent(a.identity, valid);
  assert.equal((await verify(bytes)).did, a.options.book.did);
  assert.ok(!await verify(bytes, b.identity, b.id));
  for (const change of [{ sea: invite() }, { room: 'wrong' }, { id: a.id }, { seed: 0 }]) {
    assert.ok(!await verify(bytes, { ...b.identity, ...change }));
  }
  const forged = bytes.slice();
  forged.set(json([valid.slice(0, 4).concat(3, 50, 0), JSON.parse(new TextDecoder().decode(bytes.slice(1)))[1]]), 1);
  assert.ok(!await verify(forged));
  for (const data of [
    ['signal', seed, b.id, now - 6001, 1, 1, 1],
    ['signal', seed, b.id, now, 0, 0, 0],
    ['signal', seed, b.id, now, 1, 1081, 0],
    ['bank', seed, b.id, now, 1, 1, 1, 100, 1, 44.001, 0],
  ]) assert.ok(!await verify(await signEvent(a.identity, data)));
  assert.ok(!await verify(Uint8Array.of(CONTROL, 0xff)));
});

test('mutual 300m and 6s inclusive, signed bank at 44m, duplicated packets pay and sound once', async t => {
  const { a, b, step, packets } = await harness(t, 50, -250);
  a.fleet.signal(4);
  await until(() => b.signals.length === 1);
  const signal = packets.at(-1);
  assert.equal(signal.delivery, DELIVERY_RELIABLE);
  assert.equal(b.signals[0].tag, b.fleet.ships()[0].tag);
  assert.equal(b.signals[0].id, a.id);
  assert.equal(b.signals[0].kind, 4);
  assert.equal(a.fleet.stats().links, 0);
  b.emit(EVENT_RAW, a.id, signal.bytes);
  for (let i = 0; i < 24; i++) step(250);
  b.fleet.signal();
  await until(() => a.signals.length === 1);
  assert.equal(a.fleet.stats().links, 1);
  assert.equal(b.fleet.stats().links, 1);
  assert.equal(b.signals.length, 1);
  a.state = { ...ship(44), score: 100, voyages: 1 };
  step(250);
  await until(() => a.fleet.stats().bonus === 50 && b.fleet.stats().bonus === 50);
  for (const p of packets.slice().filter(p => p.bytes[0] === CONTROL && ['bank', 'ack'].includes(control(p)[0]))) {
    assert.equal(p.delivery, DELIVERY_RELIABLE);
    (p.to === b.id ? b : a).emit(EVENT_RAW, p.from, p.bytes);
  }
  step(250);
  await delay(20);
  assert.equal(a.link.fleetBonus, 50);
  assert.equal(b.link.fleetBonus, 50);
  assert.equal(a.state.score, 100);
});

for (const [gap, ms] of [[300.05, 250], [300, 6001]]) {
  test('no link outside threshold (' + gap + 'm, ' + ms + 'ms)', async t => {
    const { a, b, step } = await harness(t, 0, gap);
    a.fleet.signal();
    await until(() => b.signals.length === 1);
    for (let i = 0; i < Math.floor(ms / 250); i++) step(250);
    step(ms % 250);
    b.fleet.signal(2);
    await until(() => a.signals.length === 1);
    assert.equal(a.fleet.stats().links + b.fleet.stats().links, 0);
  });
}

test('a valid DID cannot invent a bank, score increment, link, cargo, or acknowledgement', async t => {
  const { a, b, packets, advance } = await harness(t, 50, 100);
  a.fleet.signal(2);
  b.fleet.signal(1);
  await until(() => a.signals.length && b.signals.length);
  const [mine, theirs] = [a, b].map(c =>
    control(packets.find(p => p.from === c.id && p.bytes[0] === CONTROL && control(p)[0] === 'signal'))[3]);
  for (const [type, args] of [
    ['bank', [mine, theirs, 1, 700, 1, 44, 0]],
    ['bank', [mine, theirs, 1, 700, 4, 44, 0]],
    ['bank', [mine + 1, theirs, 1, 100, 1, 44, 0]],
    ['bank', [mine, theirs, 2, 100, 1, 44, 0]],
    ['bank', [mine, theirs, 1, 100, 1, -44, 0]],
    ['ack', [theirs, mine, 1, 100, 1, 44, 0]],
  ]) {
    advance(1);
    b.emit(EVENT_RAW, a.id, await signEvent(a.identity, [type, seed, b.id, Date.now(), ...args]));
  }
  await delay(40);
  assert.equal(b.fleet.stats().bonus + a.fleet.stats().bonus, 0);
  a.state = { ...ship(44.1), score: 100, voyages: 1 };
  a.update();
  await delay(10);
  assert.ok(!packets.some(p => p.bytes[0] === CONTROL && control(p)[0] === 'bank'));
});

test('state ordering, bounded extrapolation, timeout and immediate AOI/disconnect cleanup', async t => {
  const { a, b, step, advance } = await harness(t);
  b.state = { ...ship(151), speed: 10, yaw: Math.PI / 2 };
  step(250);
  a.emit(EVENT_RAW, b.id, encodeShip(ship(22), seed, Date.now() - 1));
  a.emit(EVENT_RAW, b.id, encodeShip(ship(23), seed + 1, Date.now() + 1));
  advance(1000);
  assert.equal(a.fleet.ships()[0].x, 154.5);
  advance(2000);
  assert.equal(a.fleet.ships().length, 0);
  step(250);
  assert.equal(a.fleet.stats().peers, 1);
  a.emit(EVENT_AOI_LEFT, b.id);
  b.emit(EVENT_PEER_DISCONNECTED, a.id);
  step(250);
  assert.equal(a.fleet.stats().peers + b.fleet.stats().peers, 0);
});

test('room loss invalidates in-flight verification and sound', async t => {
  const { a, b, errors } = await harness(t);
  a.fleet.signal();
  b.emit(EVENT_ALL_CONNECTIONS_LOST, b.id);
  assert.equal(errors.pop(), '船団との通信が途切れました');
  await delay(20);
  assert.equal(b.signals.length, 0);
  assert.equal(b.fleet.stats().peers, 0);
});

test('an unordered hello can pass an ordered bank without suppressing it or rolling back the lease', async t => {
  const { a, b, step } = await harness(t);
  a.fleet.signal();
  b.fleet.signal();
  await until(() => a.fleet.stats().links && b.fleet.stats().links);
  let bank;
  const original = a.link.node.sendMessage;
  a.link.node.sendMessage = (to,bytes,delivery,room) => {
    if (bytes[0] === CONTROL && control({ bytes })[0] === 'bank') {
      bank = { bytes, delivery };
      return;
    }
    original(to,bytes,delivery,room);
  };
  a.state = { ...ship(43), score: 100, voyages: 1, tide: 1 };
  step(10);
  await until(() => bank);
  assert.equal(bank.delivery, DELIVERY_RELIABLE);
  const old = await signEvent(a.identity, ['hello', seed, b.id, Date.now(), 2]);
  a.state.tide = 5;
  step(250);
  await until(() => b.fleet.ships()[0]?.tide === 5);
  b.emit(EVENT_RAW, a.id, old);
  b.emit(EVENT_RAW, a.id, bank.bytes);
  await until(() => a.fleet.stats().bonus === 50 && b.fleet.stats().bonus === 50);
  assert.equal(b.fleet.ships()[0].tide, 5);
});

test('signed bank waits for matching post-unload state on the independent channel', async t => {
  const { a, b, packets, step } = await harness(t);
  a.fleet.signal();
  b.fleet.signal();
  await until(() => a.fleet.stats().links && b.fleet.stats().links);
  a.state = { ...ship(43), score: 100, voyages: 1 };
  step(10); // immediately send the receipt, before the next 4 Hz datagram
  await until(() => packets.some(p => p.bytes[0] === CONTROL && control(p)[0] === 'bank'));
  await delay(20);
  assert.equal(a.fleet.stats().bonus + b.fleet.stats().bonus, 0);
  step(250);
  await until(() => a.fleet.stats().bonus === 50 && b.fleet.stats().bonus === 50);
});

test('AOI and state alone do not authenticate identity, and a dead lease cannot be extended by state', async t => {
  const { a, b, advance } = await harness(t);
  const id = crypto.randomUUID();
  a.emit(EVENT_AOI_NODES, '', json([{ id: b.id, x: 150, z: 0 }, { id, x: 60, z: 0 }]));
  a.emit(EVENT_RAW, id, encodeShip(ship(60), seed, Date.now()));
  assert.deepEqual(a.fleet.ships().map(s => s.id), [b.id]);
  for (let i = 0; i < 13; i++) {
    advance(1000);
    a.emit(EVENT_RAW, b.id, encodeShip(b.state, seed, Date.now()));
  }
  assert.equal(a.fleet.stats().peers, 0);
});

test('moving outside 300m severs the link until a new exchange', async t => {
  const { a, b, step } = await harness(t, 50, -249);
  a.fleet.signal();
  b.fleet.signal();
  await until(() => a.fleet.stats().links && b.fleet.stats().links);
  b.state.x = -251;
  step(250);
  assert.equal(a.fleet.stats().links + b.fleet.stats().links, 0);
  b.state.x = -249;
  step(250);
  b.fleet.signal();
  await until(() => a.signals.length === 2);
  assert.equal(a.fleet.stats().links + b.fleet.stats().links, 0);
});

test('signed tide updates immediately without changing 32-byte snapshots', async t => {
  const {a,b,packets,advance}=await harness(t);
  assert.equal(a.fleet.ships()[0].tide,0);
  const at=packets.length;
  advance(1);b.state.tide=27;b.update();
  await until(()=>a.fleet.ships()[0]?.tide===27);
  const changed=packets.slice(at);
  assert.equal(changed.filter(p=>p.bytes[0]===STATE).length,0);
  assert.deepEqual(control(changed.find(p=>p.bytes[0]===CONTROL)).slice(4),[27]);
  advance(1);b.state.tide=1999999;b.update();
  await until(()=>a.fleet.ships()[0]?.tide===1999999);
  for(const tide of [-1,2000000,1.5,NaN]){
    advance(1);b.state.tide=tide;b.update();
    await delay(5);assert.equal(a.fleet.ships()[0].tide,1999999);
  }
  const now=Date.now();
  for(const args of [[],[-1],[2000000],[1.5],[1,2]]){
    const bytes=await signEvent(b.identity,['hello',seed,a.id,now,...args]);
    assert.equal(await verifyEvent(a.identity,b.id,bytes,now),undefined);
  }
});

test('next night preserves earned bonus and sea membership while removing old links and pending events', async t=>{
  const {a,b,step,packets,room}=await harness(t);
  a.fleet.signal();b.fleet.signal();
  await until(()=>a.fleet.stats().links&&b.fleet.stats().links);
  a.state={...ship(43),score:100,voyages:1};step(250);
  await until(()=>a.fleet.stats().bonus===50&&b.fleet.stats().bonus===50);
  const old=packets.slice();
  const next=(seed+1)>>>0;
  // Enqueue old-night work and switch immediately, including validation in flight.
  const stale=await signEvent(b.identity,['hello',seed,a.id,Date.now()+1,83]);
  a.emit(EVENT_RAW,b.id,stale);a.fleet.signal();
  assert.equal(a.fleet.nextNight(next),true);
  assert.equal(a.fleet.nextNight(next),false);
  assert.equal(a.fleet.nextNight(-1),false);
  await delay(20);
  assert.equal(a.fleet.stats().peers,0);
  assert.equal(a.fleet.stats().links,0);
  assert.equal(a.fleet.stats().bonus,50);
  assert.equal(a.joined.has(room),true);
  a.state={...ship(50),seed:next,tide:0};a.update();
  const aoi=json([a,b].map(c=>({id:c.id,x:c.state.x,z:0})));
  a.emit(EVENT_AOI_NODES,'',aoi);step(250);
  await delay(20);
  assert.equal(a.fleet.stats().peers,0); // b is still sailing the previous night.
  b.fleet.nextNight(next);b.state={...ship(150),seed:next,tide:7};b.update();
  b.emit(EVENT_AOI_NODES,'',aoi);
  await until(()=>{step(250);return a.fleet.stats().peers&&b.fleet.stats().peers;});
  assert.equal(a.fleet.ships()[0].tide,7);
  assert.equal(b.fleet.ships()[0].tide,0);
  for(const p of old)(p.to===a.id?a:b).emit(EVENT_RAW,p.from,p.bytes);
  await delay(20);
  assert.equal(a.fleet.ships()[0].tide,7);
  assert.equal(a.fleet.stats().links+b.fleet.stats().links,0);
  assert.equal(a.fleet.stats().bonus+b.fleet.stats().bonus,100);
  a.fleet.signal();b.fleet.signal();
  await until(()=>a.fleet.stats().links&&b.fleet.stats().links);
});

test('the next position tick can recover a lost signed horn without signing it again',async t=>{
  const {a,b,step,advance}=await harness(t);
  const calls=[];
  const original=a.link.node.sendMessage;
  a.link.node.sendMessage=(to,bytes,delivery,room)=>{
    if(bytes[0]===CONTROL&&control({bytes})[0]==='signal'){
      calls.push({bytes:bytes.slice(),delivery});
      if(calls.length===1)return;
    }
    original(to,bytes,delivery,room);
  };
  const at=Date.now();
  a.fleet.signal(2);
  await until(()=>calls.length===1);
  assert.equal(b.signals.length,0);
  advance(249);a.update();
  assert.equal(calls.length,1);
  step(1);
  await until(()=>b.signals.length===1);
  assert.equal(b.signals[0].signedAt,at);
  assert.equal(b.signals[0].kind,2);
  step(250);step(250);step(250);
  assert.equal(calls.length,2);
  assert.deepEqual(calls[1],calls[0]);
  assert.equal(calls[0].delivery,DELIVERY_RELIABLE);
  assert.equal(b.fleet.stats().links,0);
});
test('an already delivered copy never creates a second sound or fills the verifier',async t=>{
  const {a,b,packets,step}=await harness(t);
  const fromA=()=>packets.filter(p=>p.from===a.id&&p.bytes[0]===CONTROL&&control(p)[0]==='signal');
  a.fleet.signal(4);b.fleet.signal(3);
  await until(()=>a.fleet.stats().links===1&&b.fleet.stats().links===1);
  const first=fromA()[0].bytes;
  for(let i=0;i<16;i++)b.emit(EVENT_RAW,a.id,first);
  assert.equal(b.fleet.stats().overflow,0);
  step(250);step(250);
  assert.equal(fromA().length,2);
  assert.deepEqual(fromA()[1].bytes,first);
  assert.deepEqual([a.signals.length,b.signals.length],[1,1]);
  assert.deepEqual([a.fleet.stats().bonus,b.fleet.stats().bonus],[0,0]);
  a.fleet.signal(2);
  await until(()=>b.signals.length===2);
  assert.equal(b.signals[1].kind,2);
});
test('the retry cannot outlive a contact, chart, or original deadline',async t=>{
  const {a,b,packets,step}=await harness(t);
  const sent=()=>packets.filter(p=>p.from===a.id&&p.bytes[0]===CONTROL&&control(p)[0]==='signal').length;
  a.fleet.signal(1);
  await until(()=>b.signals.length===1);
  step(1001);
  assert.equal(sent(),1);
  a.fleet.signal(1);
  await until(()=>b.signals.length===2);
  a.emit(EVENT_PEER_DISCONNECTED,b.id);
  step(250);
  assert.equal(sent(),2);
  a.emit(EVENT_AOI_NODES,'',json([{id:b.id,x:150,z:0}]));
  step(250);
  await until(()=>{if(a.fleet.ships().length)return true;step(250);return false;});
  a.fleet.signal(1);
  await until(()=>sent()===3);
  a.fleet.nextNight(seed+1);
  step(250);
  assert.equal(sent(),3);
});

test('rank 13 stays warm without responding, earning or preserving a link', async t => {
  const { a, b, packets, advance } = await harness(t);
  a.fleet.signal(); b.fleet.signal();
  await until(() => a.fleet.stats().links && b.fleet.stats().links);
  const group = Array.from({ length: 12 }, (_, i) => ({ id: 'c' + i, x: 51 + i, z: 0 }));
  group.push({ id: b.id, x: 150, z: 0 });
  advance(250);
  a.emit(EVENT_AOI_NODES, '', json(group));
  assert.equal(a.fleet.stats().aoi, 12);
  assert.equal(a.fleet.stats().retained, 13);
  assert.equal(a.fleet.stats().links, 0);
  assert.equal(a.fleet.ships().length, 0);
  const n = packets.length;
  a.fleet.signal(4); b.fleet.signal(4);
  b.update();
  await delay(35);
  assert.equal(a.signals.length, 1);
  assert.equal(b.signals.length, 1);
  assert.ok(!packets.slice(n).some(p => p.to === b.id && p.bytes[0] === CONTROL));
  advance(250);
  a.emit(EVENT_AOI_NODES, '', json(group.slice(1)));
  assert.equal(a.fleet.contacts().length, 12);
  assert.equal(a.fleet.ships()[0]?.id, b.id);
  assert.equal(a.fleet.stats().links, 0);
  a.fleet.signal(2);
  await until(() => b.signals.length === 2);
  assert.equal(b.signals.at(-1).kind, 2);
  assert.equal(a.fleet.stats().bonus, 0);
});

test('verified horn before state survives a newer hello, delivers once and preserves its timestamp', async t => {
  const { a, b, advance } = await harness(t);
  advance(3100);
  const now = Date.now();
  const call = await signEvent(b.identity, ['signal', seed, a.id, now, 3, 150, 0]);
  const hello = await signEvent(b.identity, ['hello', seed, a.id, now+1, 0]);
  a.emit(EVENT_RAW, b.id, hello);
  a.emit(EVENT_RAW, b.id, call);
  await until(() => a.fleet.stats().held === 1);
  assert.equal(a.signals.length, 0);
  advance(750);
  a.emit(EVENT_RAW, b.id, encodeShip(b.state, seed, Date.now()));
  assert.equal(a.signals[0]?.kind, 3);
  assert.equal(a.signals[0]?.signedAt, now);
  a.emit(EVENT_RAW, b.id, call);
  advance(250);
  a.emit(EVENT_RAW, b.id, encodeShip(b.state, seed, Date.now()));
  await delay(20);
  assert.equal(a.signals.length, 1);
});

test('pending outbound and received horns expire in one second, even if the state returns', async t => {
  const { a, b, packets, advance } = await harness(t);
  advance(3100);
  const now = Date.now(), n = packets.length;
  a.fleet.signal(2);
  a.emit(EVENT_RAW, b.id, await signEvent(b.identity, ['signal', seed, a.id, now, 1, 150, 0]));
  await until(() => a.fleet.stats().held === 2);
  advance(1001);
  a.emit(EVENT_RAW, b.id, encodeShip(b.state, seed, Date.now()));
  await delay(20);
  assert.equal(a.fleet.stats().expired, 2);
  assert.equal(a.signals.length + b.signals.length, 0);
  assert.equal(packets.length, n);
  assert.equal(a.fleet.stats().links, 0);
});

test('a held outbound horn signs the original time when state resumes, and never crosses a disconnect', async t => {
  const { a, b, packets, advance } = await harness(t);
  advance(3200);
  const now = Date.now();
  a.fleet.signal(3);
  advance(460);
  a.emit(EVENT_RAW, b.id, encodeShip(b.state, seed, Date.now()));
  await until(() => packets.some(p => p.from === a.id && p.bytes[0] === CONTROL && control(p)[0] === 'signal'));
  const sent = packets.filter(p => p.from === a.id && p.bytes[0] === CONTROL && control(p)[0] === 'signal');
  assert.equal(sent.length, 1);
  assert.equal(control(sent[0])[3], now);
  advance(3200);
  a.fleet.signal();
  a.emit(EVENT_PEER_DISCONNECTED, b.id);
  a.emit(EVENT_RAW, b.id, encodeShip(b.state, seed, Date.now()+5));
  await delay(30);
  assert.equal(packets.filter(p => p.from === a.id && p.bytes[0] === CONTROL && control(p)[0] === 'signal').length, 1);
});
