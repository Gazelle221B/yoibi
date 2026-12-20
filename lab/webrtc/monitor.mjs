import { spawn } from 'node:child_process';
import { cpus, freemem } from 'node:os';
import { createInterface } from 'node:readline';
import { once } from 'node:events';
import { setTimeout as delay } from 'node:timers/promises';

const TYPES = ['browser', 'renderer', 'network', 'gpu', 'other'];
function cpuTotals() {
  const times = cpus().map(c => c.times);
  return { idle: times.reduce((n,t) => n+t.idle,0),
    all: times.reduce((n,t) => n+Object.values(t).reduce((a,b) => a+b,0),0) };
}
function busyPercent(before, after) {
  const total = after.all-before.all;
  if (total <= 0) throw Error('No CPU clock elapsed');
  return Math.max(0, Math.min(100, 100-100*(after.idle-before.idle)/total));
}
export async function baseline() {
  const before = cpuTotals();
  await delay(5000);
  return busyPercent(before, cpuTotals());
}
// Saturated hosts may run unrelated jobs during a stage. Retain the full
// observation for diagnosis, but exclude it from reproducible fleet records.
export function stageLoad(samples, start, end) {
  const rows=samples.filter(s=>s.at>=start && s.at<end && Number.isFinite(s.systemBusyPct));
  const peak=rows.reduce((m,s)=>Math.max(m,s.systemBusyPct),0);
  const high=rows.filter(s=>s.systemBusyPct>=95).length;
  const chrome=rows.map(s=>s.chromeCores).filter(Number.isFinite);
  return { samples:rows.length, high, peak, saturated:rows.length>0&&2*high>=rows.length,
    averageCores:chrome.length?+(chrome.reduce((a,b)=>a+b,0)/chrome.length).toFixed(2):null };
}

export function memoryLimits(stages) {
  const maxShips = stages?.at(-1);
  if (!Number.isInteger(maxShips) || maxShips < 1) throw Error('Missing ship count for memory guard');
  return { maxWorkingSetMiB: 1024+150*maxShips, minFreeMiB: 32768 };
}
export function cpuUsage(previous, current, elapsedMs) {
  if (!(elapsedMs > 0)) throw Error('Invalid CPU sample interval');
  const cores = Object.fromEntries(TYPES.map(type => [type, 0]));
  for (const [id, entry] of current) {
    const prior = previous.get(id);
    // A newly discovered process has no interval baseline. Its lifetime CPU
    // must not be charged to the current 750 ms sample.
    if (!prior || !TYPES.includes(entry.type)) continue;
    cores[entry.type] += Math.max(0, entry.ms-prior.ms)/elapsedMs;
  }
  return cores;
}

// Chromium enumerates exactly the processes belonging to each test browser.
// Keep identities in memory and use one PowerShell query for working sets.
// No process-tree walk or per-PID command line lookups on a loaded machine.
export function monitor(roots, result, abort) {
  const limits = memoryLimits(result.stagesRequested);
  result.memoryLimits = limits;
  const cmd = String.raw`$ErrorActionPreference = 'Stop'
while ($null -ne ($line = [Console]::ReadLine())) {
  $ids = [int[]]($line.Split(','))
  $ps = Get-Process -Id ($ids + [int[]]@($PID)) -ErrorAction SilentlyContinue
  $rss = ($ps | Measure-Object WorkingSet64 -Sum).Sum
  [Console]::WriteLine([int][Math]::Ceiling($rss / 1MB))
}`;
  const proc = spawn('pwsh.exe', ['-NoProfile', '-Command', cmd], {
    windowsHide: true, stdio: ['pipe', 'pipe', 'pipe']
  });
  // PowerShell failures can contain command text. Report a fixed message.
  proc.stderr.resume();
  const lines = createInterface({input: proc.stdout});
  let last, busy = false, closed = false;
  result.resources = [];
  const fail = e => { if (!closed) abort(e.message); };
  proc.on('error', () => fail(Error('memory sampler failed to start')));
  proc.stdin.on('error', () => fail(Error('memory sampler input failed')));
  lines.on('close', () => fail(Error('memory sampler closed')));
  async function sample() {
    if (busy || closed) return;
    busy = true;
    const deadline = setTimeout(() => fail(Error('memory sample timeout')), 5000);
    try {
      const tasks = new Map();
      const reports = await Promise.all(roots.map(cdp => cdp.send('SystemInfo.getProcessInfo')));
      if (closed) return;
      for (const {processInfo} of reports) {
        if (!processInfo.some(p=>p.type==='browser')) throw Error('Missing browser process');
        for (const p of processInfo) {
          const type = p.type === 'network.mojom.NetworkService' ? 'network' : p.type.toLowerCase();
          if (!Number.isSafeInteger(p.id) || p.id <= 0 || !Number.isFinite(p.cpuTime)) throw Error('Invalid process sample');
          tasks.set(p.id, { ms:p.cpuTime*1000, type:TYPES.includes(type)?type:'other' });
        }
      }
      const next = once(lines, 'line');
      proc.stdin.write([process.pid, ...tasks.keys()].join(',') + '\n');
      const rss = Number((await next)[0]);
      if (!Number.isFinite(rss) || rss < 1) throw Error('Missing memory sample');
      const now = Date.now(), freeMiB = Math.floor(freemem() / 2 ** 20);
      const totals = cpuTotals();
      const cores = last ? cpuUsage(last.tasks, tasks, now-last.now) : null;
      result.peakWorkingSetMiB = Math.max(result.peakWorkingSetMiB ?? 0, rss);
      result.resources.push({ at: now, rssMiB: rss, freeMiB, processes: tasks.size,
        chromeCores: cores ? +Object.values(cores).reduce((a,b) => a+b,0).toFixed(2) : null,
        chromeCoresByType: cores ? Object.fromEntries(Object.entries(cores).map(([k,v]) => [k,+v.toFixed(2)])) : null,
        systemBusyPct: last ? +busyPercent(last.totals,totals).toFixed(1) : null });
      last = { now, tasks, totals };
      if (rss >= limits.maxWorkingSetMiB || freeMiB < limits.minFreeMiB) throw Error('memory guard');
    } catch (e) { fail(Error(['memory guard','Missing memory sample','Invalid process sample','Invalid CPU sample interval','No CPU clock elapsed'].includes(e.message) ? e.message : 'memory sample failed')); }
    finally { clearTimeout(deadline); busy = false; }
  }
  const timer = setInterval(sample, 750);
  return { sample, close() { closed = true; clearInterval(timer); proc.stdin.end(); } };
}
