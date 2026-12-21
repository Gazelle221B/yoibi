// Foreground requestAnimationFrame measurements. Use --pages for the published
// build. Otherwise rebuild dist and run against the isolated loopback fixture.
// YOIBI_MEASURE_SECONDS=15, YOIBI_MEASURE_WIDTH=1920,
// YOIBI_MEASURE_HEIGHT=1080, YOIBI_MEASURE_WORKERS=4,
// YOIBI_MEASURE_OUTPUT=artifacts/browser/performance.json.
// The fleet always runs for at least 48 seconds to observe all four shots.
import assert from 'node:assert/strict';
import { mkdir, writeFile } from 'node:fs/promises';
import { dirname, resolve } from 'node:path';
import { measurePageGpu } from './pages-gpu.mjs';

const fields={draws:3,triangles:4,particles:5,simulated:6,visible:7,
  activeWorkers:8,configuredWorkers:10,lights:20,job_ms:21};
const quantile=(sorted,p)=>sorted[Math.max(0,Math.ceil(sorted.length*p)-1)];
function distribution(values){
  const finite=values.filter(Number.isFinite).sort((a,b)=>a-b);
  if(!finite.length)return null;
  return {min:finite[0],p50:quantile(finite,.5),p95:quantile(finite,.95),
    p99:quantile(finite,.99),max:finite.at(-1)};
}
function summarize(samples){
  if(!samples.length)return null;
  const intervals=samples.map(s=>s.dt);
  return {frames:samples.length,seconds:intervals.reduce((a,b)=>a+b,0)/1000,
    fps:1000*samples.length/intervals.reduce((a,b)=>a+b,0),
    frame_ms:distribution(intervals),over_33_ms:intervals.filter(x=>x>33.34).length,
    over_50_ms:intervals.filter(x=>x>50).length,
    ...Object.fromEntries(Object.keys(fields).map(k=>[k,distribution(samples.map(s=>s[k]))]))};
}
function numeric(name,fallback,min,max){
  const n=Number(process.env[name]??fallback);
  assert.ok(Number.isFinite(n)&&n>=min&&n<=max,`${name} must be within ${min}..${max}`);
  return n;
}

async function openMeter(width,height,workers){
  const q=`workers=${workers}&height=${height}`;
  if(process.argv.includes('--pages')){
    const base=new URL('https://gazelle221b.github.io/yoibi/');
    const {openHarbour}=await import('./pages-escort-fixture.mjs');
    const session=await openHarbour(base,null,{width,height});
    try{
      await session.page.goto(base.href+'?instrument=on&'+q,{waitUntil:'domcontentloaded',timeout:90000});
      await session.ready();
      return {...session,source:base.href,close:()=>session.browser.close()};
    }catch(error){await session.browser.close();throw error;}
  }
  const {fixture}=await import('./browser-fixture.mjs');
  const lab=await fixture();
  try{
    const player=await lab.player('meter',{w:width,h:height,instrument:measurePageGpu,q});
    // The fixture blocks DNS. Also reject external literal-IP requests.
    await player.page.context().route('**/*',route=>{
      const u=new URL(route.request().url());
      return u.origin===lab.origin||['data:','blob:'].includes(u.protocol)
        ?route.continue():route.abort();
    });
    return {...player,browser:lab.browser,close:lab.close,source:'loopback',
      checkNetwork:()=>assert.equal(lab.errors.length,0,'Browser errors occurred')};
  }catch(error){await lab.close();throw error;}
}

