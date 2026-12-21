// Listen to existing counters in an unmodified GitHub Pages build. Keep
// detailed timing private to the output directory. Never read audio samples.
import assert from 'node:assert/strict';
import { mkdir, writeFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { cpus } from 'node:os';
import { openHarbour, sampleWithin } from '../../tools/pages-escort-fixture.mjs';
import { installRingProbe, summarizeRing } from './ring-probe.mjs';

const [dir,...flags]=process.argv.slice(2);
assert.ok(dir&&!dir.startsWith('--')&&flags.every(f=>['--trace','--quick'].includes(f)),
  'Usage: node lab/audio/run.mjs <new-directory> [--trace] [--quick]');
const seed=Number(process.env.YOIBI_CHART??7391);
assert.ok(Number.isInteger(seed)&&seed>=0&&seed<=0xffffffff);
const quick=flags.includes('--quick'),trace=flags.includes('--trace');
const durationMs=(quick?60:1800)*1000;
const output=resolve(dir);
const write=(file,r)=>writeFile(join(output,file+'.json'),JSON.stringify(r)+'\n',{flag:'wx'});
const base=new URL('https://gazelle221b.github.io/yoibi/');
await mkdir(output);
const {browser,page,press,state,ready,until,checkNetwork}=await openHarbour(base,null,{width:1920,height:1080});
const report={complete:false,url:base.href,browser:browser.version(),seed,trace,quick,durationMs};
const samples=[],events=[],load=[];
let lastCpu;
// Only aggregate system activity, with no process names or device IDs. The
// timestamps belong to the closest page observation, not the audio clock.
function activity(ms){
  if(lastCpu&&ms-lastCpu.ms<950)return;
  let total=0,idle=0;
  for(const {times} of cpus()){
    total+=times.user+times.nice+times.sys+times.idle+times.irq;idle+=times.idle;
  }
  if(lastCpu&&total>lastCpu.total){
    load.push({ms:Math.round(ms),spanMs:Math.round(ms-lastCpu.ms),
      busyPct:Math.round(100*(1-(idle-lastCpu.idle)/(total-lastCpu.total)))});
  }
  lastCpu={ms,total,idle};
}
let stage='setup';
try{
  await page.addInitScript(installRingProbe,{trace});
  await page.addInitScript(()=>{
    if(window!==window.top)return;
    const tasks=[];
    performance.setResourceTimingBufferSize(2048);
    const supported=PerformanceObserver.supportedEntryTypes.includes('longtask');
    if(supported){
      const observer=new PerformanceObserver(list=>{
        for(const item of list.getEntries()){
          if(tasks.length<4096)tasks.push({ms:Math.round(item.startTime),durationMs:Math.round(item.duration)});
        }
      });
      observer.observe({entryTypes:['longtask']});
    }
    // Resource timings, worklet observations and task starts all use the
    // document's time origin. No URLs, invitation strings or peer IDs.
    Object.defineProperty(window,'yoibiLoadTimings',{value:()=>({
      longTasks:supported?tasks:null,
      audio:performance.getEntriesByType('resource').flatMap(r=>{
        const found=/\/assets\/songs\/([a-z]+\.ogg)$/.exec(r.name);
        return found?[{clip:found[1],startMs:Math.round(r.startTime),endMs:Math.round(r.responseEnd)}]:[];
      }),
    })});
  });
  const url=new URL(base);url.search='?instrument=on&workers=4&seed='+seed;
  await page.goto(url.href,{waitUntil:'domcontentloaded',timeout:90000});
  await ready();
  const start=await state();
  assert.deepEqual([start.width,start.height,start.isolated,start.metrics[10],start.position[10],start.resumed],
    [1920,1080,true,4,seed,false]);
  report.gpu=await page.evaluate(()=>window.pagesGpu.adapter);
  assert.equal(report.gpu?.isFallback,false);
  report.browserFamily=await page.evaluate(()=>navigator.userAgent.includes('Edg/')||
    navigator.userAgentData?.brands.some(b=>b.brand.includes('Edge'))?'Edge':'Chrome');
  stage='startup';
  await press('KeyS');await press('KeyS');
  await press('KeyN');await page.locator('#escort').click();
  await until(s=>s.network.escorts===3&&s.network.neighbors===3,60000,'three captains');
  await press('KeyH');
  await until(s=>s.network.links===3&&s.network.verifiedShips===3&&s.output==='running'&&s.metrics[11]===1,18000,'signed horns and active audio');
  await page.waitForTimeout(2500);
  await press('KeyG');
  const read=()=>sampleWithin(page.evaluate(()=>{
    const audio=window.yoibiRingProbe();
    const {position:p,network:n,frame,output,metrics,sound}=window.observeYoibi();
    const gaps=/途切れ (\d+)/.exec(sound);
    return {audio,game:{frame,tick:p[9],port:p[8],lamps:p[16],track:p[11]+1,dawn:p[26]>0,signed:n.count,
      links:n.links,chorus:n.chorus,escorts:n.escorts,output,active:metrics[11],meter:gaps?Number(gaps[1]):null,
      voices:/声 14\/14/.test(sound),broken:sound.includes('読めない音')}};
  }),10000);
  stage='sampling';
  let initial,previous,firstFrame,firstTick,lastReport=-60000,lastHorn=0,nextSong=0,counting=false;
  const deadline=Date.now()+durationMs+45000;
  for(;;){
    assert.ok(Date.now()<deadline,'Observation clock did not advance');
    const {audio,game}=await read();
    assert.equal(audio.ready,true,'No active ring');
    assert.equal(audio.hidden,false,'Page lost visibility');
    assert.equal(audio.state,'running');
    assert.equal(game.output,'running');assert.equal(game.active,1);assert.equal(game.escorts,3);
    samples.push(audio);activity(audio.ms);
    if(!initial){initial=audio;firstFrame=game.frame;firstTick=game.tick;}
    const elapsed=audio.ms-initial.ms;
    if(!previous||['port','track','links','dawn','meter','broken'].some(k=>previous[k]!==game[k])){
      events.push({ms:Math.round(audio.ms),...game});
    }
    if(elapsed-lastReport>=60000||game.meter!==previous?.meter){
      console.log(JSON.stringify({seconds:Math.round(elapsed/1000),ports:game.port,lamps:game.lamps,
        links:game.links,gaps:audio.gaps,frames:game.frame-firstFrame,
        deficit128:(((audio.beats-initial.beats)*128-(audio.taken-initial.taken))|0)}));
      lastReport=elapsed;
    }
    previous=game;
    if(elapsed>=durationMs)break;
    if(game.links<3&&elapsed-lastHorn>7000){
      await press('KeyH');lastHorn=elapsed;
    }
    if(game.track===13&&game.chorus===3&&game.lamps>=6)counting=true;
    if(game.lamps>=6&&!game.dawn&&!counting&&elapsed>=nextSong){
      if(game.track!==13){
        await press('KeyX');await page.waitForTimeout(750);await press('KeyB');
      }
      nextSong=elapsed+10000;
    }
    await page.waitForTimeout(250);
  }
  stage='aggregate';
  const details=await sampleWithin(page.evaluate(()=>window.finishYoibiRingProbe()),12000);
  const timings=await page.evaluate(()=>window.yoibiLoadTimings());
  await write('trace',details??null);await write('timings',{...timings,load});
  const last=samples.at(-1),elapsedMs=last.ms-initial.ms;
  report.flight={startMs:initial.ms,elapsedMs,samples:samples.length,
    frames:previous.frame-firstFrame,ticks:previous.tick-firstTick,ports:previous.port,lamps:previous.lamps,
    signed:previous.signed,startGaps:initial.gaps,endGaps:last.gaps,counting,longTasks:timings.longTasks?.length??null,
    audioRequests:timings.audio.length,voices:previous.voices};
  report.ring=summarizeRing(samples,details);
  const {quantum,timeMs,gaps}=report.ring;
  assert.equal(details.nodes,1);assert.deepEqual(details.errors,[]);
  assert.equal(details.eventsLost,0);
  assert.ok(quantum.ok&&quantum.clock?.n>0,'Cannot confirm 128 frames per render quantum');
  assert.equal(gaps.total,(last.gaps-initial.gaps)>>>0);
  assert.equal(gaps.unjudged,0,'Check unclassified drains before comparing runs');
  assert.equal(timeMs.intended,0,'The page or audio device was suspended');
  if(trace){
    assert.equal(details.status,'done');
    assert.equal(details.sampler.attached,1);
    assert.ok(details.sampler.samples>samples.length);
    assert.equal(details.sampler.dropped,0,'Trace buffer filled');
    assert.deepEqual(details.sampler.errors,[]);
  }
  assert.ok(events.every(e=>!e.broken),'Failed to load audio');
  assert.equal(previous.voices,true);
  assert.ok(report.flight.frames>0&&report.flight.ticks>0);
  if(!quick)assert.ok(previous.signed>0&&counting,'No signed voyage with the counting song');
  stage='requests';
  await checkNetwork();
  report.complete=true;
  console.log(JSON.stringify(report.flight));
}finally{
  try{
    if(!report.complete)report.failedStep=stage;
    await write('samples',samples);await write('events',events);await write('result',report);
  }finally{await browser.close();}
}
