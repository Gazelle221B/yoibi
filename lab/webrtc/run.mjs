import { createServer } from 'node:http';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { join, resolve as resolvePath } from 'node:path';
import { randomUUID } from 'node:crypto';
import { baseline, monitor, stageLoad } from './monitor.mjs';
import { setTimeout as delay } from 'node:timers/promises';
import { build } from 'esbuild';
import { attachRelay } from '../../tools/relay.mjs';
import { launch } from './browser.mjs';
import { summarize } from './metrics.mjs';
import { summarizeVoyage } from './voyage-metrics.mjs';
import { collectHornLanes, pilotPass } from './horn-lane.mjs';
import { summarizeIce } from './voyage-ice.mjs';

const stages = (process.argv[5] ?? '8,16,32,64').split(',').map(Number);
if (stages.some((n,i) => ![8,16,24,32,40,48,56,64,72,80,88,96,128].includes(n) || (i && n <= stages[i-1]))) throw Error('Invalid stages');
const limit = Number(process.argv[2] ?? 64);
if (!stages.includes(limit)) throw Error('Limit must be a stage');
const mode = process.argv[3] ?? 'aoi';
const policies = new Map([
  ['voyage16',[16,1]], ['voyage30',[30,1]], ['voyage16-hop2',[16,2]], ['voyage20',[20,1]],
]);
const policy=policies.get(mode);
const unordered=mode==='voyage-unordered';
const voyage=mode==='voyage'||mode==='voyage-trace'||unordered||!!policy;
const warmup=Number(process.argv[6]??12000);
if(![12000,24000].includes(warmup))throw Error('Use 12000 or 24000 ms warmup');
if (!voyage && !['aoi', 'broadcast', 'compact'].includes(mode)) throw Error('Unknown benchmark mode');
if (voyage && limit > 64) throw Error('Production chart accommodates an 8 by 8 fleet');
const layout = process.argv[4] ?? 'shared';
const layouts = new Map([
  ['shared', [mode === 'aoi' ? 4 : 8, Infinity]],
  ['pages', [1, Infinity]],
  ['split8', [8, 8]],
  ['split8x4', [4, 8]],
  ['split12x4', [4, 12]]
]);
if (!layouts.has(layout)) throw Error('Invalid layout');
const [group, perBrowser] = layouts.get(layout);
const invite = randomUUID(), epoch = Date.now(), cap = mode === 'compact' ? 12 : 15;
// This isolated build changes just the SDK connection policy. The game's
// factory, two rooms, selection, credentials and protocol remain in use.
const overlay = { name:'isolated-overlay', setup(builder) {
  builder.onLoad({ filter:/[\\/]mist[\\/]crew-node\.js$/ }, async ({path}) => {
    const contents = await readFile(path,'utf8');
    const anchor = 'maxConnectionCount: 16, hopCount: 1,';
    if (contents.split(anchor).length !== 2) throw Error('Unknown ship configuration');
    return { contents:contents.replace(anchor, `maxConnectionCount: ${policy[0]}, hopCount: ${policy[1]},`) };
  });
} };
// Experimental lane selection is confined to this in-memory browser bundle.
const signalLane = { name:'isolated-signal', setup(builder) {
  builder.onLoad({filter:/[\\/]mist[\\/]fleet\.js$/}, async ({path}) => {
    const contents = await readFile(path,'utf8');
    const anchor = 'export const SIGNAL_DELIVERY = DELIVERY_RELIABLE;';
    if (contents.split(anchor).length !== 2) throw Error('Unknown signal selection');
    return { contents:"import { DELIVERY_RELIABLE_UNORDERED } from '@tik-choco/mistlib-web';\n"+
      contents.replace(anchor,'export const SIGNAL_DELIVERY = DELIVERY_RELIABLE_UNORDERED;') };
  });
} };
const script = (await build({ plugins:policy?[overlay]:unordered?[signalLane]:[], entryPoints: [voyage ? 'lab/webrtc/voyage.mjs' : 'lab/webrtc/captain.mjs'], write: false, bundle: true,
  format: 'esm', platform: 'browser' })).outputFiles[0].contents;
