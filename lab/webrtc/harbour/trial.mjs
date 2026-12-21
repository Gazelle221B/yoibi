// Stand still at the harbour, wait for arrivals and shader warm-up, then
// sample a fixed wall-clock interval. Do not suppress slow frames or retries.
import assert from 'node:assert/strict';
import { openHarbour, sampleWithin } from '../../../tools/pages-escort-fixture.mjs';
import { cpuUsage } from '../monitor.mjs';
import { accepts, SAMPLE_MS, STAGES } from './criteria.mjs';

export async function trial(base,n,output) {
  assert.equal(base.hostname,'127.0.0.1');
  assert.ok(STAGES.includes(n));
  const {browser,page,press,state,shot,ready,until,checkNetwork}=await openHarbour(base,output);
  const report={escorts:n,browser:browser.version(),passed:false};
  let step='startup';
  try{
    const url=new URL(base);url.search='?instrument=on&workers=4&trial='+n;
    await page.goto(url.href,{waitUntil:'domcontentloaded',timeout:80000});await ready();
    const init=await state();
    assert.equal(init.isolated,true);assert.equal(init.metrics[10],4);assert.equal(init.network.role,'solo');
    report.pixels=[init.width,init.height];report.workers=init.metrics[10];report.gpu=await page.evaluate(()=>window.pagesGpu.adapter);
    assert.deepEqual(report.pixels,[1366,768]);assert.equal(report.gpu?.isFallback,false);
    await press('KeyS');await press('KeyS');
    if(n){
      step='verification';
      await press('KeyN');const start=Date.now();await page.locator('#escort').click();
      await until(s=>s.network.neighbors===n&&s.network.verifiedShips===n,31000,'verified fleet');
      report.verifiedMs=Date.now()-start;
      step='horn';
      const alarm=Date.now();await press('KeyH');
      const signed=await until(s=>s.network.links===n,12000,'horn responses');
      report.hornMs=Date.now()-alarm;report.links=signed.network.links;
      await press('KeyX');await press('KeyB');
      step='chorus';
      const song=await until(s=>s.network.chorus===n,10000,'all ships follow');
      report.song=song.position[11]+1;report.near=song.network.nearbySingers;
    }else{await press('KeyX');await press('KeyB');}
    step='sampling';
    console.log('room',n,'verified',report.verifiedMs,'horn',report.hornMs);
    await page.waitForTimeout(12000);
    const cdp=await browser.newBrowserCDPSession();
    const cpu=async()=>{
      const {processInfo}=await cdp.send('SystemInfo.getProcessInfo');
      const tasks=new Map(processInfo.map(p=>{
        const type=p.type==='network.mojom.NetworkService'?'network':p.type.toLowerCase();
        return [p.id,{ms:p.cpuTime*1000,type:['browser','renderer','gpu','network'].includes(type)?type:'other'}];
      }));
      return {at:performance.now(),tasks};
    };
    const before=await cpu();
    report.frame=await sampleWithin(page.evaluate(({duration,n})=>new Promise((done,reject)=>{
      const gaps=[],age=[];let first,last,startFrame,startSubmissions,lastProbe=-Infinity,missed=0,minLinks=n,samples=0;
      const q=(v,p)=>v.length?+v[Math.ceil(v.length*p)-1].toFixed(3):null;
      function frame(t){try{sample(t);}catch(error){reject(error);}}
      function sample(t){
        if(first===undefined){first=t;startFrame=window.observeYoibi().frame;startSubmissions=window.pagesGpu.submissions;}
        else gaps.push(t-last);
        last=t;
        if(t-lastProbe>91){
          const data=window.harbourLoad();
          minLinks=Math.min(minLinks,window.observeYoibi().network.links);
          lastProbe=t;samples++;
          for(let i=0;i<n;i++){const a=data.ages[i];if(a===undefined)missed++;age.push(a??1e9);}
        }
        if(t-first<duration)return requestAnimationFrame(frame);
        gaps.sort((a,b)=>a-b);age.sort((a,b)=>a-b);
        done({elapsedMs:+(t-first).toFixed(2),intervals:gaps.length,p50:q(gaps,.5),p95:q(gaps,.95),p99:q(gaps,.99),
          over33:gaps.filter(v=>v>33.34).length,frames:window.observeYoibi().frame-startFrame,submissions:window.pagesGpu.submissions-startSubmissions,
          samples,ageP95:q(age,.95),ageP99:q(age,.99),missed,minLinks});
      }
      requestAnimationFrame(frame);
    }),{duration:SAMPLE_MS,n}),SAMPLE_MS+15000);
    const after=await cpu();
    const cpuCores=cpuUsage(before.tasks,after.tasks,after.at-before.at);
    const total=Object.values(cpuCores).reduce((sum,v)=>sum+v,0);
    report.cpu={total:+total.toFixed(4),renderer:+cpuCores.renderer.toFixed(4)};
    step='frame-count';
    const frames=page.frames();assert.equal(frames.length,n+1);
    step='transport';
    const rtc=report.rtc={connections:0,host:0,overflow:0,expired:0,unmatched:0,other:0};
    for(const frm of frames){
      const a=await frm.evaluate(async()=>({traffic:await window.pagesEscortAudit(),q:window.harbourLoad()}));
      assert.equal(a.traffic.sockets,0);assert.equal(a.traffic.iceServers,0);
      rtc.connections+=a.traffic.connected;
      rtc.unmatched+=Math.abs(a.traffic.connected-a.traffic.pairs.length);
      for(const p of a.traffic.pairs){
        if(p.local==='host'&&p.remote==='host')rtc.host++;
        else rtc.other++;
      }
      rtc.overflow+=a.q.overflow;rtc.expired+=a.q.expired;
    }
    // Summarize every frame before rejecting the sample. Never store an
    // address, a port number, a room identifier, or the full stats report.
    assert.equal(rtc.unmatched,0);
    assert.equal(rtc.other,0);
    step='departure';
    await shot('fleet');const s=await state();report.network={linked:s.network.links,verified:s.network.verifiedShips,traffic:s.network.bytesPerSecond};
    if(n){
      await press('KeyN');await page.locator('#leave').click();
      await until(s=>s.network.role==='solo',6000,'clean departure');
      assert.equal((await page.evaluate(()=>window.pagesEscortAudit())).live,0);
      assert.equal(await page.locator('iframe').count(),0);
    }
    step='requests';
    await checkNetwork();
    report.complete=true;
    report.passed=accepts(report);

    return report;
  }catch(error){
    // Keep incomplete stages distinct from successful runs that missed the target.
    report.complete=false;
    report.failedStep=step;
    report.reason=error.code==='ERR_ASSERTION'?'assertion':String(error.message).startsWith('Time limit')?'timeout':'browser';
    console.warn('Incomplete stage',n,step,report.reason);
    return report;
  }finally{
    await browser.close();
  }
}
