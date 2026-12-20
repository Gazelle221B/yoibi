import test from 'node:test';
import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { once } from 'node:events';
import { WebSocket } from 'ws';
import { attachRelay } from '../tools/relay.mjs';

async function fixture(t, options) {
  const server = createServer();
  const relay = attachRelay(server, options);
  server.listen(0, '127.0.0.1');
  await once(server, 'listening');
  const origin = `http://127.0.0.1:${server.address().port}`;
  t.after(async () => {
    relay.close();
    await new Promise(resolve => server.close(resolve));
  });
  const ws = new WebSocket(origin.replace('http:', 'ws:') + '/relay', { origin });
  await once(ws, 'open');
  async function exchange(frame) {
    const response = once(ws, 'message');
    ws.send(JSON.stringify(frame));
    return JSON.parse((await response)[0].toString());
  }
  return { ws, exchange, relay, origin };
}

const discovery = room => ({ kinds: [25049], '#d': [room] });
const event = room => ({
  kind: 25049, id: 'a'.repeat(64), pubkey: 'b'.repeat(64), sig: 'c'.repeat(128),
  created_at: Math.floor(Date.now() / 1000), content: '', tags: [['d', room]],
});

test('MistLib room-scoped limit-zero keepalive preserves the live subscription', { timeout: 5000 }, async t => {
  const { ws, exchange } = await fixture(t);
  assert.deepEqual(await exchange(['REQ', 'discovery', discovery('our-room')]), ['EOSE', 'discovery']);
  for (let n = 0; n < 3; n++) {
    // Exact probe shape from mistlib-wasm signaling/nostr/keepalive.rs.
    assert.deepEqual(await exchange(['REQ', 'mistlib-keepalive', { ...discovery('our-room'), limit: 0 }]),
      ['EOSE', 'mistlib-keepalive']);
    ws.send(JSON.stringify(['CLOSE', 'mistlib-keepalive']));
  }
  const messages = [];
  ws.on('message', data => messages.push(JSON.parse(data.toString())));
  const ours = event('our-room');
  await exchange(['EVENT', ours]);
  // A following EOSE fences delivery of the earlier event on this socket.
  await exchange(['REQ', 'fence', discovery('different-room')]);
  assert.deepEqual(messages.filter(m => m[0] === 'EVENT'), [['EVENT', 'discovery', ours]]);
  assert.equal(ws.readyState, WebSocket.OPEN);
});

for (const [name, filter] of [
  ['unscoped probe', { kinds: [25049], limit: 0 }],
  ['negative history limit', { ...discovery('our-room'), limit: -1 }],
  ['fractional history limit', { ...discovery('our-room'), limit: 0.5 }],
  ['string history limit', { ...discovery('our-room'), limit: '0' }],
  ['signal probe without recipient', { kinds: [25050], '#d': ['our-room'], limit: 0 }],
]) {
  test(`keepalive support still rejects ${name}`, { timeout: 5000 }, async t => {
    const { ws } = await fixture(t);
    const closed = once(ws, 'close');
    ws.send(JSON.stringify(['REQ', 'mistlib-keepalive', filter]));
    assert.equal((await closed)[0], 1008);
  });
}


test('relay counters are opt-in and expose only bounded anonymous aggregates', async t => {
  const plain = await fixture(t);
  assert.equal(plain.relay.metrics(), undefined);
  const { exchange, relay } = await fixture(t, { measure:true });
  await exchange(['REQ', 'sea', discovery('shared-sea')]);
  await exchange(['REQ', 'crew', discovery('private-cabin')]);
  // Each exchange consumes the OK first; the next EOSE fences delivery.
  await exchange(['EVENT', event('shared-sea')]);
  await exchange(['REQ', 'fence', discovery('unused')]);
  await exchange(['EVENT', event('shared-sea')]);
  await exchange(['REQ', 'fence', discovery('unused')]);
  await exchange(['EVENT', event('private-cabin')]);
  await exchange(['REQ', 'fence', discovery('unused')]);
  const ambiguous = event('shared-sea');
  ambiguous.tags.push(['d', 'private-cabin']);
  await exchange(['EVENT', ambiguous]);
  await exchange(['REQ', 'fence', discovery('unused')]);
  const m=relay.metrics();
  assert.deepEqual([m.accepted,m.denied,m.forced,m.events,m.deliveries,m.scopes], [1,0,0,4,5,2]);
  assert.deepEqual(m.dominant,{events:2,deliveries:2,discovery:2,signaling:0});
  assert.deepEqual(m.other,{events:1,deliveries:1});
  assert.deepEqual(m.unclassified,{events:1,deliveries:2});
  assert.equal(m.dominantSharePct,50);
  assert.equal(m.otherSharePct,25);
  assert.equal(m.unclassifiedSharePct,25);
  assert.ok(!JSON.stringify(m).includes('shared-sea'));
  assert.ok(!JSON.stringify(m).includes('private-cabin'));
  m.dominant.events=100;
  m.unclassified.events=100;
  assert.equal(relay.metrics().dominant.events,2);
  assert.equal(relay.metrics().unclassified.events,1);
});

test('measurement counts invalid upgrade and policy closures', async t => {
  const { ws, origin, relay } = await fixture(t, {measure:true});
  const bad=new WebSocket(origin.replace('http:','ws:')+'/relay', {origin:'https://invalid.example'});
  await new Promise(resolve=>bad.once('error',resolve));
  const closed=once(ws,'close');
  ws.send('not json');
  assert.equal((await closed)[0],1007);
  assert.deepEqual([relay.metrics().accepted,relay.metrics().denied,relay.metrics().forced],[1,1,1]);
});

test('scope table caps retained identities and counts overflow as unclassified', async t => {
  const { exchange, relay } = await fixture(t, {measure:true});
  for(let i=0;i<260;i++) await exchange(['EVENT',event('scope-'+i)]);
  const m=relay.metrics();
  assert.equal(m.scopeLimit,256);
  assert.equal(m.scopes,256);
  assert.equal(m.events,260);
  assert.equal(m.unclassified.events,4);
  assert.equal(m.deliveries,0);
  assert.equal(m.dominantDeliverySharePct,null);
});


test('discovery and recipient signaling share the same anonymous scope', async t => {
  const { exchange,relay }=await fixture(t,{measure:true});
  await exchange(['EVENT',event('same-scope')]);
  const signal={...event('same-scope'),kind:25050,tags:[['d','same-scope'],['p','receiver']]};
  await exchange(['EVENT',signal]);
  assert.equal(relay.metrics().scopes,1);
  assert.deepEqual(relay.metrics().dominant,{events:2,deliveries:0,discovery:1,signaling:1});
  assert.equal(relay.metrics().dominantSharePct,100);
});