async function run(){
  const seconds=numeric('YOIBI_MEASURE_SECONDS',15,2,300);
  const width=numeric('YOIBI_MEASURE_WIDTH',1920,640,3840);
  const height=numeric('YOIBI_MEASURE_HEIGHT',1080,360,2160);
  const workers=numeric('YOIBI_MEASURE_WORKERS',4,2,8);
  for(const n of [width,height,workers])assert.ok(Number.isInteger(n));
  const output=resolve(process.env.YOIBI_MEASURE_OUTPUT||'artifacts/browser/performance.json');
  assert.ok(!/^c:/i.test(output),'Measurement output must stay outside C drive');
  const lab=await openMeter(width,height,workers);
  try{
    const {page,press,state}=lab;
    await page.bringToFront();
    await press('KeyG'); // Manual input dismisses the title and prevents idle tour.
    await page.waitForTimeout(2500);
    const initial=await state();
    assert.equal(initial.width,width);assert.equal(initial.height,height);
    assert.equal(initial.isolated,true);
    assert.ok(initial.metrics.length>=23,'Rebuild Wasm with light/job/clock readout fields');
    assert.ok(!/swiftshader|llvmpipe|software/i.test(initial.adapter),'Hardware WebGPU required');
    const adapter=await page.evaluate(()=>window.pagesGpu.adapter);
    assert.equal(adapter?.isFallback,false,'Hardware GPU must be confirmed on the active adapter');
    const report={schema:2,source:lab.source,adapter,browser:lab.browser.version(),viewport:{width,height},render:{width:initial.width,height:initial.height,scale:1},
      requestedWorkers:workers,clock:'foreground requestAnimationFrame',
      note:'One isolated browser on one computer. Frame intervals include presentation and browser scheduling.',
      sailing:null,battle:null,fleet:null,stability:{errors:0,hiddenFrames:0,resizeFrames:0,stalledFrames:0,noSubmission:0},
      checks:{hardwareWebGPU:true,crossOriginIsolated:true,signalRetainsFleet:false,returnToVoyage:false}};
    async function measure(duration,fleet=false){
      const raw=await page.evaluate(async ({duration,fields,fleet,width,height})=>{
        const samples=[];let hidden=0,resized=0,stalled=0,noSubmission=0,priorFrame=0,priorSubmit=0;
        const start=performance.now();let last=0;
        return await new Promise((done,reject)=>{
          const timeout=setTimeout(()=>reject(Error('No foreground animation frames')),duration*1000+15000);
          function frame(now){
            const s=window.observeYoibi();
            if(document.hidden)hidden++;
            if(s.width!==width||s.height!==height)resized++;
            if(last){
              if(s.frame<=priorFrame)stalled++;
              if(window.pagesGpu.submissions<=priorSubmit)noSubmission++;
              const item={dt:now-last,shot:fleet?Math.floor(s.metrics[22]/12)%4:0};
              for(const [name,index]of Object.entries(fields))item[name]=s.metrics[index];
              samples.push(item);
            }
            last=now;priorFrame=s.frame;priorSubmit=window.pagesGpu.submissions;
            if(now-start<duration*1000)requestAnimationFrame(frame);
            else{clearTimeout(timeout);done({samples,hidden,resized,stalled,noSubmission});}
          }
          requestAnimationFrame(frame);
        });
      },{duration,fields,fleet,width,height});
      report.stability.hiddenFrames+=raw.hidden;report.stability.resizeFrames+=raw.resized;
      report.stability.stalledFrames+=raw.stalled;report.stability.noSubmission+=raw.noSubmission;
      assert.equal(raw.stalled,0,'Sampler advanced without a game frame');
      assert.equal(raw.noSubmission,0,'Game frame advanced without a WebGPU submission');
      assert.equal(raw.hidden,0,'Measurement must remain in foreground');
      assert.equal(raw.resized,0,'Render size changed');
      assert.ok(raw.samples.every(s=>Object.keys(fields).every(k=>Number.isFinite(s[k]))),'Invalid readout');
      return {all:summarize(raw.samples),...(fleet?{shots:Array.from({length:4},(_,i)=>({
        shot:i+1,...summarize(raw.samples.filter(s=>s.shot===i))}))}:{})};
    }
    report.sailing=await measure(seconds);
    const before=(await state()).position;
    await press('F6');await page.waitForTimeout(3000);
    report.battle=await measure(seconds);
    await press('F6');
    await press('F4');await press('F4');await press('F4');
    await page.waitForFunction(()=>{
      const m=window.observeYoibi().metrics;return m[6]===100000&&m[20]===100000;
    },undefined,{timeout:30000});
    await page.waitForTimeout(3300);
    await press('KeyH');await page.waitForTimeout(250);
    assert.equal((await state()).metrics[20],100000,'H left the fleet');
    report.checks.signalRetainsFleet=true;
    report.fleet=await measure(Math.max(48,seconds),true);
    assert.equal(report.fleet.all.lights.min,100000);
    assert.ok(report.fleet.shots.every(s=>s.frames>0),'All four camera shots must be measured');
    await press('F4');await page.waitForTimeout(250);
    const returned=await state();
    assert.equal(returned.metrics[6],0);assert.equal(returned.metrics[20],0);
    assert.ok(returned.position[9]>=before[9]);
    report.checks.returnToVoyage=true;
    await lab.checkNetwork();
    await mkdir(dirname(output),{recursive:true});
    await writeFile(output,JSON.stringify(report,null,2)+'\n');
    console.log('Foreground performance report written',output);
  }finally{await lab.close();}
}

if(process.argv.includes('--self-test')){
  const sample=(dt,shot)=>({dt,shot,...Object.fromEntries(Object.keys(fields).map(k=>[k,100]))});
  assert.equal(summarize([]),null);
  const s=summarize([sample(10,0),sample(20,0),sample(30,1),sample(40,1)]);
  assert.equal(s.fps,40);assert.equal(s.frame_ms.p50,20);
  assert.equal(s.frame_ms.p95,40);assert.equal(s.frame_ms.p99,40);
  assert.equal(s.over_33_ms,1);assert.equal(s.over_50_ms,0);
  assert.equal(s.lights.min,100);assert.equal(s.job_ms.p95,100);
  assert.equal(distribution([NaN,Infinity]),null);
  console.log('Performance aggregation self-test passed');
}else{await run();}
