// These checks validate the published records without rerunning GPU or network
// experiments. See docs/performance.md for collecting a fresh observation.
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import test from 'node:test';
import { verifyFleetAwards } from '../tools/pages-escort-fixture.mjs';

const doc=path=>readFile(new URL('../docs/'+path,import.meta.url),'utf8');
const data=async name=>JSON.parse(await doc('measurements/'+name+'.json'));

test('every recorded chart has a complete night in each handling mode',async()=>{
  const [header,...rows]=(await doc('measurements/passages.csv')).trim().split(/\r?\n/);
  assert.equal(header,'seed,mode,ticks,voyages,banked,lamps,kills,losses,longest_return_ticks,complete');
  const modes=['solo','boost','resume'];
  const charts=new Map();
  let ticks=0,returns=0,losses=0;
  for(const row of rows){
    const [seed,mode,steps,ports,banked,lamps,kills,sunk,longest,complete]=row.split(',');
    assert.match(seed,/^\d+$/);
    assert.ok(Number.isInteger(+seed)&&+seed>=0&&+seed<=0xffffffff);
    const entries=charts.get(seed)??[];
    entries.push(mode);charts.set(seed,entries);
    assert.equal(complete,'true');
    assert.ok(+steps>=+longest&&+longest>0&&+steps<=60*3600);
    assert.ok(+ports>0&&+ports<=+banked&&+banked<=+ports*4);
    assert.ok(+banked>=20&&+lamps===20&&+kills>=0&&+sunk>=0);
    ticks+=+steps;returns+=+ports;losses+=+sunk;
  }
  assert.equal(charts.size,1024);
  assert.deepEqual([...charts.keys()].slice(0,4),['2026','7391','0','4294967295']);
  for(const [seed,entries] of charts)assert.deepEqual(entries,modes,'chart '+seed);
  assert.deepEqual({ticks,returns,losses},{ticks:323611088,returns:59330,losses:21});
});

test('the four public fleet views account for every sampled frame and slow interval',async()=>{
  const {render,checks,stability,fleet:{all,shots}}=await data('pages-4k');
  assert.deepEqual(render,{width:3840,height:2160,scale:1});
  for(const v of Object.values(checks))assert.equal(v,true);
  for(const v of Object.values(stability))assert.equal(v,0);
  assert.deepEqual(shots.map(s=>s.shot),[1,2,3,4]);
  for(const key of ['frames','over_33_ms','over_50_ms']){
    assert.equal(shots.reduce((s,x)=>s+x[key],0),all[key]);
  }
  for(const view of [all,...shots]){
    assert.ok(view.frames>0&&view.seconds>0);
    assert.ok(Math.abs(view.fps-view.frames/view.seconds)<1e-9);
    assert.equal(view.simulated.min,100000);
    assert.equal(view.lights.min,100000);
    assert.ok(view.visible.max<view.lights.min);
  }
  assert.equal(Math.max(...shots.map(s=>s.visible.max)),all.visible.max);
});

test('an award follows the links at each return, with time for signed acknowledgements',()=>{
  const events=[
    {name:'port',voyages:1,links:3,bonus:0},
    {name:'port',voyages:2,links:2,bonus:250},
    {name:'recall',voyages:2,links:2,bonus:250},
    {name:'port',voyages:3,links:3,bonus:350},
    {name:'save',voyages:3,links:3,bonus:400},
  ];
  assert.equal(verifyFleetAwards(events),400);
  const changed=(i,patch)=>events.map((e,j)=>i===j?{...e,...patch}:e);
  for(const run of [
    changed(1,{bonus:100}),changed(1,{bonus:201}),changed(1,{bonus:300}),
    changed(1,{links:4}),changed(3,{voyages:2}),changed(4,{bonus:350}),
    changed(4,{bonus:450}),events.slice(0,-1),
  ])assert.throws(()=>verifyFleetAwards(run));
});