const wasm = await readFile('node_modules/@tik-choco/mistlib/mistlib_wasm_bg.wasm');
const routes = new Map([
  ['/host', ['text/html', '<body></body>']],
  ['/', ['text/html', '<script type="module" src="/captain.mjs"></script>']],
  ['/captain.mjs', ['text/javascript', script]],
  ['/mistlib_wasm_bg.wasm', ['application/wasm', wasm]]
]);
const server = createServer((req, res) => {
  const route = routes.get(req.url);
  if (req.headers.host !== server.address().address + ':' + server.address().port || !route || req.method !== 'GET')
    return res.writeHead(404).end();
  res.writeHead(200, { 'Content-Type': route[0], 'Content-Security-Policy':
    "default-src 'none'; frame-src 'self'; script-src 'self' 'wasm-unsafe-eval'; connect-src 'self' ws://" + req.headers.host });
  res.end(route[1]);
});
const relay = attachRelay(server,{measure:voyage});
const warnings=[];
await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
const origin = 'http://127.0.0.1:' + server.address().port;
const pages = [], errors = [];
let host;
const result = { layout, stagesRequested: stages.filter(n => n <= limit), mode, hopCount: mode === 'compact' ? 1 : 2, framesPerPage: group, started: new Date(epoch), cap, aoiMeters: 450, tickMs: 250, bytes: 24,
  warmupMs: warmup, durationMs: 12000, peakWorkingSetMiB: 0, stages: [], errors };
if (voyage) Object.assign(result, { aoiMeters:480, bytes:32, cap:null, hopCount:null,
  gapMeters:190, orbitMeters:20, sampleMs:100, selection:12, signalsPerNode:1,
  gate:'mutual95-age500-signals100-ice100-noqueue-host', keep:null });
