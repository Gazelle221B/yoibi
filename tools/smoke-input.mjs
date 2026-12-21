// Direct selection on the same WebGPU chart, songbook and settings pages.
import assert from 'node:assert/strict';
import { fixture } from './browser-fixture.mjs';
const lab=await fixture();
try{
  for(const [name,w,h,touch] of [['mouse',1600,900,false],['touch',960,540,true]]){
    const {ctx,page,state,press,shot}=await lab.player(name,{w,h,touch});
    const select=async (x,y)=>{
      const p=[x*w/1600,y*h/900];
      if(touch)await page.touchscreen.tap(...p);
      else await page.mouse.click(...p);
      await page.waitForTimeout(90);
    };
    const wait=async name=>{
      await page.waitForFunction(n=>window.observeYoibi().page===n,name,{timeout:4000});
      await page.waitForTimeout(80);
    };
    if(touch){
      const actions=await page.locator('#touch [data-key]').evaluateAll(nodes=>nodes.map(n=>n.dataset.key));
      assert.equal(new Set(actions).size,actions.length,'Duplicate touch controls');
      assert.ok(actions.includes('KeyH')&&actions.includes('KeyF'));
      await page.locator('#touch [data-key=KeyM]').tap();
    }
    else await press('KeyM');
    await wait('Chart');
    await select(331,412);
    await shot('map');await select(315,754);await wait('Sail');
    if(touch)await page.locator('#touch [data-key=KeyT]').tap();
    else await press('KeyT');
    await wait('Tavern');
    const pick=async n=>{
      await select(1100,258+32*(n-1));
      assert.equal((await state()).position[11],n-1,'Preview song '+n);
      assert.equal(await page.locator('#ace').isVisible(),true,'Credit for song '+n);
    };
    await pick(2);
    await select(1170,782);
    await pick(12);await pick(15);await pick(14);await pick(13);
    await select(360,780);await shot('song');
    await select(1420,782);await wait('Sail');
    await press('Escape');await wait('Pause');await select(1005,429);await wait('Options');
    await select(1362,282);
    await select(1090,438);
    await shot('options');await select(905,772);await wait('Sail');
    await press('KeyV');await press('KeyV');
    await page.waitForTimeout(680);
    await shot('helm');
    await ctx.close();
    console.log(name,'chart, preview, beat, pause, settings and helm passed');
  }
  assert.deepEqual(lab.errors,[]);
}finally{await lab.close();}
