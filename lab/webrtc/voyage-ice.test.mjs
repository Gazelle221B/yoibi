import { test } from 'node:test';
import assert from 'node:assert/strict';
import { installIceAudit, summarizeIce } from './voyage-ice.mjs';
const end=(loopback=true,port=1000,type='host')=>({loopback,hidden:!loopback,port,type});
const conn=(a,b,remote=end(true,2000))=>({connected:true,local:end(),remote,localKey:a,remoteKey:b,retryMs:0,rttMs:3,bytesSent:100,bytesReceived:90});
const report=connections=>({connections,ingress:{other:0,inlineCandidates:0,trickleCandidates:0,rejected:0},ledger:[]});

test('direct addresses prove all active connections and expose only aggregates',()=>{
 const r=summarizeIce([report([conn('secret-a','secret-b')])]);
 assert.equal(r.passed,true);assert.equal(r.direct,1);assert.equal(r.active,1);
 assert.equal(r.bytesReceived,90);assert.equal(r.rttP95Ms,3);
 assert.ok(!JSON.stringify(r).includes('secret'));
 assert.equal(summarizeIce([]).passed,false);
});
test('redacted prflx endpoints are proved by unique opposite pages and matching ports',()=>{
 const a=conn('a','b',end(false,2000,'prflx'));
 const b=conn('b','a',end(true,1000));b.local.port=2000;
 let r=summarizeIce([report([a]),report([b])]);
 assert.equal(r.passed,true);assert.equal(r.direct,1);assert.equal(r.paired,1);
 b.remote=end(false,null,'prflx');a.remote.port=null;
 r=summarizeIce([report([a]),report([b])]);
 assert.equal(r.passed,true);assert.equal(r.paired,2);assert.equal(r.portMissing,2);
});
test('ambiguous mirrors, same page mirrors and mismatched ports fail',()=>{
 const a=conn('a','b',end(false,2000,'prflx'));
 const b=conn('b','a',end(true,1000));b.local.port=2000;
 assert.equal(summarizeIce([report([a,b])]).passed,false);
 assert.equal(summarizeIce([report([a]),report([b]),report([b])]).passed,false);
 b.local.port=3000;
 assert.equal(summarizeIce([report([a]),report([b])]).passed,false);
});
test('unknown candidate, missing key, disconnected and non-loopback routes fail',()=>{
 const a=conn('a','b',end(false,null,'prflx'));
 const b=conn('b','a');b.local.port=2000;
 for(const change of [x=>x.remote.type='host',x=>x.localKey=null,x=>x.connected=false,x=>{x.remote.hidden=false;}]){
  const copy=structuredClone(a);change(copy);
  assert.equal(summarizeIce([report([copy]),report([b])]).passed,false);
 }
 const bad=report([b]);bad.ingress.other=1;
 assert.equal(summarizeIce([bad]).passed,false);
});
test('candidate results are allowlisted and retry timing remains anonymous',()=>{
 const c=conn('a','b');c.retryMs=5000;
 const r=report([c]);r.ledger=[{candidates:[{result:'ok'},{result:'secret-error-credential'}]}];
 const summary=summarizeIce([r]);
 assert.deepEqual(summary.candidateResults,{ok:1,Error:1});
 assert.equal(summary.retryMaxMs,5000);assert.equal(summary.retryP95Ms,5000);
 assert.ok(!JSON.stringify(summary).includes('credential'));
});

test('wrapper preserves candidate order and native state, confines SDP and tracks outcomes',async()=>{
 const original=globalThis.RTCPeerConnection;
 const calls=[];
 class Native {
  constructor(options){this.options=options;this.listeners={};this.connectionState='connected';this.signalingState='stable';}
  addEventListener(k,f){this.listeners[k]=f;}
  createDataChannel(name){return {name};}
  setRemoteDescription(d){calls.push(['sdp',d]);return Promise.resolve();}
  addIceCandidate(c){calls.push(['ice',c]);return c?.candidate?.includes('9999')?Promise.reject(Object.assign(Error(),{name:'OperationError'})):Promise.resolve();}
  getStats(){return Promise.resolve(new Map([['t',{type:'transport',selectedCandidatePairId:'p'}],['p',{localCandidateId:'l',remoteCandidateId:'r',bytesSent:3}],['l',{address:'127.0.0.1',port:1000,candidateType:'host'}],['r',{address:'127.0.0.1',port:2000,candidateType:'host'}]]));}
  close(){this.connectionState='closed';}
 }
 globalThis.RTCPeerConnection=Native;
 const channels=[];const audit=installIceAudit(c=>channels.push(c));
 try{
  assert.throws(()=>new globalThis.RTCPeerConnection({iceServers:[{urls:'stun:example.invalid'}]}),/forbidden/);
  const pc=new globalThis.RTCPeerConnection({iceServers:[]});
  pc.createDataChannel('test');pc.listeners.datachannel({channel:{name:'incoming'}});
  const candidate='candidate:42 1 udp 123456 192.0.2.5 33004 typ host';
  await pc.setRemoteDescription({type:'offer',sdp:'v=0\r\na='+candidate+'\r\na=candidate:6 1 udp 1 test.local 1111 typ host\r\n'});
  await pc.addIceCandidate({candidate,sdpMid:'0'});
  await pc.addIceCandidate({candidate:candidate.replace('192.0.2.5','test.local')});
  await assert.rejects(pc.addIceCandidate({candidate:candidate.replace('33004','9999')}),{name:'OperationError'});
  await pc.addIceCandidate(null);
  assert.equal(pc.signalingState,'stable');assert.equal(channels.length,2);
  assert.equal(calls.length,4);assert.ok(calls[0][1].sdp.includes('127.0.0.1'));assert.ok(!calls[0][1].sdp.includes('test.local'));
  assert.equal(calls[1][1].candidate.split(' ')[4],'127.0.0.1');
  const r=await audit.report();
  assert.deepEqual(r.ledger[0].candidates.map(c=>c.result),['ok','filtered','OperationError','ok']);
  assert.equal(r.ingress.inlineCandidates,1);assert.equal(r.ingress.trickleCandidates,2);
  assert.equal(r.connections.length,1);assert.equal(r.connections[0].local.loopback,true);
  // The forbidden configuration is part of the failure record.
  assert.equal(summarizeIce([r]).passed,false);
  assert.ok(!JSON.stringify(r).includes('192.0.2.5'));
 }finally{audit.close();globalThis.RTCPeerConnection=original;}
});

