// Exercise an already hosted Pages build in a disposable Chromium profile.
// Usage: node tools/smoke-pages.mjs https://gazelle221b.github.io/yoibi/
import assert from 'node:assert/strict';
import { mkdir, mkdtemp, writeFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { tmpdir } from 'node:os';
import { chromium } from 'playwright-core';

const base = new URL(process.argv[2] ?? 'https://gazelle221b.github.io/yoibi/');
assert.ok(!base.username && !base.password && !base.search && !base.hash, 'Pass a base URL without credentials, query or fragment');
assert.equal(base.pathname, '/yoibi/', 'Use the /yoibi/ project root');
assert.ok(base.origin === 'https://gazelle221b.github.io' ||
  (base.protocol === 'http:' && base.hostname === '127.0.0.1' && base.port),
  'Only the Yoibi Pages site or an explicit loopback port is accepted');
const temp = resolve(tmpdir());
const output = process.env.YOIBI_EVIDENCE ? resolve(process.env.YOIBI_EVIDENCE) : null;
if (output) {
  await mkdir(output, { recursive:true });
}
const profile = await mkdtemp(join(temp, 'yoibi-pages-'));
const browser = await chromium.launch({
  headless:true,
  channel:process.env.YOIBI_CHROME ? undefined : 'chrome',
  executablePath:process.env.YOIBI_CHROME || undefined,
  env:{...process.env,TEMP:profile,TMP:profile,TMPDIR:profile,XDG_CACHE_HOME:profile},
  args:['--disable-background-networking','--disable-component-update','--no-first-run',
    '--disable-sync','--no-default-browser-check','--disable-extensions','--disable-breakpad',
    '--disable-crash-reporter','--disable-default-apps','--no-proxy-server',
    '--disk-cache-dir='+join(profile,'cache'),'--crash-dumps-dir='+join(profile,'dumps'),
    '--enable-gpu','--use-angle=d3d11'],
});
const failures = [], rejected = [], requestFailures = [];
const interrupted = new Set();
const report = { browser:browser.version(), passed:false };
let page, navigations = 0;
function within(raw) {
  const url = new URL(raw);
  return ['data:','blob:'].includes(url.protocol) ||
    (url.origin === base.origin && url.pathname.startsWith(base.pathname));
}
try {
  const sounds = new Set();
  const context = await browser.newContext({viewport:{width:1366,height:768},locale:'ja-JP'});
  // Browser routing doesn't intercept requests handled by a Service Worker.
  // The worker's own requests are checked separately with BrowserContext events.
  await context.route('**/*', route => {
    if (within(route.request().url())) return route.continue();
    rejected.push(new URL(route.request().url()).origin);
    return route.abort();
  });
  context.on('request', request => {
    if (!within(request.url())) rejected.push(new URL(request.url()).origin);
  });
  context.on('response', response => {
    if (response.status() >= 400) failures.push('HTTP '+response.status()+' '+new URL(response.url()).pathname);
  });
  context.on('requestfailed', request => {
    // The isolation bootstrap can replace the first document during load.
    const path = new URL(request.url()).pathname;
    if (request.failure()?.errorText === 'net::ERR_ABORTED' && within(request.url()) &&
        /^\/yoibi\/(mark\.svg|pages\.css|assets\/(songs\/[a-z]+\.ogg|plates\/book\.mp4|[a-z]+\.woff2))$/.test(path)) {
      // Changing songs cancels the old fetch. Reloading can cancel assets
      // in flight. Check each interrupted asset again, including its body.
      interrupted.add(path);
      return;
    }
    requestFailures.push(new URL(request.url()).pathname+' '+request.failure()?.errorText);
  });
  await context.addInitScript(() => {
    const meter = window.pagesGpu = {submissions:0,adapter:null};
    if (!self.GPUAdapter || !self.GPUQueue) return;
    const request = GPUAdapter.prototype.requestDevice;
    GPUAdapter.prototype.requestDevice = async function(...args) {
      const device = await request.apply(this,args);
      meter.adapter = {vendor:this.info.vendor,
        isFallback:this.info.isFallbackAdapter ?? this.isFallbackAdapter};
      return device;
    };
    const submit = GPUQueue.prototype.submit;
    GPUQueue.prototype.submit = function(...args) {
      const result = submit.apply(this,args);
      meter.submissions++;
      return result;
    };
  });
  page = await context.newPage();
  page.on('requestfinished', request => {
    const path = new URL(request.url()).pathname;
    if (path.endsWith('.ogg')) sounds.add(path.split('/').pop());
  });
  page.on('pageerror', error => failures.push(String(error)));
  page.on('console', message => {
    if (message.type() === 'error') failures.push(message.text());
  });
  // replaceState also raises framenavigated. Count top-level document
  // requests separately so the one-shot history guard is not a second reload.
  page.on('request', request => {
    if (request.isNavigationRequest() && request.frame() === page.mainFrame()) navigations++;
  });
  page.on('framenavigated', frame => {
    if (frame === page.mainFrame() && frame.url() !== 'about:blank' && !within(frame.url())) {
      rejected.push('navigation outside project');
    }
  });
  const url = new URL(base);
  url.search = '?instrument=on&workers=4';
  const started = Date.now();
  async function ready() {
    await page.waitForFunction(() => window.observeYoibi?.().frame > 4 ||
      document.querySelector('#retry')?.hidden === false, undefined, {timeout:120000});
    if (await page.locator('#retry').isVisible()) {
      throw Error(await page.locator('#progress').innerText());
    }
  }
  const state = () => page.evaluate(() => window.observeYoibi());
  const press = key => page.keyboard.press(key);
  const shot = name => output ? page.screenshot({path:join(output,name+'.png')}) : Promise.resolve();
  await page.goto(url.href,{waitUntil:'domcontentloaded',timeout:90000});
  await ready();
  assert.equal(navigations,2,'Fresh Pages context should reload precisely once');
  const initial = await state();
  assert.equal(initial.isolated,true);
  assert.equal(initial.metrics[10],4,'Rayon pool size');
  assert.ok(!/swiftshader|llvmpipe|software/i.test(initial.adapter),'Hardware WebGPU required');
  const gpu = await page.evaluate(() => window.pagesGpu);
  assert.equal(gpu.adapter?.isFallback,false,'Hardware adapter must be confirmed');
  assert.ok(gpu.submissions > 0);
  await page.waitForFunction(frame => window.observeYoibi().frame > frame+10,initial.frame);
  report.startup = {milliseconds:Date.now()-started,navigations,workers:initial.metrics[10],
    isolated:initial.isolated,gpu:gpu.adapter,submissions:gpu.submissions};
  await shot('start');
  await press('KeyW');
  const before = (await state()).position.slice(0,2);
  await press('KeyA');
  await page.waitForFunction(p => {
    const now=window.observeYoibi().position;
    return Math.hypot(now[0]-p[0],now[1]-p[1]) > .1;
  },before,{timeout:10000});
  await press('KeyM');
  await page.waitForFunction(() => window.observeYoibi().page === 'Chart');
  await shot('chart');
  await press('KeyM');
  await press('KeyT');
  await page.waitForFunction(() => window.observeYoibi().page === 'Tavern');
  await page.waitForFunction(() => /曲 [1-9]/.test(window.observeYoibi().sound),undefined,{timeout:45000});
  await press('ArrowUp');
  await press('Enter');
  await press('Space');
  await page.waitForFunction(() => {
    const s=window.observeYoibi();
    return s.position[11] === 1 && s.output === 'running' && s.metrics[11] && s.movieFrames > 1;
  },undefined,{timeout:45000});
  await page.waitForFunction(() => /曲 [1-3].*声 14\/14/.test(window.observeYoibi().sound),undefined,{timeout:45000});
  report.song = {playing:true,audio:true,movingPainting:true,voices:14,encore:[]};
  assert.equal(await page.locator('#minimax').isVisible(),true);
  await shot('tavern');
  await press('F10');
  await press('Digit1');
  for (const [id,name] of [[13,'dawn'],[12,'count']]) {
    await press('ArrowUp');
    await press('Enter');
    await page.waitForFunction(i => {
      const s=window.observeYoibi();
      return s.position[11]===i && s.position[12]>1.5 && s.output==='running' &&
        s.metrics[11] && /曲 [1-3].*声 14\/14/.test(s.sound) && !s.sound.includes('読めない音');
    },id,{timeout:45000});
    assert.equal(await page.locator('#ace').isVisible(),true);
    assert.equal(await page.locator('#ace').getAttribute('href'),'https://acemusic.ai');
    assert.equal(await page.locator('#minimax').isVisible(),false);
    assert.ok(sounds.has(name+'.ogg'),name+' audio download');
    report.song.encore.push(name);
    await shot(name);
  }
  for (const name of ['sunk','mend','full','morn']) assert.ok(sounds.has(name+'.ogg'),name+' audio download');
  await press('KeyT');
  await page.locator('#musicCredit').waitFor({state:'hidden'});
  await press('KeyN');
  await page.locator('[data-tab=exhibit]').click();
  await page.waitForFunction(() => document.querySelector('#observed')?.textContent.includes('空間シミュレーション'),undefined,{timeout:20000});
  const records=await page.locator('#observed').innerText();
  assert.match(records,/本編の船団通信/);
  assert.match(records,/位置更新のみ/);
  await shot('exhibit');
  await press('Escape');
  await press('F4');await press('F4');await press('F4');
  await page.waitForFunction(() => window.observeYoibi().metrics[6] >= 100000,undefined,{timeout:30000});
  report.exhibit = {generatedShips:(await state()).metrics[6],records:true};
  await shot('fleet');
  await press('F4');
  await press('KeyK');
  await page.waitForTimeout(500);
  const saved=await state(), beforeReload=navigations;
  await page.reload({waitUntil:'domcontentloaded',timeout:90000});
  await ready();
  const resumed=await state();
  assert.equal(resumed.resumed,true,'Saved voyage resumes');
  assert.ok(resumed.position[9] >= saved.position[9]-3,'Restored simulation tick');
  assert.equal(navigations-beforeReload,1,'A controlled session must reload without bootstrapping again');
  const settled=navigations;
  await page.waitForTimeout(1500);
  assert.equal(navigations,settled,'Unexpected repeated navigation');
  assert.equal(resumed.isolated,true);
  assert.equal(resumed.metrics[10],4);
  assert.ok((await page.evaluate(() => window.pagesGpu.submissions)) > 0);
  report.save = {resumed:true,tick:saved.position[9],restoredTick:resumed.position[9]};
  const scope = await page.evaluate(async () => (await navigator.serviceWorker.getRegistration()).scope);
  assert.equal(scope,base.href,'Service worker must only cover this project');
  const part=await page.evaluate(async () => {
    const response=await fetch('./assets/plates/book.mp4',{headers:{Range:'bytes=200-487'}});
    return {status:response.status,range:response.headers.get('content-range'),
      bytes:(await response.arrayBuffer()).byteLength};
  });
  assert.equal(part.status,206);
  assert.equal(part.bytes,288);
  assert.match(part.range,/^bytes 200-487\/\d+$/);
  report.range=part.status;

  // A hard reload bypasses even a ready Service Worker. Exercise that
  // transition before accepting the build, including the URL fragment.
  await page.evaluate(() => history.replaceState(null,'','#voyage-test'));
  const cdp=await context.newCDPSession(page);
  await cdp.send('Page.enable');
  const bypassed=page.waitForResponse(response => response.request().isNavigationRequest() &&
    response.request().frame() === page.mainFrame() && !response.fromServiceWorker(),{timeout:60000});
  const regained=page.waitForResponse(response => response.request().isNavigationRequest() &&
    response.request().frame() === page.mainFrame() && response.fromServiceWorker(),{timeout:60000});
  await Promise.all([bypassed,regained,cdp.send('Page.reload',{ignoreCache:true})]);
  await page.waitForLoadState('domcontentloaded');
  await ready();
  const restored=await state();
  assert.equal(restored.isolated,true);
  assert.equal(restored.resumed,true);
  assert.equal(navigations-settled,2,'Hard reload should recover with exactly one additional navigation');
  assert.equal(new URL(page.url()).search,url.search);
  assert.equal(new URL(page.url()).hash,'#voyage-test');
  assert.ok(await page.evaluate(() => [...document.styleSheets].some(sheet =>
    sheet.href === new URL('./pages.css',location.href).href && sheet.cssRules.length > 0)),
  'The controlled game must apply the launcher stylesheet');
  report.hardReload=true;
  await cdp.detach();
  for (const path of interrupted) {
    const probe=await context.request.get(new URL(path,base).href,{maxRedirects:0,timeout:45000});
    assert.equal(probe.status(),200,path);
    assert.ok((await probe.body()).length>0,path);
    await probe.dispose();
  }
  report.interruptedAssetsVerified=interrupted.size;
  assert.deepEqual(rejected,[],'A request left the project');
  assert.deepEqual(requestFailures,[],'Asset requests failed');
  assert.deepEqual(failures,[],'Browser errors or HTTP failures');
  report.navigations=navigations;
  report.passed=true;
  console.log(JSON.stringify(report));
} catch (error) {
  if (page && output) await page.screenshot({path:join(output,'failure.png')}).catch(() => {});
  console.error('Pages smoke failed',String(error));
  console.error(JSON.stringify({navigations,failures,rejected,requestFailures}));
  process.exitCode=1;
} finally {
  if (output) await writeFile(join(output,'pages-results.json'),JSON.stringify(report,null,2)+'\n');
  await browser.close();
}
