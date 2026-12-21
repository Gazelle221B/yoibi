// First-party Pages escorts, exercised through the normal captain's controls.
// Run with the same Pages URL accepted by smoke-pages.mjs.
import assert from 'node:assert/strict';
import { mkdir, writeFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { openHarbour, sampleWithin } from './pages-escort-fixture.mjs';

const base=new URL(process.argv[2]??'https://gazelle221b.github.io/yoibi/');
const sampleMs=Number(process.env.YOIBI_SAMPLE_MS??8000);
assert.ok(Number.isInteger(sampleMs)&&sampleMs>=3000&&sampleMs<=120000);
const output=process.env.YOIBI_EVIDENCE?resolve(process.env.YOIBI_EVIDENCE):null;
if(output)await mkdir(output,{recursive:true});
const {browser,page,press,state,shot,ready,until,checkNetwork}=await openHarbour(base,output);
const report={browser:browser.version(),passed:false};
try{
  const inventory=()=>page.evaluate(async()=>{
    const opfs=[];
    for await (const [name,handle] of await navigator.storage.getDirectory()) opfs.push([name,handle.kind]);
    return {
      databases:(await indexedDB.databases()).map(d=>({name:d.name,version:d.version})).sort((a,b)=>a.name.localeCompare(b.name)),
      localKeys:Object.keys(localStorage).sort(),sessionKeys:Object.keys(sessionStorage).sort(),opfs:opfs.sort(),
    };
  });
  const measure=async()=>sampleWithin(page.evaluate(duration=>new Promise((resolve,reject)=>{
    const gaps=[];let first,last,startFrame,startSubmissions;
    const frame=t=>{try{sample(t);}catch(error){reject(error);}};
    const sample=t=>{
      if(first===undefined){
        first=t;startFrame=window.observeYoibi().frame;startSubmissions=window.pagesGpu.submissions;
      }else gaps.push(t-last);
      last=t;
      if(t-first<duration)return requestAnimationFrame(frame);
      gaps.sort((a,b)=>a-b);
      const q=p=>+gaps[Math.ceil(gaps.length*p)-1].toFixed(3);
      resolve({durationMs:+(t-first).toFixed(1),count:gaps.length,p50:q(.5),p95:q(.95),p99:q(.99),
        over33ms:gaps.filter(v=>v>33.34).length,frames:window.observeYoibi().frame-startFrame,
        submissions:window.pagesGpu.submissions-startSubmissions});
    };requestAnimationFrame(frame);
  }),sampleMs),sampleMs+15000);
  const url=new URL(base);url.search='?instrument=on&workers=4';
  await page.goto(url.href,{waitUntil:'domcontentloaded',timeout:90000});await ready();
  const initial=await state();
  assert.equal(initial.isolated,true);assert.equal(initial.network.role,'solo');
  assert.equal(initial.metrics[10],4);assert.deepEqual([initial.width,initial.height],[1366,768]);
  report.resolution=[initial.width,initial.height];report.workers=initial.metrics[10];
  report.gpu=await page.evaluate(()=>window.pagesGpu.adapter);
  assert.equal(report.gpu?.isFallback,false,'Hardware WebGPU required');
  await press('KeyS');await press('KeyS');
  report.rAF_ms={solo:await measure()};
  await press('KeyN');
  await page.locator('#escort').waitFor({state:'visible',timeout:15000});
  const before=await inventory(),records=initial.network.count;
  const start=Date.now();await page.locator('#escort').click();
  await until(s=>s.network.escorts===3&&s.network.neighbors===3,60000,'three escorts');
  const frames=page.frames().filter(f=>f.url()===new URL('companion.html',base).href);
  assert.equal(frames.length,3);assert.equal(await page.locator('iframe').count(),3);
  await press('KeyH');
  const linked=await until(s=>s.network.links===3&&s.network.verifiedShips===3,15000,'signed horns');
  assert.deepEqual(linked.network.seats,[0]);assert.ok(linked.network.bytesPerSecond>0);
  report.linkedMs=Date.now()-start;
  assert.equal(linked.network.count,records,'Starting escorts adds no logbook records');
  assert.deepEqual(await inventory(),before,'Escorts create no databases or storage keys');
  report.rAF_ms.escorts=await measure();
  for(const window of Object.values(report.rAF_ms)){
    assert.ok(window.frames>=window.count-1,'The game must advance throughout the sample');
    assert.ok(window.submissions>=window.frames-1,'Frames must reach the hardware queue');
  }
  const transport=[];
  for(const frame of [page.mainFrame(),...frames]){
    const a=await frame.evaluate(()=>window.pagesEscortAudit());
    assert.equal(a.sockets,0);assert.equal(a.iceServers,0);assert.ok(a.connected>0);
    assert.ok(a.pairs.length>0,'Selected ICE candidates must be measurable');
    for(const pair of a.pairs)assert.deepEqual(pair,{local:'host',remote:'host'});
    transport.push(a);
  }
  report.transport=transport;await shot('linked');
  await press('KeyX');await press('KeyT');await press('F10');await press('Digit1');
  report.shared=[];
  for(const id of [13,12]){
    await press('ArrowUp');await press('Enter');
    const s=await until(s=>s.position[11]===id&&s.position[12]>1.5&&s.network.chorus===3,
      15000,'all three escorts join song '+(id+1));
    assert.equal(s.network.nearbySingers,1,'Only the innermost ship starts within 160 m');
    report.shared.push({track:id+1,ships:s.network.chorus,within160m:s.network.nearbySingers});
  }
  await press('KeyT');await press('KeyB');
  await until(s=>s.position[25]===1&&s.network.chorus===3,12000,'three-ship chorus at sea');
  report.chorus=true;await press('KeyG');
  await until(s=>s.position[4]>0,90000,'lamp recovered');await shot('loaded');
  const bank=await until(s=>s.position[8]>initial.position[8]&&s.network.bonus>=150&&
    s.network.verified===1&&s.network.count===records+1,150000,'signed homecoming');
  assert.equal(bank.network.links,3);assert.deepEqual(bank.network.seats,[0]);
  report.homecoming={bonus:bank.network.bonus,signatures:bank.network.verified,records:bank.network.count-records};
  report.storage={databases:before.databases.length,keysBefore:before.localKeys.length,opfsRootEntries:before.opfs.length};
  const after=await inventory();assert.deepEqual(after.databases,before.databases,'Only the captain uses existing databases');
  assert.deepEqual(after.opfs,before.opfs,'No additional OPFS entries at homecoming');
  await shot('bank');await press('KeyN');
  assert.equal(await page.locator('#copyCrew').isVisible(),false);
  assert.equal(await page.locator('#copyFleet').isVisible(),false);
  await page.locator('#leave').click();
  await until(s=>s.network.role==='solo'&&s.network.escorts===0&&s.network.links===0,5000,'leave');
  await page.waitForFunction(()=>document.querySelectorAll('iframe').length===0);
  assert.equal((await page.evaluate(()=>window.pagesEscortAudit())).live,0);
  await press('Escape');await press('KeyK');await press('KeyN');
  await page.locator('#escort').click();
  await until(s=>s.network.neighbors===3,60000,'second launch');
  await page.addInitScript(()=>Object.defineProperty(window,'RTCPeerConnection',{value:undefined}));
  await page.reload({waitUntil:'domcontentloaded'});await ready();
  const restored=await state();assert.equal(restored.network.role,'solo');assert.equal(restored.network.escorts,0);
  assert.equal(await page.locator('iframe').count(),0);assert.equal(page.frames().length,1);
  assert.equal((await page.evaluate(()=>window.pagesEscortAudit())).live,0);
  await until(s=>s.network.count===bank.network.count,15000,'saved captain logbook');
  await press('KeyN');await page.locator('#escort').click();
  const message=page.locator('#notice');
  await message.filter({hasText:'WebRTC が必要'}).waitFor({timeout:5000});
  assert.equal((await state()).network.role,'solo');
  await page.locator('#radio summary').click();
  for(const url of ['ws://harbour.invalid/yoibi','wss://harbour.invalid/yoibi']){
    await page.locator('#relay').fill(url);
    await page.locator('#create').click();
    await message.filter({hasText:'wss を使ってください'}).waitFor({timeout:5000});
    assert.equal((await state()).network.role,'solo');
  }
  assert.equal(await page.locator('iframe').count(),0);
  assert.equal((await page.evaluate(()=>window.pagesEscortAudit())).sockets,0);
  const tick=(await state()).position[9];
  await press('Escape');await press('KeyS');
  await until(s=>s.position[9]>tick+10&&s.network.role==='solo',5000,'continue solo without RTC');
  report.recovery={soloAfterReload:true,ledgerRetained:true,soloWithoutRtc:true,reservedRelayRejected:true};
  await checkNetwork();
  report.passed=true;console.log(JSON.stringify(report));
}finally{
  if(output){
    await writeFile(join(output,'escort-results.json'),JSON.stringify(report,null,2)+'\n');
    if(!report.passed&&page)await page.screenshot({path:join(output,'failed.png')}).catch(()=>{});
  }
  await browser.close();
}