const outDir = resolvePath(process.env.LAB_OUT || import.meta.dirname);
await mkdir(outDir, { recursive: true });
const file = join(outDir, (voyage ? 'voyage-' : 'run-') + epoch + '.json');
const save = () => writeFile(file, JSON.stringify(result, null, 2) + '\n');
const browsers = [], roots = [];
let stopReason, deadline, guard;
function abort(reason) {
  stopReason ??= reason;
  void Promise.allSettled(browsers.map(b => b.close()));
}
function check() {
  if (stopReason) throw Error(stopReason);
}
async function add(index) {
  check();
  if (index % perBrowser === 0) {
    const browser = await launch();
    browsers.push(browser);
    result.chrome = browser.version();
    roots.push(await browser.newBrowserCDPSession());
    await guard.sample();
    check();
  }
  if (index % group === 0) {
    const browser = browsers.at(-1);
    host = await browser.newPage({ viewport: { width: 100, height: 100 }, serviceWorkers: 'block' });

    host.on('pageerror', e => { if (errors.length < 10) errors.push(voyage?'Browser exception':e.message); });
    host.on('console', msg => {
      if (voyage && msg.type() === 'warning') {
        const text=msg.text();
        if (/forced flush/i.test(text)) warnings.push([Date.now(), 'flush']);
        else if (/worker write failed/i.test(text)) warnings.push([Date.now(), 'drop']);
      }
      if (msg.type() === 'error' && errors.length < 10) errors.push(voyage?'Browser error':msg.text().slice(0, 180));
    });
    await host.route('**/*', route => new URL(route.request().url()).origin === origin ? route.continue() : route.abort());
    await host.goto(origin + '/host');
  }
  await host.evaluate(i => {
    const frame = document.createElement('iframe');
    frame.name = 'peer' + i;
    frame.src = '/';
    document.body.appendChild(frame);
  }, index);
  const page = await (await host.locator('iframe').nth(index % group).elementHandle()).contentFrame();
  if (!page) throw Error('Missing iframe');
  pages.push(page);
  await page.waitForFunction(() => typeof window.start === 'function');
  const ready = await page.evaluate(options => window.start(options), { index, invite, epoch, cap, mode });
  if (voyage) {
    if (unordered && ready.signalDelivery!==3) throw Error('Unordered pilot not applied');
    if (policy && (ready.maxConnectionCount!==policy[0] || ready.hopCount!==policy[1])) throw Error('Overlay variant not applied');
    if (result.mistlib && (result.cap !== ready.maxConnectionCount || result.hopCount !== ready.hopCount ||
      result.mistlib !== ready.version)) throw Error('Inconsistent vessel configuration');
    Object.assign(result, { keep:ready.keep, helloDelivery:ready.helloDelivery, signalCopies:ready.signalCopies,
      signalDelivery:ready.signalDelivery,
      connectionMode:ready.connectionMode, mistlib:ready.version,
      cap:ready.maxConnectionCount, hopCount:ready.hopCount });
  } else result.mistlib = ready;
}
try {
  result.baseline = [];
  for (let i = 0; i < 18; i++) {
    const busyPct = await baseline();
    result.baseline.push(+busyPct.toFixed(2));
    console.log('baseline CPU', result.baseline.at(-1), '%');
    if (busyPct <= 10) break;
    if (i === 17) throw Error('Busy machine before launch');
  }
  result.sampler = 'chrome-process-info-windows-rss';
  guard = monitor(roots, result, abort);
  await guard.sample();
  check();
  for (const count of stages.filter(n => n <= limit)) {
    const ramp = Date.now();
    deadline = setTimeout(() => abort('stage timed out at ' + count), 120000);
    while (pages.length < count) {
      check();
      const i = pages.length;
      await add(i);
      await add(i + 1);
      await delay(300);
    }
    console.log('joined', count, 'peak MiB', result.peakWorkingSetMiB, errors);
    await delay(result.warmupMs);
    check();
    const start = Date.now(), end = start + result.durationMs;
    if (voyage) {
      // Spread calls across the middle eight seconds. Count only authenticated
      // signals delivered after transmission, never the 32-byte position hint.
      await Promise.all(pages.map((page,i) => page.evaluate(at => window.horn(at),
        start + 2000 + Math.round(8000*i/count))));
    }
    await delay(Math.max(0, end + 1000 - Date.now()));
    check();
    // Transfer the full ledgers as JSON. Wrapping every historical scalar in a
    // Playwright protocol object can stall the monitor while collecting 64 ships.
    const rows = await Promise.all(pages.map(async page =>
      JSON.parse(await page.evaluate(async () => JSON.stringify(await window.report())))));
    clearTimeout(deadline);
    const summary = voyage ? summarizeVoyage(rows, start, end) : summarize(rows, start, end);
    if (voyage) {
      const ice = summarizeIce(rows.map(r=>r.ice));
      const jitter = rows.flatMap(r => r.timings.filter(([t]) => t>=start && t<end).map(([,v])=>v)).sort((a,b)=>a-b);
      const calls = rows.filter(r => r.signals.filter(t => t>=start && t<end).length === 1).length;
      const sum = key => rows.reduce((n,r)=>n+r[key],0);
      const within = warnings.filter(([at]) => at>=start&&at<end);
      summary.load = stageLoad(result.resources, start, end);
      Object.assign(summary, { relay:relay.metrics(),crewPeers:sum('ownPeers'),crewMessages:sum('ownPackets'),
        forcedFlush:within.filter(([,type])=>type==='flush').length,
        workerDrops:within.filter(([,type])=>type==='drop').length,
        forcedFlushTotal:warnings.filter(([,type])=>type==='flush').length,
        workerDropsTotal:warnings.filter(([,type])=>type==='drop').length,
        disconnects:rows.flatMap(r=>r.dropped).filter(([t])=>t>=start&&t<end).length,
        overflow:sum('overflow'), held:sum('held'), expired:sum('expired'),
        malformed:sum('malformed'), ice, calls, warnings:sum('warnings'),
        totalApplicationTx:sum('txBytes'), totalApplicationRx:sum('rxBytes'),
        maxBuffered:Math.max(...rows.map(r=>r.maxBuffered)), jitterP95Ms:jitter[Math.ceil(.95*jitter.length)-1],
        jitterMaxMs:jitter.at(-1) });
      if (unordered) {
        summary.lanes = collectHornLanes(rows);
        summary.passed &&= pilotPass(summary);
      }
      summary.passed &&= summary.load.samples>0 && !summary.load.saturated &&
        ice.passed && !errors.length && calls===count &&
        summary.signals.expected>0 && summary.signals.delivered===summary.signals.expected &&
        !summary.copyDelivery.duplicateAcceptance && !summary.copyDelivery.unknown &&
        !summary.overflow && !summary.forcedFlushTotal && !summary.workerDropsTotal &&
        !summary.malformed && !summary.crewPeers && !summary.crewMessages &&
        !summary.hello.missing && summary.minSamples >= 100 && summary.meanHz >= 3.6;
    }
    result.stages.push({ count, rampMs: start - ramp - result.warmupMs, start, end,
      peakSoFarMiB: result.peakWorkingSetMiB, ...summary });
    console.log(count, JSON.stringify({ ...summary, nodes: undefined, diagnostics: undefined }), errors);
    await save();
    if (voyage) {
      if (!summary.load.samples || summary.load.saturated) throw Error('Host CPU saturated or unobserved');
      if (!summary.ice.passed) throw Error('Production transport validation failed');
      if (!summary.passed) throw Error('Production quality gate missed');
    } else if (!summary.activeNodes || summary.invalid || summary.loopback !== summary.connectedPCs)
      throw Error('No active nodes or transport validation failed');
    check();
  }
} catch (e) {
  result.failure = stopReason ?? e.message;
  console.error(e);
  process.exitCode = 1;
} finally {
  clearTimeout(deadline);
  guard?.close();
  relay.close();
  if (browsers.some(b => b.isConnected())) {
    await Promise.race([Promise.allSettled(pages.map(p => p.evaluate(() => window.stop()))), delay(1500)]);
    await Promise.allSettled(browsers.map(b => b.close()));
  }
  server.closeAllConnections();
  await new Promise(resolve => server.close(resolve));
  await save();
  console.log(file);
}
