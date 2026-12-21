// Export a short, reproducible report without local traces, addresses or platform IDs.
// Usage: node lab/audio/report.mjs artifacts/first artifacts/second
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { summarizeRing } from './ring-probe.mjs';

const round=n=>Math.round(n*100)/100;
const delta=(a,b)=>(b-a)>>>0;

async function report(dir){
  const read=async file=>JSON.parse(await readFile(join(dir,file+'.json'),'utf8'));
  const [data,rows,trace,times]=await Promise.all(['result','samples','trace','timings'].map(read));
  assert.ok(data.complete,'Unfinished observation');
  const {flight,seed,quick}=data;
  const r=summarizeRing(rows,trace);
  assert.equal(r.rows.epochs,1);
  assert.equal(r.rows.ready,rows.length);
  assert.ok(r.quantum.ok&&r.quantum.clock?.n>0);
  assert.equal(r.timeMs.intended,0);
  assert.equal(flight.samples,rows.length);
  assert.equal(flight.endGaps,rows.at(-1).gaps);
  assert.equal(flight.startGaps,rows[0].gaps);
  assert.ok(flight.elapsedMs>=data.durationMs);
  assert.ok(rows.every(x=>x.rate===r.rate&&x.state==='running'&&!x.hidden));
  assert.equal(r.gaps.unjudged,0);
  const first=rows[0],last=rows.at(-1);
  // The worklet updates TAKEN after BEATS. Use just two counters for the
  // whole window so a single in-flight callback bounds the total error.
  // Use the minima of five consecutive samples to reduce boundary noise.
  const deficit=x=>128*delta(first.beats,x.beats)-delta(first.taken,x.taken);
  const edge=list=>list.reduce((a,b)=>deficit(a)<=deficit(b)?a:b);
  const a=edge(rows.slice(0,5)),b=edge(rows.slice(-5).reverse());
  assert.equal(a.gaps,first.gaps,'Unstable starting boundary');
  assert.equal(b.gaps,last.gaps,'Unstable ending boundary');
  const beats=delta(a.beats,b.beats),taken=delta(a.taken,b.taken);
  const frames=beats*128-taken;
  assert.ok(frames>=-128);
  const drains=(r.trace?.gaps??[]).filter(x=>x.atMs>=first.ms&&x.atMs<=last.ms).map((x,i,list)=>{
    const t=x.atMs;
    // Adjacent drains can share a single estimate if no sample caught the
    // recovery in between. Include every logged change in this time window.
    const limit=list[i+1]?.atMs??Infinity;
    const changes=trace.gapLog.filter(([ms])=>ms>=t&&ms<limit&&ms<=last.ms);
    assert.equal(changes[0]?.[0],t,'Incomplete gap log');
    const until=changes.at(-1)[0],from=t-x.seenWithinMs;
    const previous=times.audio.filter(c=>c.endMs<=t).sort((a,b)=>b.endMs-a.endMs)[0];
    const main=times.longTasks?.filter(v=>v.ms<=until+100&&v.ms+v.durationMs>=from-100);
    // CPU figures are for the entire computer. Keep the range of overlapping
    // sampling intervals, without inferring that the game caused the load.
    const cpu=times.load.filter(v=>v.ms>=from-1&&v.ms-v.spanMs<=until+1)
      .map(v=>v.busyPct);
    return {second:round((t-first.ms)/1000),count:x.gaps,frames:x.frames,
      sampleSpanMs:round(until-from),observerMaxMs:x.samplerMaxDtMs,
      hostBusyPct:cpu.length?[Math.min(...cpu),Math.max(...cpu)]:null,
      writerQuietMs:x.writerQuietMs,writerBackMs:x.writerBackMs,
      peakAfter:x.peakAfter,nextMs:x.nextMs,overlap:main?.length??null,
      fetchesNearby:times.audio.filter(v=>v.endMs>=from-2000&&v.endMs<=until).length,
      sinceFetchMs:previous?round(t-previous.endMs):null};
  });
  const lastDrain=rows.find((x,i)=>i&&x.gaps===last.gaps&&x.gaps!==rows[i-1].gaps);
  // Maximum queued frames over fixed, five-second windows. The reference
  // instant is the first regular poll that saw the final drain count.
  const recovery=lastDrain?[-15,1,21,41,61,81,101].map(offset=>{
    const start=lastDrain.ms+offset*1000;
    const segment=rows.filter(x=>x.ms>=start&&x.ms<start+5000);
    const covered=segment.length>0&&start>=first.ms&&start+5000<=last.ms;
    return {offset,peak:covered?Math.max(...segment.map(x=>x.filled)):null};
  }):[];
  const observed=drains.reduce((n,x)=>n+x.count,0);
  if(data.trace)assert.equal(observed,r.gaps.total,'Incomplete worker trace');
  return {
    browser:data.browserFamily,version:data.browser,seed,quick,trace:data.trace,
    seconds:round(flight.elapsedMs/1000),renders:flight.frames,lamps:flight.lamps,
    returns:flight.ports,entries:flight.signed,counting:flight.counting,voices:flight.voices,
    pollCount:rows.length,pollMedianMs:r.rows.pollMedianMs,rate:r.rate,framesPerBeat:r.quantum.clock.median,
    unknownMs:r.timeMs.unknown,workletMs:round(b.ms-a.ms),beats,taken,frames,
    deficitMs:round(Math.max(frames,0)*1000/r.rate),initialGaps:first.gaps,gaps:r.gaps.total,
    samplerCount:r.trace?.sampler?.samples??null,observed,drains,
    hostSpans:times.load.length,hostAtLeast99Pct:times.load.filter(v=>v.busyPct>=99).length,
    peakQueued:r.peakFilled,recovery,
  };
}
const dirs=process.argv.slice(2);
assert.ok(dirs.length,'Pass a directory written by lab/audio/run.mjs');
const runs=[];
for(const dir of dirs)runs.push(await report(dir));
console.log(JSON.stringify(runs,null,2));
