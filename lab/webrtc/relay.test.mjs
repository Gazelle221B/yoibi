import test from 'node:test';
import assert from 'node:assert/strict';
import { once } from 'node:events';
import { createServer } from 'node:http';
import WebSocket from 'ws';
import { attachRelay } from '../../tools/relay.mjs';

async function fixture(t, path = '/relay') {
  const server = createServer();
  const relay = attachRelay(server, { path });
  server.listen(0, '127.0.0.1');
  await once(server, 'listening');
  const host = '127.0.0.1:' + server.address().port;
  const origin = 'http://' + host;
  const open = (url = path, options = {}) => new WebSocket('ws://' + host + url, { origin, ...options });
  t.after(async () => {
    relay.close();
    await new Promise(resolve => server.close(resolve));
  });
  return { relay, server, open };
}

const send = (socket, ...fields) => socket.send(JSON.stringify(fields));
const next = async socket => JSON.parse((await once(socket, 'message'))[0].toString());
const filter = { kinds: [25050], '#d': ['room'], '#p': ['recipient', 'all'], since: 42 };
const event = { kind: 25050, id: 'a'.repeat(64), pubkey: 'b'.repeat(64), sig: 'c'.repeat(128),
  created_at: 42, tags: [['d', 'room'], ['p', 'recipient']], content: 'test fixture' };

test('only exact path, loopback Host and matching browser Origin may upgrade', async t => {
  const { open } = await fixture(t);
  for (const socket of [open('/'), open('/relay?x'), open('/relay', { origin: undefined }),
    open('/relay', { origin: 'http://invalid.example' }), open('/relay', { headers: { Host: 'invalid.example' } })]) {
    await once(socket, 'error');
  }
});

test('ephemeral matching, CLOSE, EOSE and idempotent detach', async t => {
  const { relay, server, open } = await fixture(t, '/other');
  const a = open(), b = open();
  await Promise.all([once(a, 'open'), once(b, 'open')]);
  const publish = async e => {
    send(a, 'EVENT', e);
    assert.deepEqual(await next(a), ['OK', e.id, true, '']);
  };
  const seen = [];
  b.on('message', data => seen.push(JSON.parse(data.toString())));
  await publish(event);
  send(b, 'REQ', 'sub', filter);
  assert.deepEqual(await next(b), ['EOSE', 'sub']);
  await publish({ ...event, created_at: 41 });
  await publish({ ...event, tags: [['d', 'room'], ['p', 'other']] });
  await publish({ ...event, tags: [['d', 'else'], ['p', 'recipient']] });
  const received = next(b);
  await publish(event);
  assert.deepEqual(await received, ['EVENT', 'sub', event]);
  send(b, 'CLOSE', 'sub');
  send(b, 'REQ', 'discovery', { kinds: [25049], '#d': ['room'] });
  await next(b);
  await publish(event);
  send(b, 'REQ', 'barrier', filter);
  await next(b);
  assert.deepEqual(seen.map(m => m[0]), ['EOSE', 'EVENT', 'EOSE', 'EOSE']);
  const closed = once(a, 'close');
  relay.close();
  relay.close();
  await closed;
  assert.equal(server.listenerCount('upgrade'), 0);
  assert.ok(server.listening);
});

test('reject unrelated kinds, wildcard subscriptions, binary frames and excessive subscriptions', async t => {
  const { open } = await fixture(t);
  for (const bad of [s => send(s, 'EVENT', { ...event, kind: 1 }), s => send(s, 'REQ', 'id', {}),
    s => s.send(Buffer.alloc(3)), s => s.send('x'.repeat(65537)),
    s => { for (let i = 0; i <= 16; i++) send(s, 'REQ', String(i), filter); }]) {
    const s = open();
    await once(s, 'open');
    const closed = once(s, 'close');
    bad(s);
    await closed;
  }
});
