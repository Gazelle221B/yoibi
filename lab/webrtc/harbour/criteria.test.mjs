import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { sampleWithin } from '../../../tools/pages-escort-fixture.mjs';
import { labBundles } from './build.mjs';
import { accepts, SERIES } from './criteria.mjs';
import { serve } from './origin.mjs';

const {series,exploration,control}=JSON.parse(await readFile(new URL('../../../docs/measurements/pages-density.json',import.meta.url),'utf8'));

test('the recorded series includes every requested room, including misses',()=>{
  assert.deepEqual(series.map(r=>r.escorts),SERIES);
  assert.equal(control.escorts,3);
  assert.equal(accepts(control),true);
  for(const run of series)assert.equal(accepts(run),run.passed);
  for(const size of [5,7]){
    const runs=series.filter(r=>r.escorts===size);
    assert.equal(runs.length,2);
    assert.ok(runs.some(r=>r.passed)&&runs.some(r=>!r.passed));
  }
});

test('exploration keeps partial runs and excludes an unresponsive frame stream',async()=>{
  assert.deepEqual(exploration.map(r=>r.escorts),[9,11,9,11,9,11]);
  for(const run of exploration)assert.equal(accepts(run),run.passed);
  assert.ok(exploration.some(r=>!r.complete));
  assert.ok(exploration.some(r=>r.complete&&!r.passed));
  await assert.rejects(sampleWithin(new Promise(()=>{}),10),/Time limit/);
  assert.equal(await sampleWithin(Promise.resolve(8),1000),8);
  await assert.rejects(sampleWithin(Promise.reject(Error('renderer error')),1000),/renderer error/);
});

test('an otherwise fast frame sample cannot conceal a lost verification or a stalled frame',()=>{
  const good=series.find(r=>r.escorts===7&&r.passed);
  const change=(object,patch)=>({...good,[object]:{...good[object],...patch}});
  assert.equal(accepts(good),true);
  for(const run of [
    {...good,complete:false}, {...good,hornMs:6000}, {...good,verifiedMs:20001}, {...good,near:2},
    change('frame',{ageP95:null}), change('frame',{ageP95:501}), change('frame',{missed:1}),
    change('frame',{over33:2}), change('frame',{submissions:0}), change('frame',{p95:16.901}),
    change('frame',{intervals:700}), change('frame',{elapsedMs:19000}), change('gpu',{isFallback:true}),
    change('rtc',{overflow:1}), change('rtc',{expired:1}), change('rtc',{host:0}),
    change('rtc',{unmatched:2}), change('rtc',{other:1}),
    change('network',{linked:6}), change('network',{verified:6}),
  ])assert.equal(accepts(run),false);
  assert.equal(accepts(change('frame',{ageP95:500,p95:16.9,over33:1})),true);
});

test('the probes are in both temporary bundles and use the private transport',async()=>{
  const js=await labBundles();
  assert.equal(js.size,2);
  for (const bytes of js.values()){
    const text=new TextDecoder().decode(bytes);
    assert.ok(text.includes('harbourLoad')&&text.includes('ws://harbour.invalid/yoibi'));
    assert.ok(!text.includes('new WebSocket('));
  }
});

test('the simulator serves the Pages path, without supplying isolation headers or a relay',async t=>{
  const {base,close}=await serve(fileURLToPath(new URL('../../../web/',import.meta.url)));
  t.after(close);
  const file=new URL('pages-start.js',base);
  const r=await fetch(file);
  assert.equal(r.status,200);
  assert.equal(r.headers.get('cross-origin-opener-policy'),null);
  assert.equal(r.headers.get('cross-origin-embedder-policy'),null);
  assert.equal(r.headers.get('content-encoding'),'gzip');
  const text=await r.text();
  const piece=await fetch(file,{headers:{range:'bytes=0-7'}});
  assert.equal(piece.status,206);
  assert.equal(await piece.text(),text.slice(0,8));
  for (const path of ['/relay','/pages-start.js','/yoibi/../package.json','/yoibi/%2e%2e%2fpackage.json']){
    const denied=await fetch(new URL(path,base));
    assert.equal(denied.status,404);
  }
  assert.equal((await fetch(file,{method:'POST'})).status,404);
});
