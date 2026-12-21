import test from 'node:test';
import assert from 'node:assert/strict';
import { setTimeout as delay } from 'node:timers/promises';

let serial=0;
async function fixture(t) {
  const native=globalThis.WebSocket;
  const calls=[];
  class Native {
    constructor(...args) { this.args=args; calls.push(args); }
  }
  globalThis.WebSocket=Native;
  const api=await import('../web/mist/harbour-socket.js?test='+serial++);
  globalThis.WebSocket=native;
  const controller=new MessageChannel(), sockets=[];
  controller.port1.onmessage=e=>{
    assert.equal(e.data.op,'connect');
    const port=e.ports[0];
    sockets.push(port);
    port.postMessage({op:'open'});
  };
  const dispose=api.bindHarbour(controller.port2);
  t.after(()=>{dispose();controller.port1.close();for(const p of sockets)p.close();});
  const connect=async()=>{
    const socket=new api.WebSocket(api.HARBOUR_URL);
    await new Promise(resolve=>socket.onopen=resolve);
    return socket;
  };
  return {...api,controller,sockets,dispose,calls,Native,connect};
}

function event(target,name) { return new Promise(resolve=>target.addEventListener(name,resolve,{once:true})); }

test('private sockets open asynchronously and exchange text through real ports',async t=>{
  const a=await fixture(t);
  const s=new a.WebSocket(a.HARBOUR_URL);
  assert.equal(s.readyState,s.CONNECTING);
  assert.throws(()=>s.send('early'),{name:'InvalidStateError'});
  const opened=event(s,'open');
  let sameThis=false;s.onopen=function(){sameThis=this===s;};
  await opened;
  assert.ok(sameThis);assert.equal(s.readyState,a.WebSocket.OPEN);
  assert.equal(s.url,a.HARBOUR_URL);
  s.binaryType='arraybuffer';
  const received=event(a.sockets[0],'message');s.send('["REQ","live"]');
  assert.equal((await received).data,'["REQ","live"]');
  const message=event(s,'message');a.sockets[0].postMessage('["EOSE","live"]');
  assert.equal((await message).data,'["EOSE","live"]');
  assert.equal(a.calls.length,0);
});

test('native URLs preserve their constructor and arguments, reserved host never escapes',async t=>{
  const a=await fixture(t);
  const s=new a.WebSocket('wss://example.test/socket',['one']);
  assert.ok(s instanceof a.Native);
  assert.deepEqual(a.calls,[['wss://example.test/socket',['one']]]);
  for(const url of ['wss://harbour.invalid/yoibi','ws://harbour.invalid/other','ws://harbour.invalid/yoibi?query']) {
    assert.throws(()=>new a.WebSocket(url),TypeError);
  }
  assert.equal(a.calls.length,1);
  assert.equal(globalThis.WebSocket===a.WebSocket,false);
});

test('cleanup closes every socket and old cleanup cannot erase a new binding',async t=>{
  const a=await fixture(t);
  const s=await a.connect(), closed=event(s,'close');
  const next=new MessageChannel();t.after(()=>{next.port1.close();next.port2.close();});
  next.port1.onmessage=e=>{const p=e.ports[0];t.after(()=>p.close());p.postMessage({op:'open'});};
  const dispose=a.bindHarbour(next.port2);
  await closed;assert.equal(s.readyState,s.CLOSED);
  a.dispose();
  const fresh=new a.WebSocket(a.HARBOUR_URL);await event(fresh,'open');
  const final=event(fresh,'close');dispose();dispose();await final;
  assert.throws(()=>new a.WebSocket(a.HARBOUR_URL),TypeError);
});

test('local close is delivered once and pending open cannot reopen a socket',async t=>{
  const a=await fixture(t);
  const s=new a.WebSocket(a.HARBOUR_URL);let opens=0,closes=0;
  s.onopen=()=>opens++;s.onclose=()=>closes++;
  const closed=event(s,'close');s.close(3001,'done');s.close();
  assert.equal(s.readyState,s.CLOSING);
  const e=await closed;assert.equal(e.code,3001);assert.equal(e.reason,'done');
  await delay(20);assert.equal(opens,0);assert.equal(closes,1);
});

test('remote policy close preserves code and disables sends',async t=>{
  const a=await fixture(t),s=await a.connect();
  const done=event(s,'close');a.sockets[0].postMessage({op:'close',code:1008});
  const e=await done;assert.equal(e.code,1008);assert.equal(e.wasClean,false);
  assert.doesNotThrow(()=>s.send('ignored'));
});

test('binary and excessive text fail closed with error before close',async t=>{
  const a=await fixture(t);
  for(const [data,code]of [[new Uint8Array([1]),1003],['あ'.repeat(22000),1009]]) {
    const s=await a.connect(),order=[];s.onerror=()=>order.push('error');s.onclose=()=>order.push('close');
    const done=event(s,'close');s.send(data);assert.equal((await done).code,code);
    assert.deepEqual(order,['error','close']);
  }
});

test('close validates code and UTF-8 reason length',async t=>{
  const a=await fixture(t),s=await a.connect();
  for(const code of [1006,2000,5000,NaN,3000.5])assert.throws(()=>s.close(code),{name:'InvalidAccessError'});
  assert.throws(()=>s.close(1000,'あ'.repeat(42)),{name:'SyntaxError'});
  assert.equal(s.readyState,s.OPEN);
});

test('a companion never dials out, including after its binding is disposed',async t=>{
  const a=await fixture(t);
  const p=new MessageChannel();t.after(()=>p.port1.close());
  const stop=a.bindHarbour(p.port2,{companion:true});
  assert.throws(()=>new a.WebSocket('wss://example.test'),TypeError);
  stop();
  assert.throws(()=>new a.WebSocket('ws://127.0.0.1:1234/relay'),TypeError);
  assert.equal(a.calls.length,0);
});

test('a burst over the per-second message limit closes the private socket',async t=>{
  const a=await fixture(t),s=await a.connect();
  const done=event(s,'close');
  for(let n=0;n<513;n++)s.send('[]');
  assert.equal((await done).code,1009);
});

test('simultaneous socket allocation is bounded before the handshake',async t=>{
  const a=await fixture(t),sockets=[];
  for(let n=0;n<128;n++)sockets.push(new a.WebSocket(a.HARBOUR_URL));
  assert.throws(()=>new a.WebSocket(a.HARBOUR_URL),TypeError);
  // A closing socket immediately releases its place, even before its event.
  sockets[0].close();
  const replacement=new a.WebSocket(a.HARBOUR_URL);
  await event(replacement,'open');
  a.dispose();
});

test('malformed server frames fail closed',async t=>{
  const a=await fixture(t),s=await a.connect();
  const done=event(s,'close');a.sockets[0].postMessage({op:'invented'});
  assert.equal((await done).code,1008);
});
