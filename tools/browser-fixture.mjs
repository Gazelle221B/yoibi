// Launch an isolated browser entirely inside a disposable test profile. The
// game and ephemeral relay bind only to 127.0.0.1. Never use a real profile.
import { chromium } from 'playwright-core';
import { mkdir, mkdtemp } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { tmpdir } from 'node:os';
import { harbour } from './harbour.mjs';
export async function fixture(){
  const results=resolve(process.env.YOIBI_EVIDENCE || 'artifacts/browser');
  await mkdir(results,{recursive:true});
  const dir=await mkdtemp(join(tmpdir(),'yoibi-playtest-'));
  const app=await harbour({ folder:process.env.YOIBI_WEB_ROOT });
  const normalRtc=process.env.YOIBI_STOCK_RTC==='1';
  const normalTimers=normalRtc && process.env.YOIBI_FOREGROUND_TIMERS!=='1';
  const browser=await chromium.launch({
    // Exercise ordinary Chromium ICE discovery and cross-site timers on
    // opt-in. Playwright also injects background flags unless excluded here.
    ignoreDefaultArgs:normalTimers?['--disable-background-timer-throttling','--disable-renderer-backgrounding','--disable-backgrounding-occluded-windows']:[],
    headless:true,executablePath:process.env.YOIBI_CHROME||undefined,
    channel:process.env.YOIBI_CHROME?undefined:'chrome',
    env:{...process.env,TEMP:dir,TMP:dir,TMPDIR:dir,XDG_CACHE_HOME:dir},
    args:['--disable-background-networking','--disable-component-update','--no-first-run',
      '--disable-sync','--no-default-browser-check','--disable-extensions','--disable-breakpad',
      '--disable-crash-reporter','--disable-default-apps',
      ...normalTimers?[]:['--disable-background-timer-throttling','--disable-renderer-backgrounding','--disable-backgrounding-occluded-windows'],
      ...(normalRtc ? [] : ['--host-resolver-rules=MAP localhost 127.0.0.1, MAP * ~NOTFOUND, EXCLUDE 127.0.0.1']),'--no-proxy-server',
      '--disk-cache-dir='+join(dir,'cache'),'--crash-dumps-dir='+join(dir,'dumps'),
      ...normalRtc?[]:['--force-webrtc-ip-handling-policy=default_public_interface_only','--allow-loopback-in-peer-connection',
        '--disable-features=WebRtcHideLocalIpsWithMdns'],
      '--enable-gpu','--use-angle=d3d11',
      ...(process.env.YOIBI_TEST_WEBGPU?['--enable-unsafe-webgpu']:[])],
  }).catch(async e=>{await app.close();throw e;});
  const errors=[];
  async function player(name='solo',opt={}){
    const ctx=await browser.newContext({viewport:{width:opt.w||1366,height:opt.h||768},hasTouch:!!opt.touch,permissions:['clipboard-read','clipboard-write'],locale:'ja-JP'});
    // Capture the game's copy result without writing the user's clipboard.
    await ctx.addInitScript(()=>{
      if (self.Clipboard) Clipboard.prototype.writeText=async value=>{window.testInvite=value;};
    });
    if(opt.instrument)await ctx.addInitScript(opt.instrument);
    const page=await ctx.newPage();
    const error=x=>{errors.push(String(x));console.error(name,String(x).slice(0,700));};
    page.on('pageerror',error);
    page.on('console',msg=>{
      if(msg.type()==='error')error(msg.text());
      else if(msg.type()==='warning'&&!msg.text().includes('deprecated parameters'))console.warn(name,msg.text().slice(0,480));
    });
    page.on('response',r=>{if(r.status()>=400)error(r.status()+' '+new URL(r.url()).pathname);});
    const shot=key=>page.screenshot({path:join(results,name+'-'+key+'.png')});
    const state=()=>page.evaluate(()=>window.observeYoibi());
    const started=Date.now();
    async function ready(){
      await page.waitForFunction(()=>window.observeYoibi?.().frame>4||!document.querySelector('#retry').hidden,undefined,{timeout:60000});
      if(await page.locator('#retry').isVisible())throw Error(await page.locator('#progress').textContent());
    }
    try{
      const q=opt.q??'workers=4';
      await page.goto(app.origin+'/?instrument=on&'+q+(opt.hash||''));
      await ready();
      console.log(name,'loaded',Date.now()-started,'ms',(await state()).adapter);
    }catch(e){await shot('failed');throw e;}
    return {ctx,page,state,shot,ready,press:k=>page.keyboard.press(k)};
  }
  return {origin:app.origin,player,errors,results,browser,close:async()=>{await browser.close();await app.close();}};
}
