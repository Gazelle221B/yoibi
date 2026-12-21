// One new headless browser for each observation. Use the same controls,
// host restrictions, camera dimensions, and network checks in both tests.
import assert from 'node:assert/strict';
import { mkdtemp } from 'node:fs/promises';
import { join } from 'node:path';
import { tmpdir } from 'node:os';
import { chromium } from 'playwright-core';
import { measurePageGpu } from './pages-gpu.mjs';

// Only linked neighbours can acknowledge a delivery. An acknowledgement can
// follow the captain's ledger signature, but must arrive before the next port.
// This checks a settled recording, never a prediction from the initial fleet.
export function verifyFleetAwards(events) {
  const returns=events.filter(e=>e.name==='port');
  const save=events.find(e=>e.name==='save');
  assert.ok(returns.length&&save,'Need both a return and a closing score');
  let points=0;
  for(const [i,{links,bonus,voyages}] of returns.entries()){
    assert.equal(voyages,i+1);
    assert.ok(Number.isInteger(links)&&links>=0&&links<=3);
    assert.ok(bonus>=points&&bonus%50===0,'Missing or fractional prior award');
    points+=links*50;
    assert.ok(bonus<=points,'Award for an unlinked escort');
  }
  assert.ok(points>0,'No linked deliveries');
  assert.equal(save.voyages,returns.length);
  assert.equal(save.bonus,points,'One award per linked ship at each return');
  return points;
}

// Run the watchdog outside the renderer. If a hidden or stalled page stops
// requesting frames, the caller can still close it and save the failed stage.
export async function sampleWithin(observation,limitMs) {
  let timer;
  try{
    return await Promise.race([observation,new Promise((_,reject)=>{
      timer=setTimeout(()=>reject(Error('Time limit on foreground sample')),limitMs);
    })]);
  }finally{clearTimeout(timer);}
}

export async function openHarbour(base,output,viewport={width:1366,height:768}) {
  assert.ok(!base.username&&!base.password&&!base.search&&!base.hash);
  assert.equal(base.pathname,'/yoibi/');
  assert.ok(base.origin==='https://gazelle221b.github.io'||
    (base.protocol==='http:'&&base.hostname==='127.0.0.1'&&base.port));
  const profile=await mkdtemp(join(tmpdir(),'yoibi-pages-escort-'));
  const browser=await chromium.launch({headless:true,
    channel:process.env.YOIBI_CHROME?undefined:'chrome',executablePath:process.env.YOIBI_CHROME||undefined,
    env:{...process.env,TEMP:profile,TMP:profile,TMPDIR:profile,XDG_CACHE_HOME:profile},
    args:['--disable-background-networking','--disable-component-update','--no-first-run',
      '--disable-sync','--no-default-browser-check','--disable-extensions','--disable-breakpad',
      '--disable-crash-reporter','--disable-default-apps','--no-proxy-server',
      '--disk-cache-dir='+join(profile,'cache'),'--crash-dumps-dir='+join(profile,'dumps'),
      '--enable-gpu','--use-angle=d3d11']});
  const failures=[],rejected=[],interrupted=new Set();
  const within=raw=>{const u=new URL(raw);return ['data:','blob:'].includes(u.protocol)||
    (u.origin===base.origin&&u.pathname.startsWith(base.pathname));};
  try{
    const context=await browser.newContext({viewport,locale:'ja-JP'});
    await context.route('**/*',route=>{
      if(within(route.request().url()))return route.continue();
      rejected.push('request outside project');return route.abort();
    });
    context.on('request',r=>{if(!within(r.url()))rejected.push('request outside project');});
    context.on('response',r=>{if(r.status()>=400)failures.push('HTTP '+r.status()+' '+new URL(r.url()).pathname);});
    context.on('requestfailed',r=>{
      const u=new URL(r.url());
      if(within(u.href)&&r.failure()?.errorText==='net::ERR_ABORTED'&&
        /^\/yoibi\/(mark\.svg|pages\.css|assets\/(songs\/[a-z]+\.ogg|plates\/book\.mp4|[a-z]+\.woff2))$/.test(u.pathname)){
        interrupted.add(u.pathname);return;
      }
      failures.push('request failed '+u.pathname);
    });
    await context.addInitScript(measurePageGpu);
    // Observe every realm before its modules load. Never alter positions or time.
    await context.addInitScript(()=>{
      const pcs=new Set();let sockets=0,iceServers=0;
      const NativeRTC=globalThis.RTCPeerConnection,NativeSocket=globalThis.WebSocket;
      if(NativeSocket)globalThis.WebSocket=class extends NativeSocket{
        constructor(...args){sockets++;super(...args);}
      };
      if(NativeRTC)globalThis.RTCPeerConnection=class extends NativeRTC{
        constructor(config,...rest){
          super(config,...rest);pcs.add(this);
          iceServers+=config?.iceServers?.length??0;
        }
        setConfiguration(config){
          iceServers+=config?.iceServers?.length??0;
          return super.setConfiguration(config);
        }
      };
      Object.defineProperty(window,'pagesEscortAudit',{value:async()=>{
        const pairs=[];let connected=0,live=0;
        for(const pc of pcs){
          if(pc.connectionState==='closed')continue;
          live++;if(pc.connectionState==='connected')connected++;
          const stats=await pc.getStats();
          const selected=new Set();
          for(const row of stats.values())if(row.type==='transport'&&row.selectedCandidatePairId)selected.add(row.selectedCandidatePairId);
          for(const row of stats.values())if(row.type==='candidate-pair'&&row.state==='succeeded'&&
            (selected.size?selected.has(row.id):row.selected||row.nominated)){
            const a=stats.get(row.localCandidateId),b=stats.get(row.remoteCandidateId);
            pairs.push({local:a?.candidateType,remote:b?.candidateType});
          }
        }
        return {sockets,iceServers,connected,live,pairs};
      }});
    });
    const page=await context.newPage();
    page.on('websocket',()=>failures.push('native WebSocket opened'));
    page.on('pageerror',()=>failures.push('page exception'));
    page.on('console',m=>{if(m.type()==='error')failures.push('browser console error');});
    const press=key=>page.keyboard.press(key);
    const state=()=>page.evaluate(()=>window.observeYoibi());
    const shot=name=>output?page.screenshot({path:join(output,name+'.png')}):Promise.resolve();
    const ready=async()=>{
      await page.waitForFunction(()=>window.observeYoibi?.().frame>10||
        document.querySelector('#retry')?.hidden===false,undefined,{timeout:120000});
      assert.equal(await page.locator('#retry').isVisible(),false,'Pages startup');
    };
    const until=async(test,timeout,label)=>{
      const end=Date.now()+timeout;
      while(Date.now()<end){const s=await state();if(test(s))return s;await page.waitForTimeout(160);}
      const s=await state(),{links,neighbors,chorus,nearbySingers,verifiedShips,bonus}=s.network;
      throw Error('Time limit on '+label+' '+JSON.stringify({page:s.page,song:s.position[11],links,neighbors,chorus,nearbySingers,verifiedShips,bonus}));
    };
    const checkNetwork=async()=>{
      for(const path of interrupted){
        const r=await context.request.get(new URL(path,base).href);
        assert.equal(r.status(),200);assert.ok((await r.body()).length>0);
      }
      assert.deepEqual(failures,[]);assert.deepEqual(rejected,[]);
    };
    return {browser,page,press,state,shot,ready,until,checkNetwork};
  }catch(error){
    await browser.close();
    throw error;
  }
}
