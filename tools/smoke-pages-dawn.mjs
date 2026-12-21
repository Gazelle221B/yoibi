// Sail a full night with escorts, then deliver the first cargo alone on the next
// chart. One press of G per night, no clock, save or game state overrides.
import assert from 'node:assert/strict';
import { mkdir, writeFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { openHarbour, verifyFleetAwards } from './pages-escort-fixture.mjs';

const base=new URL(process.argv[2]??'https://gazelle221b.github.io/yoibi/');
const seed=Number(process.env.YOIBI_CHART??2026);
assert.ok(Number.isInteger(seed)&&seed>=0&&seed<=0xffffffff);
const output=process.env.YOIBI_EVIDENCE?resolve(process.env.YOIBI_EVIDENCE):null;
if(output)await mkdir(output);
const started=Date.now(),deadline=started+70*60*1000;
const {browser,page,press,state,shot,ready,until,checkNetwork}=
  await openHarbour(base,output,{width:1920,height:1080});
const report={passed:false,browser:browser.version(),seed,events:[]};
// The game clock and the neighbours can advance before the local download
// finishes. Record only the three expected filenames and their load times.
const songs=new Set(),requests=new Map();
report.audio=[];
page.on('request',request=>{
  const name=new URL(request.url()).pathname.split('/').at(-1);
  if(!['count.ogg','dawn.ogg','morn.ogg'].includes(name))return;
  const row={name,startMs:Date.now()-started};
  requests.set(request,row);report.audio.push(row);
});
page.on('response',response=>{
  const row=requests.get(response.request());
  if(row)row.status=response.status();
});
for(const kind of ['requestfinished','requestfailed']){
  page.on(kind,request=>{
    const row=requests.get(request);
    if(!row)return;
    requests.delete(request);
    row.elapsedMs=Date.now()-started-row.startMs;
    row.complete=kind==='requestfinished'&&row.status===200;
    if(row.complete)songs.add(row.name);
  });
}
function log(name,s) {
  const p=s.position,n=s.network;
  const gaps=/途切れ (\d+)/.exec(s.sound);
  const row={name,elapsedSeconds:Math.round((Date.now()-started)/1000),tick:p[9],seed:p[10],voyages:p[8],
    banked:p[15],lamps:p[16],losses:p[13],kills:p[14],dawnTick:p[26],links:n.links,
    chorus:n.chorus,track:p[11]+1,bonus:n.bonus,records:n.count,latestSignatures:n.verified,bufferDrains:gaps?Number(gaps[1]):null};
  report.events.push(row);
  console.log(JSON.stringify(row));
}
const together=(s,id)=>s.position[11]===id&&s.position[12]>1.5&&s.network.chorus===3&&
  s.page==='Sail'&&s.output==='running'&&s.metrics[11]===1;
const readySong=(s,filename)=>songs.has(filename)&&/曲 [1-3].*声 14\/14/.test(s.sound)&&
  !s.sound.includes('読めない音');
try{
  const url=new URL(base);
  url.search='?instrument=on&workers=4&seed='+seed;
  await page.goto(url.href,{waitUntil:'domcontentloaded',timeout:90000});
  await ready();
  const first=await state();
  report.gpu=await page.evaluate(()=>window.pagesGpu.adapter);
  assert.equal(report.gpu?.isFallback,false);
  assert.deepEqual([first.width,first.height,first.isolated,first.metrics[10]],[1920,1080,true,4]);
  assert.deepEqual([first.position[10],first.resumed,first.position[15],first.position[16]],[seed,false,0,0]);
  await press('KeyS');await press('KeyS');await press('KeyN');await page.locator('#escort').click();
  await until(s=>s.network.escorts===3&&s.network.neighbors===3,60000,'three escorts');
  await press('KeyH');
  let horn=Date.now();
  const start=await until(s=>s.network.links===3&&s.network.verifiedShips===3,15000,'signed horns');
  assert.deepEqual(start.network.seats,[0]);
  log('linked',start);
  await press('KeyG');
  let counting=false,theme=false,ending=false,ports=0,attempts=0,nextSong=0;
  let lastLinks=start.network.links,dawnPending=0;
  while(Date.now()<deadline){
    const s=await state(),p=s.position,n=s.network;
    assert.equal(n.role,'captain');assert.equal(n.escorts,3);
    const dawn=p[26]>0;
    if(n.links!==lastLinks){
      log(n.links===3?'rejoined':'formation-change',s);
      lastLinks=n.links;
    }
    if(p[8]>ports){
      assert.equal(p[8],++ports);
      const signed=await until(x=>x.network.count===ports&&x.network.verified===1,12000,'signed return');
      log('port',signed);
    }
    if(!counting&&p[15]>=6&&together(s,12)&&readySong(s,'count.ogg')){
      counting=true;log('count',s);await shot('count');
    }
    if(!theme&&dawn&&p[11]===3){
      theme=true;log('theme',s);await shot('twenty');
    }
    if(theme&&dawn&&together(s,13)){
      if(readySong(s,'dawn.ogg')){
        ending=true;log('dawn-song',s);await shot('dawn');break;
      }
      if(!dawnPending){dawnPending=Date.now();log('dawn-loading',s);}
    }
    if(dawnPending&&Date.now()-dawnPending>45000)break;
    if(n.links<3&&n.neighbors===3&&Date.now()-horn>(dawn||p[11]===12?7000:25000)){
      await press('KeyH');horn=Date.now();log('recall',s);
    }
    // Wait for the unlock, then use the ordinary at-sea rotation. The final
    // celebration and instrumental must both start without any song input.
    if(!dawn&&!counting&&p[15]>=6&&Date.now()>=nextSong){
      if(p[11]!==12){
        assert.ok(attempts++<30,'Counting song missing from rotation');
        await press('KeyX');await page.waitForTimeout(750);await press('KeyB');
      }
      nextSong=Date.now()+10000;
    }
    await page.waitForTimeout(1000);
  }
  assert.ok(theme,'Missing dawn before deadline');
  const saved=await state();
  assert.ok(saved.position[15]>=20&&saved.position[16]===20&&saved.position[26]>0);
  assert.equal(saved.network.count,ports);
  // Arrival acknowledgements and ledger signatures are independent. Let
  // the final theme play out before checking the total for all three ships.
  await press('KeyK');await page.waitForTimeout(2000);
  const atSave=await state();log('save',atSave);
  await page.reload({waitUntil:'domcontentloaded',timeout:90000});await ready();
  const r=await until(s=>s.network.count===ports&&s.network.verified===1,20000,'restored signed ledger');
  assert.equal(r.resumed,true);
  for(const index of [8,10,15,16,26])assert.equal(r.position[index],saved.position[index]);
  assert.deepEqual([r.network.role,r.network.escorts,r.network.links],['solo',0,0]);
  assert.equal(r.network.bonus,0,'Fleet score belongs to the departed formation');
  assert.equal(await page.locator('iframe').count(),0);
  log('restored',r);
  // The new evening must change the chart, without erasing old deliveries or signatures.
  await page.keyboard.down('KeyE');
  let dusk;
  try{dusk=await until(s=>s.position[10]!==seed,7000,'next chart at the harbour');}
  finally{await page.keyboard.up('KeyE');}
  assert.deepEqual([dusk.position[16],dusk.position[17],dusk.position[26]],[0,0,0]);
  for(const index of [8,15])assert.equal(dusk.position[index],saved.position[index]);
  assert.equal(dusk.network.count,ports);
  assert.equal(dusk.network.verified,1);
  assert.equal(dusk.position[10],(Math.imul(seed,1664525)+1013904223)>>>0);
  log('next-evening',dusk);
  // A reload must use the newly saved chart even though the URL still has
  // the seed of the previous night. Verify that the first new delivery adds
  // a fresh entry in the same signed ledger.
  await press('KeyK');await page.waitForTimeout(1800);
  await page.reload({waitUntil:'domcontentloaded',timeout:90000});await ready();
  const again=await until(s=>s.network.count===ports&&s.network.verified===1,20000,'restored next evening');
  assert.equal(again.resumed,true);assert.equal(again.network.role,'solo');
  for(const index of [8,10,15,16,17,26])assert.equal(again.position[index],dusk.position[index]);
  log('restored-next',again);
  await press('KeyG');
  const more=await until(s=>s.position[8]===ports+1&&s.network.count===ports+1&&s.network.verified===1,
    360000,'first signed delivery on new chart');
  assert.equal(more.position[10],dusk.position[10]);
  assert.ok(more.position[16]>=1&&more.position[16]<=4);
  assert.equal(more.position[15],dusk.position[15]+more.position[16]);
  assert.deepEqual([more.network.role,more.network.escorts,more.network.bonus],['solo',0,0]);
  log('next-port',more);
  await checkNetwork();
  assert.deepEqual([atSave.network.links,atSave.network.verifiedShips],[3,3]);
  verifyFleetAwards(report.events);
  assert.ok(counting&&ending,'Both ACE Music tracks must load and be shared');
  assert.deepEqual([...songs].sort(),['count.ogg','dawn.ogg','morn.ogg']);
  report.passed=true;
}finally{
  try{
    if(output)await writeFile(join(output,'dawn.json'),JSON.stringify(report,null,2)+'\n',{flag:'wx'});
  }finally{await browser.close();}
}
