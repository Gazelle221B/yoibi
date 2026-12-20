// Exercise the invitation exactly as copied in another window of one profile.
// The invite and signing identities stay in the ephemeral browser.
import assert from 'node:assert/strict';
import { fixture } from './browser-fixture.mjs';
const lab=await fixture();
try{
  const captain=await lab.player('invite',{w:1152,h:648,q:'workers=2&height=540'});
  await captain.press('KeyS');await captain.press('KeyS');await captain.press('KeyN');
  const page=captain.page;
  await page.locator('#create').click();
  await page.locator('#copyCrew').waitFor({state:'visible',timeout:25000});
  for(const kind of ['copyFleet','copyCrew']){
    await page.evaluate(()=>{window.testInvite='';});
    await page.locator('#'+kind).click();
    await page.waitForFunction(()=>window.testInvite&&document.querySelector('#notice').textContent.includes('この PC 専用'));
    assert.ok(await page.evaluate(()=>!new URL(window.testInvite).search && new URL(window.testInvite).origin===location.origin));
  }
  await captain.shot('copied');
  const openInvite=async()=>{
    const other=await captain.ctx.newPage();
    other.on('pageerror',()=>lab.errors.push('Second window error'));
    const url=await page.evaluate(()=>window.testInvite);
    // Do not echo the private URL even if navigation fails.
    try { await other.goto(url); } catch {throw Error('Local navigation failed');}
    await other.waitForFunction(()=>!location.hash && document.querySelector('#loading').hidden,undefined,{timeout:35000});
    return other;
  };
  const guest=await openInvite();
  await page.waitForFunction(()=>window.observeYoibi().network.seats.length===2,undefined,{timeout:30000});
  await guest.waitForFunction(()=>document.querySelector('#berth').textContent.includes('砲手として'),undefined,{timeout:8000});
  await guest.keyboard.press('KeyN');
  await guest.locator('#leave').click();
  await guest.close();
  await page.waitForFunction(()=>window.observeYoibi().network.seats.length===1,undefined,{timeout:22000});
  await page.locator('#leave').click();
  assert.equal((await captain.state()).network.role,'solo');
  // A stale invitation must explain the limited reach of the bundled relay.
  const late=await openInvite();
  await late.waitForFunction(()=>document.querySelector('#notice').textContent.includes('付属の中継は同じ PC 内専用'),undefined,{timeout:42000});
  await late.keyboard.press('KeyN');
  await late.locator('#leave').click();
  assert.equal(lab.errors.length,0);
  console.log('Both local invitations labelled, second window boarded and left, stale link explained');
} finally {await lab.close();}