test('native retries observe a late candidate and hash current descriptions',async()=>{
 const original=globalThis.RTCPeerConnection;
 let samples=0;
 class Native {
  constructor(){this.connectionState='connected';this.signalingState='stable';this.currentLocalDescription={sdp:'v=0\r\na=fingerprint:sha-256 AA:BB\r\na=ice-ufrag:private-local\r\n'};this.currentRemoteDescription={sdp:'v=0\r\na=fingerprint:sha-256 CC:DD\r\na=ice-ufrag:private-remote\r\n'};}
  addEventListener(){}
  close(){this.connectionState='closed';}
  getStats(){samples++;return Promise.resolve(new Map([['t',{type:'transport',selectedCandidatePairId:'p'}],['p',{localCandidateId:'l',remoteCandidateId:'r'}],['l',{address:'127.0.0.1',port:1000,candidateType:'host'}],['r',samples===1?{candidateType:'prflx',port:2000}:{address:'127.0.0.1',port:2000,candidateType:'host'}]]));}
 }
 globalThis.RTCPeerConnection=Native;
 const audit=installIceAudit();
 try {
  new globalThis.RTCPeerConnection({iceServers:[]});
  const r=await audit.report();
  assert.equal(samples,2);assert.equal(r.connections[0].retries,1);
  assert.equal(r.connections[0].localKey.length,64);assert.notEqual(r.connections[0].localKey,r.connections[0].remoteKey);
  assert.ok(!JSON.stringify(r).includes('private-'));
  assert.equal(summarizeIce([r]).passed,true);
 }finally{audit.close();globalThis.RTCPeerConnection=original;}
});

test('observed non-loopback destination closes the native connection immediately',async()=>{
 const original=globalThis.RTCPeerConnection;
 let closed=false;
 class Native {
  constructor(){this.connectionState='connected';}
  addEventListener(){}
  close(){closed=true;this.connectionState='closed';}
  getStats(){return Promise.resolve(new Map([['t',{type:'transport',selectedCandidatePairId:'p'}],['p',{localCandidateId:'l',remoteCandidateId:'r'}],['l',{address:'127.0.0.1',candidateType:'host'}],['r',{address:'192.0.2.5',candidateType:'host'}]]));}
 }
 globalThis.RTCPeerConnection=Native;
 const audit=installIceAudit();
 try{
  new globalThis.RTCPeerConnection({iceServers:[]});
  const report=await audit.report();assert.equal(closed,true);
  const summary=summarizeIce([report]);assert.equal(summary.other,1);assert.equal(summary.passed,false);
  assert.ok(!JSON.stringify(report).includes('192.0.2.5'));
 }finally{audit.close();globalThis.RTCPeerConnection=original;}
});
test('unavailable ICE endpoints get exactly one anonymous reason each',()=>{
  const closed={...conn('a','b'),connected:false};
  const local={...conn('a','b'),local:end(false)};
  const remote=conn('a','b',end(false));
  const mirror=conn('x','y',end(false,4,'prflx'));
  const a=conn('g','h',end(false,5,'prflx')),b=conn('h','g');
  const summary=summarizeIce([report([closed,local,remote,mirror,a]),report([b])]);
  assert.deepEqual(summary.unavailable,{closed:1,local:1,remote:1,mirror:1,ports:1});
  assert.equal(summary.direct,1);
  assert.equal(summary.missing,5);
  assert.equal(summary.passed,false);
});
