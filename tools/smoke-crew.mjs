// Five independent WebGPU worlds. Test only through player controls and the
// same UI a crew member gets, using the local relay and real browser WebRTC.
import assert from 'node:assert/strict';
import { writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { fixture } from './browser-fixture.mjs';
const lab=await fixture(),players=[];
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const roleNames=['port','starboard','keeper'];
const trips=Number(process.env.YOIBI_TRIPS||1);
assert.ok(Number.isInteger(trips) && trips>=1);
const report={browser:lab.browser.version(),worlds:5,crew:4,otherShips:1,trips:[]};
const spawn=async (name,hash='')=>{
  const p=await lab.player(name,{w:960,h:540,q:'workers=2&height=405',hash});
  players.push({...p,name});return p;
};
async function copy(c,id){
  await c.page.locator('#'+id).click();
  const hash=await c.page.evaluate(()=>{const url=window.testInvite;window.testInvite='';return new URL(url).hash;});
  assert.ok(hash.startsWith('#yoibi='));return hash;
}
async function status(){
  for(const p of players){
    if(p.page.isClosed())continue;
    const s=await p.state(),n=s.network;
    console.log(p.name,'tick',s.position[9],'cargo',s.position[4],'banks',s.position[8],'crew',n.seats.join('-'),
      'seat',n.seat,'others',n.neighbors,'tide',s.position[20],'ship',s.position.slice(0,2).map(Math.round).join(','),'lights',n.links,'bonus',n.bonus,'records',n.count,'signed',n.verified,
      'B/s',n.bytesPerSecond,'lag',s.metrics[12].toFixed(3),'fps',s.metrics[0].toFixed(1));
  }
}
async function until(test,ms,what){
  const start=performance.now();
  do{
    const all=await Promise.all(players.map(p=>p.state()));
    if (test(all))return all;
    await sleep(300);
  }while(performance.now()-start<ms);
  throw Error('Timeout: '+what);
}
try{
  const c=await spawn('captain');
  await c.press('KeyS');await c.press('KeyS');await c.press('KeyN');
  await c.page.locator('#create').click();
  await c.page.locator('#copyCrew').waitFor({state:'visible',timeout:19000});
  const aboard=await copy(c,'copyCrew'), flotilla=await copy(c,'copyFleet');
  assert.equal(flotilla.includes('deck='),false);
  await c.press('Escape');
  const members=await Promise.all(roleNames.map(n=>spawn(n,aboard)));
  await until(s=>s.every(v=>v.network.seats.length===4&&v.network.received>3),37000,'four on deck');
  // Preview both appended track IDs across the captain's real snapshots.
  // The three guests have fresh saves, so the six-light song is still locked.
  await c.press('KeyT');
  await c.press('F10');
  await c.press('Digit1');
  report.encore=[];
  for (const track of [13,12]) {
    await c.press('ArrowUp');await c.press('Enter');
    const shared=await until(states=>states.every(s=>s.position[11]===track && s.position[12]>0.8),
      15000,'four seats receive song '+(track+1));
    report.encore.push({song:track+1,seats:shared.length});
  }
  await c.press('KeyT');
  await until(states=>states.every(s=>s.position[11]===-1),10000,'crew leaves the songbook');
  const r=await spawn('visitor',flotilla);
  await until(s=>s.at(-1).network.connected,25000,'visitor launches');
  await r.press('KeyS');await r.press('KeyS');
  await until(s=>s.every(v=>v.network.neighbors===1),35000,'another ship');
  const here=(await c.state()).position,there=(await r.state()).position;
  assert.ok(Math.hypot(here[0]-there[0],here[1]-there[1])>=10,'separate berths');
  await c.press('KeyH');await sleep(650);await r.press('KeyH');
  const ring=await until(s=>s.every(v=>v.network.links===1),9000,'mutual signal');
  report.shipsLinked=[ring[0].network.links,ring.at(-1).network.links];
  await status();
  await c.shot('linked');
  async function sameSong(p){
    if((await p.state()).position[11]>=0)await p.press('KeyX');
    await p.press('KeyT');await p.press('Digit1');await p.press('Enter');
    await p.press('KeyT');await p.press('KeyB');
  }
  await Promise.all([sameSong(c),sameSong(r)]);
  await until(s=>s[0].position[25]&&s.at(-1).position[25],8500,'flotilla chorus');
  const singers=await until(s=>s.slice(0,4).every(v=>v.position[11]===s[0].position[11]&&v.position[11]>=0),8000,'synchronised song');
  report.chorus=true;
  report.crewSong=singers[0].position[11]+1;
  await Promise.all(members.map(m=>m.press('KeyF')));
  await c.press('KeyF');
  const gun=(await Promise.all(members.map(async p=>({p,seat:(await p.state()).network.seat})))).find(a=>a.seat===1).p;
  await gun.page.mouse.down({button:'right'});await gun.page.mouse.move(428,257);await gun.page.mouse.down();
  await sleep(475);await gun.shot('action');await gun.page.mouse.up();await gun.page.mouse.up({button:'right'});
  await c.press('KeyN');await c.shot('roster');await c.press('Escape');
  await c.press('KeyG');
  // Keep the second ship in range without relying on shared simulation state.
  await r.press('KeyG');
  await until(s=>s.slice(0,4).every(v=>v.position[4]>=1),78000,'recover a light');
  await status();await c.shot('loaded');
  await until(s=>s.slice(0,4).every(v=>v.network.verified===4),123000,'countersign the same arrival');
  await until(s=>s.every(v=>v.position[8]>=1&&v.network.bonus>=50),35000,'both fleets get credit');
  await status();
  await c.press('KeyN');await c.page.locator('[data-tab=journal]').click();
  await sleep(400);await c.shot('signed');
  const result=await c.state();
  assert.ok(result.network.count>=1);
  await c.press('Escape');
  for(let turn=1;turn<=trips;turn++){
    const arrival=await until(s=>s.every(v=>v.position[8]>=turn&&v.network.count>=turn)&&s.slice(0,4).every(v=>v.network.verified===4),180000,'signed trip '+turn);
    const a=arrival[0].position,b=arrival.at(-1).position;
    assert.equal(a[20],b[20],'same tide');
    assert.deepEqual(a.slice(23,25),b.slice(23,25),'shared first station');
    const err=Math.hypot(a[21]-b[21],a[22]-b[22]);
    console.log('signed trip',turn,'tide',a[20],'storm distance',err.toFixed(3),'metres');
    assert.ok(err<10,'shared storm at return');
    report.trips.push({turn,tide:a[20],sameFirstStation:true,stormDifferenceM:+err.toFixed(3),
      proofs:arrival.slice(0,4).map(s=>s.network.verified),
      bonuses:[arrival[0].network.bonus,arrival.at(-1).network.bonus],
      records:arrival.map(s=>s.network.count)});
    await status();
  }
  await gun.press('KeyN');await gun.page.locator('#leave').click();
  await until(s=>s[0].network.seats.length===3,21000,'release a seat');
  const back=await gun.state();
  assert.ok(back.position[9]<600,'saved ship does not advance on guest time');
  assert.equal(back.position[8],0);
  assert.ok(back.position[15]>=1,'retained crew achievements');
  await status();assert.equal(lab.errors.length,0);
  report.seatsAfterDeparture=(await c.state()).network.seats.length;
  report.homePreserved=true;report.errors=lab.errors.length;
  await writeFile(join(lab.results,'crew-results.json'),JSON.stringify(report,null,2)+'\n');
} catch(e){
  await status();
  for(const p of players){await p.shot('failure');console.error(p.name,await p.page.locator('#notice').textContent());}
  throw e;
} finally {await lab.close();}
