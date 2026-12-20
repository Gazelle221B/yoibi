import {test} from 'node:test';
import assert from 'node:assert/strict';
import {summarizeVoyage} from './voyage-metrics.mjs';

function pair(distance=480) {
  return ['a','b'].map((id,i)=>({
    id,sent:Array.from({length:4},(_,j)=>[j*250,i*distance,0]),
    samples:Array.from({length:10},(_,j)=>[j*100,[[i?'a':'b',j*100%250]]]),
    signals:[500],heard:[[550,i?'a':'b',500]],firstSeenMs:20+i*10,
  }));
}
test('inclusive boundary, actual samples and initial hello timing',()=>{
  const s=summarizeVoyage(pair(),0,1000);
  assert.equal(s.passed,true);
  assert.equal(s.activeNodes,2);
  assert.equal(s.meanHz,4);
  assert.deepEqual(s.mutual,{expected:20,delivered:20,recallPct:100,ageP95Ms:200});
  assert.deepEqual(s.all,s.mutual);
  assert.deepEqual(s.oneWay,s.mutual);
  assert.equal(s.sampleCount,20);
  assert.equal(s.minSamples,10);
  assert.deepEqual(s.hello,{observed:2,missing:0,p95Ms:30});
  assert.deepEqual(s.signals,{expected:2,delivered:2,recallPct:100});
  const out=summarizeVoyage(pair(480.001),0,1000);
  assert.equal(out.mutual.expected,0);
  assert.equal(out.passed,false);
});
test('missing ship observations are infinite age and remain in the denominator',()=>{
  const rows=pair();
  rows[0].samples.forEach(s=>s[1]=[]);
  const s=summarizeVoyage(rows,0,1000);
  assert.equal(s.mutual.recallPct,50);
  assert.equal(s.mutual.ageP95Ms,null);
  assert.equal(s.activeNodes,1);
  assert.equal(s.passed,false);
  rows[0].samples=[];
  const missing=summarizeVoyage(rows,0,1000);
  assert.equal(missing.missingSampleNodes,1);
  assert.equal(missing.minSamples,0);
  assert.equal(missing.passed,false);
});
test('sample interval and latest sent positions exclude future observations',()=>{
  const rows=pair(300);
  rows[1].sent.push([500,900,0]);
  for(const row of rows)row.samples.push([-1,[]],[1000,[]]);
  const s=summarizeVoyage(rows,0,1000);
  // The sender returns at 750 ms. Count samples 0..400 and 800..900.
  assert.equal(s.mutual.expected,14);
  assert.equal(s.sampleCount,20);
  assert.equal(s.signals.expected,0);
});
test('all peers, sender selection and mutual selection have independent denominators',()=>{
  const rows=Array.from({length:14},(_,i)=>({
    id:'ship-'+String(i).padStart(2,'0'),sent:[[0,0,0]],signals:[],heard:[],
    samples:[[0,Array.from({length:14},(_,j)=>j===i?null:['ship-'+String(j).padStart(2,'0'),0]).filter(Boolean)]],
    firstSeenMs:null,
  }));
  const s=summarizeVoyage(rows,0,1000);
  assert.equal(s.all.expected,182);
  assert.equal(s.oneWay.expected,168);
  assert.equal(s.mutual.expected,156);
  assert.equal(s.activeNodes,13);
  assert.equal(s.hello.p95Ms,null);
  assert.equal(s.passed,false);
});
test('signals use source timestamps, a 50 ms tolerance and one second receive grace',()=>{
  const rows=pair();
  rows[0].signals.push(500,1000,-1);
  rows[0].heard=[[2000,'b',550],[550,'b',500]]; // Only second is in the receive grace.
  rows[1].heard=[[1500,'a',550],[1500,'a',550]];
  assert.equal(summarizeVoyage(rows,0,1000).signals.delivered,2);
  rows[1].heard=[[1500,'a',551]];
  assert.equal(summarizeVoyage(rows,0,1000).signals.delivered,1);
  rows[0].heard=[[2001,'b',500],[499,'b',500]];
  assert.equal(summarizeVoyage(rows,0,1000).signals.delivered,0);
});
test('stale, duplicate or invalid observations cannot accidentally pass',()=>{
  const rows=pair();
  rows[0].samples.forEach(s=>s[1][0][1]=501);
  assert.equal(summarizeVoyage(rows,0,1000).passed,false);
  rows[0].samples[0][1].push(['b',0],['a',0],['unknown',0]);
  const s=summarizeVoyage(rows,0,1000);
  assert.equal(s.invalid,3);
  assert.equal(s.mutual.delivered,20);
  assert.equal(s.passed,false);
});
test('empty input fails, invalid time and duplicate identities are rejected',()=>{
  const s=summarizeVoyage([],0,1000);
  assert.equal(s.passed,false);assert.equal(s.activeNodes,0);
  assert.equal(s.meanHz,null);assert.equal(s.minSamples,0);
  assert.throws(()=>summarizeVoyage(pair(),100,100),/interval/);
  const rows=pair();rows[1].id='a';
  assert.throws(()=>summarizeVoyage(rows,0,1000),/identities/);
});
test('returned aggregates contain no peer identities or private fields',()=>{
  const rows=pair();
  rows[0].secret='never publish';rows[0].id='private-identity';
  const s=JSON.stringify(summarizeVoyage(rows,0,1000));
  assert.equal(s.includes('private-identity'),false);
  assert.equal(s.includes('never publish'),false);
});
test('each missing observation has one primary cause and a sender-side cross check',()=>{
  const rows=pair(280);
  rows[0].samples=rows[0].samples.map(([t],i)=>{
    const selected = i===2||i===3?[]:[['b',i>=6]];
    const trace={links:i<2?[]:['b'],previous:i===0?[]:['b'],nearby:i===2?[]:['b'],
      late:i===5?['b']:[],raw:i===6?['b']:[]};
    return [t,[],selected,trace];
  });
  rows[1].samples=rows[1].samples.map(([t,seen],i)=>[t,seen,i===7?[]:[['a',i===9]]]);
  const s=summarizeVoyage(rows,0,1000);
  assert.deepEqual(s.paths,{pending:1,disconnected:1,outside:1,rank:1,lease:1,expiredHello:1,position:3,rejected:1,unknown:0});
  assert.equal(s.expectedDirect,8);
  assert.equal(s.missingOnIndirectPct,30);
  assert.deepEqual(s.reverse,{unobserved:0,notSelected:1,unverified:1,verified:1});
  assert.equal(Object.values(s.paths).reduce((a,b)=>a+b),s.mutual.expected-s.mutual.delivered);
});
test('an SDK send or a raw signal alone never counts as a verified horn',()=>{
  const rows=pair();
  rows[1].heard=[];
  const missing=()=>{
    const s=summarizeVoyage(rows,0,1000);
    assert.equal(s.signals.delivered,1);
    assert.equal(Object.values(s.missingCalls).reduce((a,b)=>a+b),1);
    return Object.keys(s.missingCalls).find(k=>s.missingCalls[k]===1);
  };
  assert.equal(missing(),'unobserved');
  rows[0].callsOut=[[510,'b',100,true]];
  rows[1].callsIn=[];
  assert.equal(missing(),'notSubmitted');
  rows[0].callsOut.push([502,'b',500,false]);
  assert.equal(missing(),'noRawIndirect');
  rows[0].callsOut.push([700,'b',500,true]);
  assert.equal(missing(),'noRawDirect');
  rows[1].callsIn=[[1510,'a',500]];
  assert.equal(missing(),'late');
  rows[1].callsIn.push([605,'a',500]);
  assert.equal(missing(),'unconfirmed');
  rows[1].rejected=[['other',500,'expired'],['a',500,'rank']];
  const s=summarizeVoyage(rows,0,1000);
  assert.equal(s.refused.rank,1);
  assert.equal(s.refused.expired,0);
  assert.equal(s.maxCallAgeMs,50);
  assert.equal(s.maxRawAgeMs,1010);
  rows[1].rejected=[['a',500,'not-a-reason']];
  assert.equal(summarizeVoyage(rows,0,1000).refused.unknown,1);
});
test('identical copies have one destination, first observation separates the two cases',()=>{
  const rows=pair(140);
  rows[0].callsOut=[[500,'b',500,true],[810,'b',500,true]];
  rows[1].callsOut=[[500,'a',500,false],[800,'a',500,false]];
  rows[0].callsIn=[[803,'b',500]];
  rows[1].callsIn=[[502,'a',500],[815,'a',500]];
  rows[0].heard=[[804,'b',500]];
  const s=summarizeVoyage(rows,0,1000);
  assert.deepEqual(s.copyDelivery,{beforeRetry:1,afterRetryOnly:1,unknown:0,retried:2,bothMissing:0,duplicateAcceptance:0});
  rows[1].heard.push([816,'a',500]);
  const twice=summarizeVoyage(rows,0,1000);
  assert.equal(twice.signals.delivered,2);
  assert.equal(twice.copyDelivery.duplicateAcceptance,1);
  rows[0].callsIn=[];rows[0].heard=[];
  const missing=summarizeVoyage(rows,0,1000);
  assert.equal(missing.copyDelivery.bothMissing,1);
  assert.equal(missing.signals.delivered,1);
});
test('missed horns separate stale sender selection from receiver readiness',()=>{
  const rows=pair();
  rows[0].targets=[[500,[],[]]];
  rows[1].targets=[[500,[['a',100]],[['a',true]]]];
  rows[0].samples[5].push([['b',false]]);
  rows[1].samples[5].push([['a',true]]);
  for(const r of rows)r.heard=[];
  const s=summarizeVoyage(rows,0,1000);
  assert.equal(s.signals.delivered,0);
  assert.deepEqual(s.missedHorns.sender,{unobserved:0,outside:1,unverified:0,noPosition:0,ready:1});
  assert.deepEqual(s.missedHorns.receiver,{unobserved:0,outside:0,unverified:1,noPosition:0,ready:1});
});