test('the recorded night separates ship signatures, escort awards and persisted cargo',async()=>{
  const {runs,incomplete}=await data('pages-dawn');
  assert.deepEqual(runs.map(r=>r.seed),[2026,7391]);
  assert.ok(incomplete.length>0);
  for(const partial of incomplete){
    assert.equal(partial.passed,false);
    assert.ok(partial.stoppedAt);
  }
  for(const run of runs){
    assert.equal(run.passed,true);
    const event=name=>run.events.find(e=>e.name===name);
    const ports=run.events.filter(e=>e.name==='port');
    assert.equal(run.gpu.isFallback,false);
    assert.equal(event('linked').links,3);
    assert.equal(event('theme').track,4);
    assert.ok(event('theme').dawnTick>0);
    assert.ok(event('count').banked>=6);
    assert.ok(event('dawn-song').tick>event('theme').tick);
    for(const [i,row] of run.events.entries()){
      assert.ok(!i||run.events[i-1].elapsedSeconds<=row.elapsedSeconds);
      const previous=run.events[i-1];
      if(previous&&previous.bufferDrains!=null&&row.bufferDrains!=null){
        assert.ok(row.bufferDrains>=previous.bufferDrains);
      }
    }
    assert.ok(ports.length>0);
    for(const [i,e] of ports.entries()){
      assert.equal(e.records,i+1);
      assert.equal(e.voyages,e.records);
      assert.equal(e.latestSignatures,1);
      assert.ok(e.bonus<=150*e.records);
    }
    for(const [name,track] of [['count',13],['dawn-song',14]]){
      assert.equal(event(name).track,track);
      assert.equal(event(name).chorus,3);
    }
    const a=event('save'),b=event('restored');
    assert.equal(a.lamps,20);assert.ok(a.dawnTick>0);
    verifyFleetAwards(run.events);
    for(const field of ['seed','records','voyages','latestSignatures','lamps','banked','dawnTick']){
      assert.equal(b[field],a[field],field);
    }
    assert.deepEqual([b.links,b.bonus],[0,0]);
  }
  const second=runs[1];
  const event=name=>second.events.find(e=>e.name===name);
  const next=event('next-evening'),resumed=event('restored-next'),first=event('next-port');
  assert.equal(next.seed,(Math.imul(second.seed,1664525)+1013904223)>>>0);
  assert.equal(next.lamps,0);assert.equal(next.dawnTick,0);
  assert.equal(next.records,event('save').records);
  for(const key of ['seed','records','banked','lamps','dawnTick'])assert.equal(resumed[key],next[key]);
  assert.equal(first.seed,next.seed);
  assert.equal(first.records,next.records+1);assert.equal(first.latestSignatures,1);
  assert.ok(first.lamps>0&&first.lamps<=4);
  assert.equal(first.banked,next.banked+first.lamps);
  for(const name of ['count.ogg','dawn.ogg','morn.ogg']){
    assert.ok(second.audio.some(r=>r.name===name&&r.status===200&&r.complete));
  }
});

test('audio demand, consumed frames and grouped drain observations agree',async()=>{
  const runs=await data('pages-audio');
  assert.deepEqual(new Set(runs.map(v=>v.browser)),new Set(['Edge','Chrome']));
  for(const r of runs){
    assert.equal(r.quick,false);
    assert.ok(r.seconds>=1800&&r.entries>0&&r.voices&&r.counting);
    assert.equal(r.unknownMs,0);
    assert.equal(r.framesPerBeat,128);
    assert.equal(r.beats*128-r.taken,r.frames);
    assert.ok(Math.abs(Math.max(r.frames,0)*1000/r.rate-r.deficitMs)<=.005);
    assert.ok(r.frames>=-128&&r.hostAtLeast99Pct<=r.hostSpans);
    if(!r.gaps)assert.ok(r.frames<=128);
    if(!r.trace){
      assert.equal(r.samplerCount,null);
      assert.deepEqual(r.drains,[]);
      continue;
    }
    assert.ok(r.samplerCount>r.pollCount);
    assert.equal(r.observed,r.gaps);
    assert.equal(r.drains.reduce((n,d)=>n+d.count,0),r.gaps);
    for(const d of r.drains){
      assert.ok(d.count>=1&&d.second>=0&&d.second<=r.seconds);
      for(const v of [d.frames,d.sampleSpanMs,d.writerQuietMs,d.writerBackMs,d.observerMaxMs]){
        assert.ok(v===null||v>=0);
      }
    }
    if(r.drains.every(d=>d.frames!==null)){
      const sum=r.drains.reduce((n,d)=>n+d.frames,0);
      assert.ok(Math.abs(r.frames-sum)<=128*(1+r.drains.length));
    }
  }
});
