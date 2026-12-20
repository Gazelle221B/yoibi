// A single user, three autonomous captains. Exercise the unmodified game UI,
// live channels and signature path. No injected positions, clocks or events.
import assert from 'node:assert/strict';
import { writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { fixture } from './browser-fixture.mjs';

const lab=await fixture();
let player;
try {
  player=await lab.player('escort',{w:1920,h:1080,q:'height=1080&workers=4'});
  const {page,press,state,shot}=player;
  const companion=lab.origin.replace('127.0.0.1','localhost');
  const read=async()=>await state();
  async function until(test,timeout,what){
    const start=performance.now();
    while(performance.now()-start<timeout){
      const s=await read();
      if(test(s))return s;
      await page.waitForTimeout(160);
    }
    throw Error('Time limit on '+what);
  }
  await page.context().route('**/*',route=>{
    const u=new URL(route.request().url());
    return [lab.origin,companion].includes(u.origin)||['data:','blob:'].includes(u.protocol)
      ?route.continue():route.abort();
  });
  await page.addInitScript(()=>{
    const pcs=new Set();
    const State=window.RTCPeerConnection;
    window.RTCPeerConnection=class extends State {
      constructor(config){
        super(config);
        pcs.add(this);
        this.addEventListener('connectionstatechange',()=>{if(this.connectionState==='closed')pcs.delete(this);});
      }
    };
    window.countLive=()=>[...pcs].filter(pc=>pc.connectionState==='connected').length;
  });
  const ready=await read();
  assert.equal(ready.isolated,true);
  assert.deepEqual([ready.width,ready.height],[1920,1080]);
  assert.equal(ready.network.role,'solo');
  await press('KeyN');
  await page.locator('#escort').waitFor({state:'visible'});
  await shot('wharf');
  const start=performance.now();
  await page.locator('#escort').click();
  await until(s=>s.network.escorts===3&&s.network.neighbors===3,40000,'vessels');
  await page.waitForTimeout(2600);
  await shot('call');
  await press('KeyH');
  const linked=await until(s=>s.network.links===3,12000,'signed horns');
  const linkedMs=Math.round(performance.now()-start);
  assert.ok(linkedMs<=90000);
  assert.deepEqual(linked.network.seats,[0]);
  assert.equal(linked.network.verifiedShips,3);
  assert.ok(linked.network.bytesPerSecond>0);
  const frames=page.frames().filter(f=>f.url()===companion+'/companion.html');
  assert.equal(frames.length,3);
  for(const frame of frames) {
    const {live,books}=await frame.evaluate(async()=>({
      live:window.countLive(),books:(await indexedDB.databases()).filter(d=>d.name?.startsWith('yoibi')).length,
    }));
    assert.ok(live>0);assert.equal(books,0);
  }
  console.log('linked in',linkedMs,'ms, all three isolated captains online');
  await shot('linked');
  if(linked.position[11]>=0)await press('KeyX');
  await press('KeyT');await press('Digit1');await press('Enter');await press('KeyT');await press('KeyB');
  await until(s=>s.position[25]===1,9000,'fleet chorus');
  await press('KeyG');
  await page.evaluate(()=>{
    let last=0,actual=0;
    const frames=[],callback=[];
    window.samples={frames,callback,stop:false};
    function next(t){
      const now=performance.now();
      if(last){frames.push(t-last);callback.push(now-actual);}
      last=t;actual=now;
      if(!window.samples.stop)requestAnimationFrame(next);
    }
    requestAnimationFrame(next);
  });
  await until(s=>s.position[4]>0,80000,'lamp recovered');
  await shot('loaded');
  const bank=await until(s=>s.position[8]>0&&s.network.bonus>=150&&s.network.verified===1,120000,'signed bank and three acknowledgements');
  const samples=await page.evaluate(()=>{window.samples.stop=true;return window.samples;});
  const dist=a=>{
    a.sort((a,b)=>a-b);
    const q=p=>Number(a[Math.ceil(a.length*p)-1].toFixed(3));
    return {count:a.length,p50:q(.5),p95:q(.95),p99:q(.99),max:q(1),over33ms:a.filter(t=>t>33.34).length};
  };
  const result={render:[bank.width,bank.height],workers:bank.metrics[10],humans:1,
    autonomousNodes:frames.length,linkedMs,links:bank.network.links,bonus:bank.network.bonus,
    onDeck:bank.network.seats.length,signatures:bank.network.verified,
    rAF_ms:dist(samples.frames),callback_ms:dist(samples.callback)};
  console.log(JSON.stringify(result));
  assert.equal(result.bonus,150);assert.equal(result.onDeck,1);assert.equal(result.links,3);
  await shot('bank');
  await press('KeyN');
  assert.equal(await page.locator('#copyFleet').isVisible(),false);
  assert.equal(await page.locator('#copyCrew').isVisible(),false);
  await page.locator('[data-tab=exhibit]').click();
  await page.waitForTimeout(500);await shot('metrics');
  await page.locator('[data-tab=crew]').click();
  await page.locator('#leave').click();
  await until(s=>s.network.role==='solo'&&s.network.escorts===0&&s.network.links===0,3000,'disembark');
  // Cross-site subframes report their final CDP detach asynchronously.
  // Check the DOM immediately and allow up to 2 s for process teardown.
  assert.equal(await page.locator('iframe').count(),0);
  const detachedAt=performance.now();
  while(page.frames().length!==1 && performance.now()-detachedAt<2000)await page.waitForTimeout(30);
  assert.equal(page.frames().length,1);
  result.detachWaitMs=Math.round(performance.now()-detachedAt);
  await page.locator('#escort').click();
  await until(s=>s.network.neighbors===3,40000,'second launch');
  await page.reload();await player.ready();await page.waitForTimeout(1400);
  assert.equal((await read()).network.role,'solo');
  assert.equal(page.frames().length,1);
  assert.deepEqual(lab.errors,[]);
  await writeFile(join(lab.results,'escort-results.json'),JSON.stringify(result,null,2)+'\n');
  console.log('verified restart, no orphaned frames or resumed escort invitation');
} catch(e) {
  if(player){
    console.error((await player.state().catch(()=>({}))).network,await player.page.locator('#notice').textContent().catch(()=>''));
    await player.shot('failed').catch(()=>{});
  }
  throw e;
} finally { await lab.close(); }
