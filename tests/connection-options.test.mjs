import test from 'node:test';
import assert from 'node:assert/strict';
import { iceServersFromForm, checkedIceServers, bundledRelay, inviteHint, missingCaptain } from '../web/mist/connection-options.js';
import { createShipNode } from '../web/mist/crew-node.js';

test('invite and timeout notices follow the connected relay even on a loopback page', () => {
  for (const host of ['localhost:7319','127.0.0.1:8092']) {
    assert.equal(bundledRelay(new URL('ws://'+host+'/relay'),host),true);
    for (const url of ['wss://'+host+'/relay','ws://'+host+'/other','ws://localhost:9000/relay','wss://relay.example/relay']) {
      assert.equal(bundledRelay(new URL(url),host),false);
    }
  }
  assert.equal(bundledRelay(new URL('ws://example.net/relay'),'example.net'),false);
  for (const copied of [true,false]) {
    assert.match(inviteHint(true,copied),/この PC 専用.*別のウィンドウ/);
    assert.doesNotMatch(inviteHint(false,copied),/専用/);
    assert.match(inviteHint(false,copied),/通信先は別/);
  }
  assert.match(missingCaptain(true),/付属の中継は同じ PC/);
  assert.doesNotMatch(missingCaptain(false),/付属/);
});

test('optional ICE servers preserve the no-server default and exact credentials', () => {
  assert.deepEqual(iceServersFromForm(), []);
  const list=iceServersFromForm('stun:lan.example:3478 turns:relay.example:5349?transport=tcp', 'short-user', 'short-secret');
  assert.deepEqual(list,[{urls:['stun:lan.example:3478']},{urls:['turns:relay.example:5349?transport=tcp'],username:'short-user',credential:'short-secret'}]);
  assert.deepEqual(checkedIceServers(list),list);
  const sea=Buffer.from(crypto.getRandomValues(new Uint8Array(24))).toString('base64url');
  const node=createShipNode(crypto.randomUUID(),sea,'ws://127.0.0.1:8312/relay',list);
  assert.deepEqual(node.config.iceServers,list);
  list[1].credential='changed';
  assert.equal(node.config.iceServers[1].credential,'short-secret');
});

test('invalid ICE entries fail locally without echoing credentials', () => {
  for (const uri of ['https://relay.example','turn://relay.example','turn:user:secret@relay.example',
    'stun:relay.example:65536','stun:relay.example:0','stun:relay.example/path','stun:relay.example?transport=udp',
    'turn:relay.example?transport=sctp','stun:relay.example\nhttps://other.example']) {
    assert.throws(()=>iceServersFromForm(uri,'short-user','short-secret'), e=>!e.message.includes('short-secret')&&!e.message.includes(uri));
  }
  assert.throws(()=>iceServersFromForm('turn:relay.example','',''));
  assert.throws(()=>iceServersFromForm('turns:relay.example','u',''));
  assert.throws(()=>checkedIceServers([{urls:['stun:a','stun:b']} ]));
  assert.throws(()=>iceServersFromForm(Array(9).fill('stun:a').join(' ')));
  assert.deepEqual(iceServersFromForm('stun:[::1]:3478'),[{urls:['stun:[::1]:3478']}]);
});
