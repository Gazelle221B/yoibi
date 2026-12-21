import test from 'node:test';
import assert from 'node:assert/strict';
import { createHarbourRelay } from '../web/mist/harbour-relay.js';
import { createRelayCore } from '../tools/relay-core.mjs';

const filter = room => ({kinds:[25049], '#d':[room]});
const event = (room, extra = {}) => ({kind:25049,id:'a'.repeat(64),pubkey:'b'.repeat(64),
  sig:'c'.repeat(128), created_at:100,content:'opaque envelope',tags:[['d',room]],...extra});
function inbox(port) {
  const queued=[], waiting=[];
  port.onmessage = e => {
    const data = typeof e.data === 'string' ? JSON.parse(e.data) : e.data;
    if (waiting.length) waiting.shift()(data); else queued.push(data);
  };
  return () => queued.length ? Promise.resolve(queued.shift()) : new Promise(resolve=>waiting.push(resolve));
}
function fixture(t) {
  const hub=createHarbourRelay(), controller=hub.openPort();
  t.after(()=>{controller.close();hub.close();});
  return {hub, controller, async socket() {
    const c=new MessageChannel(), next=inbox(c.port1);
    t.after(()=>c.port1.close());
    controller.postMessage({op:'connect'},[c.port2]);
    assert.deepEqual(await next(),{op:'open'});
    return {port:c.port1,next,send:frame=>c.port1.postMessage(JSON.stringify(frame))};
  }};
}

// Each vector is executed through the same core used by the Node relay and
// through MessagePort delivery, so different adapters must produce equal replies.
for (const [name,frames,expected] of [
  ['live keepalive with zero history',[
    ['REQ','room',filter('sea')],['REQ','ping',{...filter('sea'),limit:0}],
    ['CLOSE','ping'],['EVENT',event('sea')]],
    [['EOSE','room'],['EOSE','ping'],['OK','a'.repeat(64),true,''],['EVENT','room',event('sea')]]],
  ['malformed JSON', ['bad json'], [{op:'close',code:1007}]],
  ['unscoped discovery', [['REQ','x',{kinds:[25049]}]], [{op:'close',code:1008}]],
  ['signal without recipient', [['REQ','x',{kinds:[25050],'#d':['sea']}]], [{op:'close',code:1008}]],
  ['unsupported event', [['EVENT',event('sea',{kind:1})]], [{op:'close',code:1008}]],
]) {
  test(name, {timeout:3000}, async t=>{
    const seen=[], client={};
    const core=createRelayCore({send:(_,m)=>{seen.push(m);return true;},force:(_,code)=>seen.push({op:'close',code})});
    core.add(client);
    for(const f of frames) core.receive(client,typeof f==='string'?f:JSON.stringify(f));
    assert.deepEqual(seen,expected);
    const s=await fixture(t).socket();
    for(const f of frames) s.port.postMessage(typeof f==='string'?f:JSON.stringify(f));
    const received=[];
    for(const _ of expected) received.push(await s.next());
    assert.deepEqual(received,expected);
  });
}

test('private sockets route by room and recipient and retain no history', {timeout:3000}, async t=>{
  const h=fixture(t), a=await h.socket(), b=await h.socket();
  a.send(['EVENT',event('sea')]);await a.next();
  b.send(['REQ','sea',filter('sea')]);
  b.send(['REQ','signal',{kinds:[25050],'#d':['sea'],'#p':['me']}]);
  assert.deepEqual(await b.next(),['EOSE','sea']);
  assert.deepEqual(await b.next(),['EOSE','signal']);
  a.send(['EVENT',event('elsewhere')]);await a.next();
  a.send(['EVENT',event('sea',{kind:25050,tags:[['d','sea'],['p','other']]})]);await a.next();
  const direct=event('sea',{kind:25050,tags:[['d','sea'],['p','me']]});
  a.send(['EVENT',direct]);await a.next();
  b.send(['REQ','fence',filter('elsewhere')]);
  assert.deepEqual(await b.next(),['EVENT','signal',direct]);
  assert.deepEqual(await b.next(),['EOSE','fence']);
  b.send(['CLOSE','signal']);
  a.send(['EVENT',event('sea')]);await a.next();
  assert.deepEqual(await b.next(),['EVENT','sea',event('sea')]);
});

test('hub enforces byte, rate and subscription limits', {timeout:3000}, async t=>{
  const h=fixture(t);
  const oversize=await h.socket();oversize.port.postMessage('x'.repeat(65537));
  assert.deepEqual(await oversize.next(),{op:'close',code:1009});
  const utf8=await h.socket();utf8.port.postMessage('灯'.repeat(22000));
  assert.deepEqual(await utf8.next(),{op:'close',code:1009});
  const binary=await h.socket();binary.port.postMessage(new Uint8Array([1]));
  assert.deepEqual(await binary.next(),{op:'close',code:1009});
  const subs=await h.socket();
  for(let i=0;i<16;i++){subs.send(['REQ','s'+i,filter('sea')]);await subs.next();}
  subs.send(['REQ','overflow',filter('sea')]);
  assert.deepEqual(await subs.next(),{op:'close',code:1008});
  const rate=await h.socket();
  for(let i=0;i<513;i++)rate.send(['CLOSE','x']);
  assert.deepEqual(await rate.next(),{op:'close',code:1008});
});

test('controller close and hub disposal end every socket', {timeout:3000}, async t=>{
  const h=fixture(t), a=await h.socket(), b=await h.socket();
  h.controller.postMessage({op:'close'});
  assert.deepEqual(await a.next(),{op:'close',code:1000});
  assert.deepEqual(await b.next(),{op:'close',code:1000});
  const controller=h.hub.openPort(), c=new MessageChannel(), next=inbox(c.port1);
  t.after(()=>{controller.close();c.port1.close();});
  controller.postMessage({op:'connect'},[c.port2]);await next();
  h.hub.close();h.hub.close();
  assert.deepEqual(await next(),{op:'close',code:1000});
  assert.throws(()=>h.hub.openPort(),/closed/);
});

test('controller and socket counts are bounded', {timeout:3000}, async t=>{
  const h=fixture(t);
  const controllers=Array.from({length:15},()=>h.hub.openPort());
  t.after(()=>controllers.forEach(p=>p.close()));
  assert.throws(()=>h.hub.openPort(),/limit/);
  for(let i=0;i<16;i++)await h.socket();
  const c=new MessageChannel(), next=inbox(c.port1);t.after(()=>c.port1.close());
  h.controller.postMessage({op:'connect'},[c.port2]);
  assert.deepEqual(await next(),{op:'close',code:1008});
});
