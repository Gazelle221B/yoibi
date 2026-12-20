// Real local WebRTC recovery through the shipped UI, in disposable profiles.
import assert from 'node:assert/strict';
import { readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { fixture } from './browser-fixture.mjs';
const lab=await fixture(), players=[], proof={};
const pause=ms=>new Promise(resolve=>setTimeout(resolve,ms));
async function until(test,timeout,label){
  const end=Date.now()+timeout;
  do {if(await test())return;await pause(250);}while(Date.now()<end);
  throw Error('Timeout: '+label);
}
async function panel(p){if(!await p.page.locator('#wharf').evaluate(e=>e.open))await p.press('KeyN');}
async function copy(p){
  await panel(p);await p.page.locator('#copyCrew').click();
  return p.page.evaluate(()=>window.testInvite);
}
async function board(p,invite){
  await panel(p);await p.page.locator('#invite').fill(invite);await p.page.locator('#join').click();
}
async function solo(p){
  await p.page.locator('#sea').focus();await p.press('KeyS');await p.press('KeyS');
}
async function journal(p){await panel(p);await p.page.locator('[data-tab=journal]').click();}
const code='disposable-playtest-only-42';
try{
  const captain=await lab.player('recovery-captain',{w:960,h:540,q:'workers=2&height=405'});players.push(captain);
  await solo(captain);await panel(captain);await captain.page.locator('#create').click();
  await captain.page.locator('#copyCrew').waitFor({state:'visible',timeout:25000});
  const invite=await copy(captain);await captain.press('Escape');
  const guest=await lab.player('recovery-guest',{w:960,h:540,q:'workers=2&height=405&seed=7391'});players.push(guest);
  await solo(guest);
  // Make a recognisable home world, including a persistent dimmed-lamps setting.
  await guest.press('KeyL');await until(async()=>(await guest.state()).position[6]===1,5000,'dim home lights');const home=(await guest.state()).position;
  assert.equal(home[10],7391);assert.equal(home[6],1);
  await board(guest,invite);
  await until(async()=>{const s=await guest.state();return s.network.connected&&s.network.seats.length===2&&s.position[10]===2026;},35000,'guest joins captain');
  proof.joined=true;console.log('RECOVERY joined');
  // A real arrival supplies signed content for the vault test.
  await captain.press('KeyG');
  await until(async()=>{const s=await captain.state();return s.network.count>=1&&s.network.verified===2;},180000,'signed arrival');
  await until(async()=>(await guest.state()).network.verified===2,12000,'guest stores signed arrival');
  console.log('RECOVERY signed');await captain.press('KeyG');await captain.press('KeyS');await captain.press('KeyS');
  const saved=(await captain.state()).position;
  await captain.page.reload();await captain.ready();
  await until(async()=>{const a=await captain.state(),b=await guest.state();return a.network.connected&&b.network.connected&&a.network.seats.length===2&&b.network.seats.length===2&&b.position[9]>saved[9];},45000,'captain reload and guest reconnect');
  assert.ok((await captain.state()).position[8]>=1);
  console.log('RECOVERY reconnected');proof.reload={banks:(await captain.state()).position[8],seats:(await guest.state()).network.seats};
  await panel(guest);await guest.page.locator('#leave').click();
  await until(async()=>(await guest.state()).network.role==='solo',10000,'manual leave');
  const restored=(await guest.state()).position;
  assert.equal(restored[10],home[10]);assert.equal(restored[6],home[6]);
  assert.equal(restored[8],home[8]);assert.ok(restored[15]>=1);
  assert.ok(restored[9]<home[9]+600,'home simulation was parked');
  proof.homeRestored={seed:restored[10],dimmed:restored[6],unlocks:restored[15]};
  await journal(guest);
  const identity=await guest.page.locator('#identity').textContent();
  const before=await guest.page.locator('#ledger').textContent();
  await guest.page.locator('#code').fill(code);
  const downloading=guest.page.waitForEvent('download');await guest.page.locator('#backup').click();
  const download=await downloading;const vault=joinPath('recovery-original.vault');
  await download.saveAs(vault);const bytes=await readFile(vault);
  assert.ok(bytes.length>100);assert.equal(await guest.page.locator('#code').inputValue(),'');
  async function restore(pass,path,expected){
    await guest.press('Escape');await journal(guest);
    await guest.page.locator('#code').fill(pass);await guest.page.locator('#vault').setInputFiles(path);
    await until(async()=>expected.test(await guest.page.locator('#notice').textContent()),12000,'vault result');
    assert.equal(await guest.page.locator('#ledger').textContent(),before);
    assert.equal(await guest.page.locator('#identity').textContent(),identity);
  }
  await restore('incorrect-playtest-code',vault,/合言葉または/);
  const broken=joinPath('recovery-corrupt.vault');const corrupt=Buffer.from(bytes);corrupt[Math.floor(corrupt.length/2)]^=128;await writeFile(broken,corrupt);
  await restore(code,broken,/合言葉または/);
  // Clear the prior notice so a stale result cannot satisfy this check.
  await guest.page.locator('#code').fill(code);
  await guest.page.locator('#vault').setInputFiles(vault);
  await until(async()=>/件の署名を確認/.test(await guest.page.locator('#notice').textContent()),12000,'valid vault result');
  assert.equal(await guest.page.locator('#ledger').textContent(),before);
  assert.equal(await guest.page.locator('#identity').textContent(),identity);
  proof.vault={bytes:bytes.length,wrongPasswordPreserved:true,corruptPreserved:true,validImport:true};
  await guest.shot('restored');assert.equal(lab.errors.length,0);
  console.log('RECOVERY',JSON.stringify(proof));
  await writeFile(joinPath('recovery-results.json'),JSON.stringify(proof,null,2)+'\n');
}catch(error){
  console.error('RECOVERY partial',JSON.stringify(proof));
  for(const p of players){console.error('state',JSON.stringify(await p.state()));console.error('notice',await p.page.locator('#notice').textContent());await p.shot('failure');}
  throw error;
}finally{await lab.close();}
function joinPath(name){return join(lab.results,name);}
