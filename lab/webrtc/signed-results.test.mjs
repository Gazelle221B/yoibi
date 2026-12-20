import {test} from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { display, bestPair, loadReports, qualifies, table } from './signed-results.mjs';

const reports=await loadReports();
const sample=reports.find(r=>r.file==='voyage-1797801200691.json');
const last=sample.stages.at(-1);

test('public voyage logs only contain aggregated fleet data',()=>{
  for(const r of reports){
    assert.deepEqual(r.errors,[]);
    const json=JSON.stringify(r);
    assert.doesNotMatch(json,/did:key:|ice-ufrag|a=candidate:|[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-/i);
    assert.doesNotMatch(json,/"(?:id|url|password|localKey|remoteKey|candidate|sdp|targets|peers|signature|address|privateKey|credential|proof|invite|signer|username|channelId|peerId|publicKey|did|path|hostname|secret|token)":/i);
    for(const s of r.stages){
      if(s.refused)assert.equal(Object.values(s.refused).reduce((a,b)=>a+b),s.missingCalls.unconfirmed);
      if(s.missingCalls)assert.equal(Object.values(s.missingCalls).reduce((a,b)=>a+b),s.signals.expected-s.signals.delivered);
      if(s.paths)assert.equal(Object.values(s.paths).reduce((a,b)=>a+b),s.mutual.expected-s.mutual.delivered);
      if(s.reverse)assert.equal(Object.values(s.reverse).reduce((a,b)=>a+b),s.paths.position);
      for(const side of Object.values(s.missedHorns??{})){
        assert.equal(Object.values(side).reduce((a,b)=>a+b),s.signals.expected-s.signals.delivered);
      }
    }
  }
});
test('a pilot, one missed horn, overload or one unconfirmed endpoint disqualifies a stage',()=>{
  assert.equal(qualifies(sample,last),true);
  for(const patch of [
    {overflow:1},{forcedFlushTotal:1},{workerDropsTotal:1},
    {mutual:{...last.mutual,ageP95Ms:null}},{signals:{...last.signals,delivered:last.signals.expected-1}},
    {ice:{...last.ice,missing:1}},{invalid:1},{minSamples:99},{missingSampleNodes:1},
    {mutual:{...last.mutual,recallPct:100}},
  ])assert.equal(qualifies(sample,{...last,...patch}),false);
  assert.equal(qualifies({...sample,mode:'voyage16'},last),false);
  assert.equal(qualifies({...sample,signalDelivery:3},last),false);
  assert.equal(qualifies({...sample,baseline:[12,10.01]},last),false);
  assert.equal(qualifies({...sample,connectionMode:'arbitrary'},last),false);
  assert.equal(qualifies({...sample,cap:30},last),false);
  assert.equal(qualifies({...sample,resources:sample.resources.map(r=>({...r,systemBusyPct:95}))},last),false);
});
test('a failed launch or a different overlay cannot be folded into a repeat',()=>{
  const copy={...sample,file:'second.json'};
  assert.equal(bestPair([sample]),null);
  assert.equal(bestPair([sample,sample]),null);
  assert.equal(bestPair([sample,{...copy,hopCount:2}]),null);
  assert.equal(bestPair([sample,{...copy,signalDelivery:3}]),null);
  assert.equal(bestPair([sample,{...copy,failure:'test stopped'},copy]),null);
  assert.equal(bestPair([sample,{...copy,failure:'Busy machine before launch',stages:[]},copy]).ships,24);
  assert.equal(bestPair([sample,copy]).ships,24);
});
test('the panel retains a two-run result but discloses subsequent misses',()=>{
  const failed={...sample,file:'third.json',failure:'Production quality gate missed',
    stages:[...sample.stages.slice(0,-1),{...last,passed:false}]};
  const runs=[sample,{...sample,file:'second.json'},failed];
  const panel=display(runs);
  assert.equal(panel.steady,16);
  assert.equal(panel.record.ships,24);
  assert.deepEqual(panel.levels.at(-1),{ships:24,tried:3,passed:2});
  assert.match(panel.observations,/24 隻で 3 回中 2 回通過/);
  assert.equal(bestPair([sample,{...sample,file:'retry.json',signalCopies:2}]),null);
  assert.deepEqual(display([...runs,{...sample,mode:'voyage-trace'}]),panel);
});
test('published results agree with both original JSON records and list every trial',async()=>{
  const exhibit=JSON.parse(await readFile(new URL('./exhibit.json',import.meta.url),'utf8'));
  const trials=await readFile(new URL('./voyage/trials.md',import.meta.url),'utf8');
  assert.ok(trials.includes(table(reports)));
  assert.deepEqual(exhibit.voyage,display(reports));
  if(exhibit.voyage.record){
    const record=exhibit.voyage.record;
    assert.equal(new Set(record.sources).size,2);
    assert.ok(record.results.every(r=>r.ageP95Ms<=500&&r.coverage>=95&&r.signals>0&&r.endpoints>0));
  }
});
