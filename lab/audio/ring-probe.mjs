// A probe, for tests only, of the ring between the mixer's worker and the worklet
// (src/speakers/ring.rs, web/audio-worklet.js), taken during an ordinary voyage.
//
// It reads the ring's counters and nothing else: no samples, no addresses, nothing written to the
// program's memory, nothing added to the audio thread. Give installRingProbe to Playwright's
// page.addInitScript as it is; it has no closure and ignores frames other than the top one.
//
//   const row = await page.evaluate(() => window.yoibiRingProbe());          // every 20–1000 ms
//   const trace = await page.evaluate(() => window.finishYoibiRingProbe());  // once, at the end
//   summarizeRing(rows, trace)
//
// 128 × ΔBEATS − ΔTAKEN is the number of frames the worklet did not take from the ring in that
// time. It is not silence measured at the speakers: the worklet fades, and the device adds its own.

export function installRingProbe({ trace = false } = {}) {
  const page = globalThis;
  try {
    if (page.top !== page || page.yoibiRingProbe) return;
  } catch {
    return;
  }
  const VERSION = 1, NAME = 'yoibi-speakers', MOST_EVENTS = 512, MOST_ERRORS = 16, ANSWER_MS = 5000;
  const WRITTEN = 0, TAKEN = 1, BEATS = 2, GAPS = 3, CLOSED = 4, GULP = 5, DELAY = 6;
  const now = () => Math.round(performance.now() * 100) / 100;
  const events = [], errors = [];
  let lost = 0, epoch = -1, nodes = 0, torn = 0, current = null, worker = null;
  let status = trace ? 'starting' : 'off';
  const note = error => {
    if (errors.length < MOST_ERRORS) errors.push(String(error?.message ?? error).slice(0, 200));
  };
  const mark = (kind, value, at = epoch) => {
    if (events.length < MOST_EVENTS) events.push({ ms: now(), kind, value, epoch: at });
    else lost++;
  };
  const post = message => {
    if (!worker) return;
    try {
      worker.postMessage(message);
    } catch (error) {
      status = `failed: ${error?.name ?? 'postMessage'}`;
      note(error);
    }
  };

  // Runs in a worker of its own: samples the counters every 2 ms or so and keeps what happened
  // around each change of GAPS. Everything it keeps has a fixed bound.
  function sampler() {
    const PERIOD = 2, SLICE = 40, PRE = 384, POST = 384, LONGEST = 1536, KEEP = 32, GAPLOG = 256;
    const EDGES = [3, 5, 10, 20, 50];
    const stats = {
      mode: 'wait', period: PERIOD, attached: 0, samples: 0, torn: 0, closed: 0, implausible: 0,
      dropped: 0, peakFilled: 0, maxDt: 0, maxDtAt: null, dtEdges: EDGES, dtCounts: EDGES.map(() => 0).concat(0),
      errors: [],
    };
    const pre = new Array(PRE), episodes = [], gapLog = [];
    let view = null, epoch = -1, frames = 0, shift = 0, run = 0, at = 0, last = null, open = null;
    let cell = null;
    try {
      cell = new Int32Array(new SharedArrayBuffer(4));
      Atomics.wait(cell, 0, 1, 0);
    } catch {
      cell = null;
      stats.mode = 'timeout';
    }
    const close = () => {
      if (!open) return;
      episodes.push({ epoch: open.epoch, truncated: open.truncated, rows: open.rows });
      open = null;
    };
    const stop = () => {
      close();
      view = null;
      last = null;
      run++;
    };
    const read = () => {
      for (let i = 0; i < 4; i++) {
        const taken = Atomics.load(view, 1), beats = Atomics.load(view, 2);
        const written = Atomics.load(view, 0), gaps = Atomics.load(view, 3);
        if (Atomics.load(view, 1) === taken) return [beats, taken, written, gaps];
        stats.torn++;
      }
      return null;
    };
    function sample() {
      if (Atomics.load(view, 4) !== 0) {
        stats.closed++;
        stop();
        return;
      }
      const got = read();
      if (!got) return;
      const t = Math.round((performance.now() + shift) * 100) / 100;
      const row = [t, got[0], got[1], got[2], got[3]];
      if (last) {
        const dt = t - last[0];
        let bin = 0;
        while (bin < EDGES.length && dt > EDGES[bin]) bin++;
        stats.dtCounts[bin]++;
        if (dt > stats.maxDt) [stats.maxDt, stats.maxDtAt] = [Math.round(dt * 100) / 100, t];
      }
      stats.samples++;
      const filled = (row[3] - row[2]) >>> 0;
      if (filled > frames) stats.implausible++;
      else if (filled > stats.peakFilled) stats.peakFilled = filled;
      const changed = last !== null && row[4] !== last[4];
      if (changed && gapLog.length < GAPLOG) gapLog.push([t, row[4], epoch]);
      pre[at++ % PRE] = row;
      if (open) {
        open.rows.push(row);
        open.post = changed ? POST : open.post - 1;
        if (open.rows.length >= LONGEST) {
          open.truncated = true;
          close();
        } else if (open.post <= 0) close();
      } else if (changed) {
        if (episodes.length >= KEEP) stats.dropped++;
        else {
          open = { epoch, truncated: false, post: POST, rows: [] };
          for (let i = Math.max(0, at - PRE); i < at; i++) open.rows.push(pre[i % PRE]);
        }
      }
      last = row;
    }
    function slice(id) {
      if (id !== run || !view) return;
      const end = performance.now() + SLICE;
      do {
        sample();
        if (!cell || !view) break;
        Atomics.wait(cell, 0, 0, PERIOD);
      } while (id === run && view && performance.now() < end);
      if (id === run && view) setTimeout(() => slice(id), cell ? 0 : PERIOD);
    }
    self.onmessage = ({ data }) => {
      if (data?.type === 'attach') {
        stop();
        try {
          view = new Uint32Array(data.buffer, data.words, 5);
        } catch (error) {
          if (stats.errors.length < 8) stats.errors.push(String(error?.message ?? error).slice(0, 200));
          return;
        }
        [epoch, frames, shift, at] = [data.epoch, data.frames, performance.timeOrigin - data.origin, 0];
        stats.attached++;
        const id = run;
        setTimeout(() => slice(id), 0);
      } else if (data?.type === 'detach') {
        if (data.epoch === epoch) stop();
      } else if (data?.type === 'finish') {
        stop();
        self.postMessage({
          type: 'dump', sampler: stats, cols: ['t', 'beats', 'taken', 'written', 'gaps'], episodes, gapLog,
        });
      }
    };
    self.postMessage({ type: 'up' });
  }

  if (trace) {
    try {
      const url = URL.createObjectURL(new Blob([`(${sampler})();`], { type: 'text/javascript' }));
      worker = new Worker(url, { name: 'yoibi-ring-probe' });
      worker.onmessage = ({ data }) => {
        if (data?.type === 'up' && status === 'starting') status = 'running';
      };
      worker.onerror = event => {
        status = `failed: ${event?.message || 'the worker did not start'}`;
        event?.preventDefault?.();
      };
    } catch (error) {
      status = `failed: ${error?.name ?? 'Worker'}`;
      note(error);
      worker = null;
    }
  }

  function watch(ctx, { buffer, words, frames } = {}) {
    if (!buffer || !Number.isInteger(words) || !Number.isInteger(frames)) throw new Error('no ring in processorOptions');
    const view = new Uint32Array(buffer, words, DELAY + 1);
    const mine = ++epoch;
    nodes++;
    current = { ctx, view, frames, epoch: mine, closed: false };
    mark('node', ctx.state, mine);
    ctx.addEventListener?.('statechange', () => {
      mark('state', ctx.state, mine);
      if (ctx.state === 'closed' && current?.epoch === mine) {
        current.closed = true;
        post({ type: 'detach', epoch: mine });
      }
    });
    post({ type: 'attach', buffer, words, frames, epoch: mine, origin: performance.timeOrigin });
  }

  const Base = page.AudioWorkletNode;
  if (typeof Base !== 'function') note('AudioWorkletNode is missing');
  else {
    page.AudioWorkletNode = new Proxy(Base, {
      construct(target, args, newTarget) {
        const node = Reflect.construct(target, args, newTarget);
        if (args[1] === NAME) {
          try {
            watch(args[0], args[2]?.processorOptions);
          } catch (error) {
            note(error);
          }
        }
        return node;
      },
    });
  }
  try {
    page.document?.addEventListener?.('visibilitychange', () => mark('hidden', page.document.hidden), {
      passive: true,
    });
  } catch (error) {
    note(error);
  }

  page.yoibiRingProbe = () => {
    const row = {
      v: VERSION, ready: false, ms: now(), epoch, nodes, rate: null, state: null, clock: null,
      hidden: page.document?.hidden ?? null, frames: null, closed: null, beats: null, taken: null,
      written: null, gaps: null, filled: null, gulp: null, delay: null, torn, trace: status, errors: errors.length,
    };
    const ring = current;
    if (!ring) return row;
    try {
      row.rate = ring.ctx.sampleRate;
      row.state = ring.ctx.state;
      row.clock = ring.ctx.currentTime;
      row.frames = ring.frames;
      // Once its context has closed, the program may give the ring's memory to something else.
      if (ring.closed || row.state === 'closed') {
        ring.closed = true;
        return row;
      }
      const { view } = ring;
      row.closed = Atomics.load(view, CLOSED);
      if (row.closed !== 0) {
        ring.closed = true;
        return row;
      }
      for (let i = 0; i < 4 && !row.ready; i++) {
        // TAKEN before BEATS, and TAKEN again: then BEATS is ahead by at most the beat in flight.
        const taken = Atomics.load(view, TAKEN), beats = Atomics.load(view, BEATS);
        const written = Atomics.load(view, WRITTEN), gaps = Atomics.load(view, GAPS);
        if (Atomics.load(view, TAKEN) !== taken) {
          torn++;
          continue;
        }
        Object.assign(row, {
          beats, taken, written, gaps, filled: (written - taken) >>> 0,
          gulp: Atomics.load(view, GULP), delay: Atomics.load(view, DELAY), ready: true,
        });
      }
      row.torn = torn;
    } catch (error) {
      note(error);
      row.errors = errors.length;
    }
    return row;
  };

  page.finishYoibiRingProbe = () => new Promise(resolve => {
    const told = extra => resolve({ v: VERSION, nodes, events, eventsLost: lost, errors, ...extra });
    const mine = worker;
    if (!mine) return told({ status });
    worker = null;
    const timer = setTimeout(() => {
      mine.terminate();
      status = 'stopped';
      told({ status: 'no answer' });
    }, ANSWER_MS);
    mine.onmessage = ({ data }) => {
      if (data?.type !== 'dump') return;
      clearTimeout(timer);
      mine.terminate();
      const was = status;
      status = 'stopped';
      told({ status: was === 'running' ? 'done' : `done after ${was}`, ...data, type: undefined });
    };
    try {
      mine.postMessage({ type: 'finish' });
    } catch (error) {
      clearTimeout(timer);
      mine.terminate();
      told({ status: `failed: ${error?.name ?? 'postMessage'}` });
    }
  });
}

const QUANTUM = 128;
const diff = (a, b) => (a - b) >>> 0;
const round = x => (Number.isFinite(x) ? Math.round(x * 100) / 100 : null);
const least = xs => (xs.length ? Math.min(...xs) : null);
const most = xs => (xs.length ? Math.max(...xs) : null);
// A beat in flight at either end moves a count by up to 128; a dry spell is never less than none.
const bounds = (frames, rate) => {
  if (frames === null) return { frames: null, lo: null, hi: null, quietMs: null };
  const n = Math.max(0, frames);
  return { frames: n, lo: Math.max(0, frames - QUANTUM), hi: frames + QUANTUM, quietMs: rate ? round((n / rate) * 1000) : null };
};
const median = xs => {
  if (!xs.length) return null;
  const s = [...xs].sort((a, b) => a - b);
  return s.length % 2 ? s[s.length >> 1] : (s[s.length / 2 - 1] + s[s.length / 2]) / 2;
};

/**
 * Sums up polled rows and, if there is one, the trace from finishYoibiRingProbe. Frames come with
 * bounds of ±128, the most that a beat in flight at either end can hide or add. Time that can not
 * be judged is counted as unknown, never as quiet.
 */
export function summarizeRing(samples = [], trace = null) {
  const rows = Array.isArray(samples) ? samples.filter(r => r && Number.isFinite(r.ms)) : [];
  const rate = rows.find(r => r.rate > 0)?.rate ?? null;
  const turns = (Array.isArray(trace?.events) ? trace.events : []).filter(e => e.kind !== 'node');
  const ready = r => r.ready === true && [r.beats, r.taken, r.written, r.gaps].every(Number.isInteger);
  const plausible = r => !(r.frames > 0) || r.filled <= r.frames;
  const time = { running: 0, intended: 0, startup: 0, unknown: 0, unready: 0, switch: 0 };
  const gaps = { running: 0, intended: 0, startup: 0 };
  const audit = { negative: 0, implausible: 0, ratios: [] };

  const steps = [];
  for (let i = 1; i < rows.length; i++) {
    const a = rows[i - 1], b = rows[i], ms = b.ms - a.ms, step = { i, ms };
    if (!(ms > 0)) step.kind = 'unknown';
    else if (!ready(a) || !ready(b)) step.kind = 'unready';
    else if (a.epoch !== b.epoch) step.kind = 'switch';
    else {
      Object.assign(step, {
        beats: diff(b.beats, a.beats), taken: diff(b.taken, a.taken),
        written: diff(b.written, a.written), gaps: diff(b.gaps, a.gaps),
      });
      step.est = QUANTUM * step.beats - step.taken;
      const ceiling = rate ? (ms * rate) / QUANTUM / 1000 * 1.1 + 16 : Infinity;
      if (step.beats > ceiling || step.gaps > step.beats + 1 || !plausible(a) || !plausible(b)) {
        step.kind = 'unknown';
        audit.implausible++;
      } else if (step.est < -QUANTUM) {
        // With beats of 128 frames and the reads in this order, this can not happen.
        step.kind = 'unknown';
        audit.negative++;
      } else if (a.hidden === true || b.hidden === true || a.state !== 'running' || b.state !== 'running' ||
        turns.some(e => e.ms >= a.ms && e.ms <= b.ms)) step.kind = 'intended';
      else if (a.taken === 0) step.kind = 'startup';
      else step.kind = 'running';
      if (step.kind in gaps) gaps[step.kind] += step.gaps;
      if (step.kind === 'running' && step.beats >= 8 &&Number.isFinite(a.clock) && Number.isFinite(b.clock)) {
        audit.ratios.push(((b.clock - a.clock) * rate) / step.beats);
      }
    }
    time[step.kind] += ms;
    steps.push(step);
  }

  // Not taken so far, along each unbroken stretch of running steps. Row j ends step j - 1.
  const level = new Array(rows.length).fill(null);
  const stepAt = j => steps[j - 1];
  for (const s of steps) if (s.kind === 'running') level[s.i] = (level[s.i - 1] ?? 0) + s.est;
  for (const s of steps) if (s.kind === 'running' && level[s.i - 1] === null) level[s.i - 1] = 0;
  const dry = s => s?.kind === 'running' && (s.est > QUANTUM || s.gaps > 0);
  const calm = s => s?.kind === 'running' && !dry(s);

  const episodes = [];
  let since = null, peak = null;
  const restart = (ms, from) => { since = { ms, from }; peak = null; };
  for (let k = 0; k < steps.length; k++) {
    const s = steps[k];
    const row = rows[s.i];
    if (s.kind !== 'running') {
      const from = { intended: 'resume', startup: 'flow' }[s.kind] ?? s.kind;
      if (s.kind !== 'unready' || since) restart(row.ms, from);
      continue;
    }
    if (!since) restart(rows[s.i - 1].ms, 'flow');
    if (!dry(s)) {
      peak = Math.max(peak ?? 0, rows[s.i - 1].filled, row.filled);
      continue;
    }
    let e = k;
    while (dry(steps[e + 1])) e++;
    const start = s.i - 1, end = steps[e].i;
    const before = [level[start]], after = [level[end]];
    for (let j = start; j > start - 2 && calm(stepAt(j)); j--) before.push(level[j - 1]);
    for (let j = end; j < end + 2 && calm(steps[j]); j++) after.push(level[j + 1]);
    const frames = least(after) - least(before);
    const span = steps.slice(k, e + 1);
    const sum = key => span.reduce((n, x) => n + x[key], 0);
    const ms = rows[end].ms - rows[start].ms;
    episodes.push({
      epoch: rows[start].epoch, fromMs: rows[start].ms, toMs: rows[end].ms, ms: round(ms),
      gaps: sum('gaps'), ...bounds(frames, rate),
      beats: sum('beats'), written: sum('written'),
      writerShare: rate && ms > 0 ? round(sum('written') / ((rate * ms) / 1000)) : null,
      filledBefore: rows[start].filled, filledAfter: rows[end].filled, peakBefore: peak,
      sinceMs: round(rows[start].ms - since.ms), since: since.from,
      cut: !calm(stepAt(start)) || !calm(steps[end]),
    });
    restart(rows[end].ms, 'episode');
    k = e;
  }

  const readyRows = rows.filter(r => ready(r) && plausible(r));
  const byEpoch = new Map();
  for (const r of readyRows) {
    const span = byEpoch.get(r.epoch) ?? { first: r.gaps, last: r.gaps };
    span.last = r.gaps;
    byEpoch.set(r.epoch, span);
  }
  const total = [...byEpoch.values()].reduce((n, x) => n + diff(x.last, x.first), 0);
  const polls = rows.slice(1).map((r, i) => r.ms - rows[i].ms);
  const clock = audit.ratios.length
    ? { n: audit.ratios.length, median: round(median(audit.ratios)), min: round(least(audit.ratios)), max: round(most(audit.ratios)) }
    : null;
  return {
    meaning: 'frames the worklet did not take from the ring (128 × ΔBEATS − ΔTAKEN), not silence measured at the speakers',
    rate,
    rows: {
      n: rows.length, ready: readyRows.length, fromMs: rows[0]?.ms ?? null, toMs: rows.at(-1)?.ms ?? null,
      pollMedianMs: round(median(polls)), pollMaxMs: round(most(polls)),
      epochs: byEpoch.size, torn: most(rows.map(r => r.torn ?? 0)),
    },
    timeMs: Object.fromEntries(Object.entries(time).map(([k, v]) => [k, round(v)])),
    // Gaps seen across steps that could not be judged (unready, unknown, switch) stay unjudged.
    gaps: { total, ...gaps, unjudged: total - gaps.running - gaps.intended - gaps.startup },
    peakFilled: most(readyRows.map(r => r.filled)),
    quantum: {
      assumed: QUANTUM, clock, negative: audit.negative, implausible: audit.implausible,
      ok: audit.negative === 0 && (!clock || Math.abs(clock.median - QUANTUM) <= 8),
    },
    episodes,
    trace: summarizeTrace(trace, rate),
  };
}

function summarizeTrace(trace, rate) {
  if (!trace) return null;
  const episodes = Array.isArray(trace.episodes) ? trace.episodes : [];
  const gaps = [];
  let negative = 0;
  for (const episode of episodes) {
    const r = episode.rows ?? [];
    const level = [0];
    const filled = r.map(x => diff(x[3], x[2]));
    for (let i = 1; i < r.length; i++) {
      const est = QUANTUM * diff(r[i][1], r[i - 1][1]) - diff(r[i][2], r[i - 1][2]);
      if (est < -QUANTUM) negative++;
      level.push(level[i - 1] + est);
    }
    const changes = [];
    for (let i = 1; i < r.length; i++) if (r[i][4] !== r[i - 1][4]) changes.push(i);
    // Where the last dry spell ended: what came before it is no baseline for the next one.
    let floor = 0;
    for (let n = 0; n < changes.length;) {
      // TAKEN stands still while the worklet is dry. Drains with no sample of it moving between them can
      // not be told apart, so they make one entry, as do drains that one sample saw at once.
      const k = changes[n];
      let next, resume;
      do {
        next = changes[++n] ?? r.length;
        resume = changes[n - 1] + 1;
        while (resume < next && r[resume][2] === r[resume - 1][2]) resume++;
      } while (resume === next && n < changes.length);
      const resumed = resume < next, count = diff(r[changes[n - 1]][4], r[k - 1][4]), one = resumed && count === 1;
      const start = floor;
      floor = resumed ? resume : next;
      let wrote = k - 1;
      while (wrote > start && r[wrote][3] === r[wrote - 1][3]) wrote--;
      let back = k;
      while (back < r.length && r[back][3] === r[back - 1][3]) back++;
      const frames = resumed
        ? least(level.slice(resume, Math.min(resume + 3, next))) - least(level.slice(Math.max(start, k - 3), k))
        : null;
      let late = 0;
      for (let i = Math.max(start + 1, k - 1); i < (resumed ? resume + 1 : next); i++) {
        late = Math.max(late, r[i][0] - r[i - 1][0]);
      }
      gaps.push({
        epoch: episode.epoch, atMs: r[k][0], seenWithinMs: round(r[k][0] - r[k - 1][0]), gaps: count,
        writerQuietMs: wrote > start ? round(r[k - 1][0] - r[wrote][0]) : null,
        writerQuietAtLeastMs: wrote > start || k - 1 === start ? null : round(r[k - 1][0] - r[start][0]),
        writerBackMs: back < r.length ? round(r[back][0] - r[k][0]) : null,
        filledBefore: filled[k - 1], peakBefore: most(filled.slice(start, k)),
        // Spans and beats of one entry for several drains would count the flow between them as dry.
        resumed, dryMs: one ? { lo: round(Math.max(0, r[resume - 1][0] - r[k][0])), hi: round(r[resume][0] - r[k - 1][0]) } : null,
        ...bounds(frames, rate),
        beatsWhileDry: one ? diff(r[resume][1], r[k][1]) : null,
        peakAfter: resumed ? most(filled.slice(resume, next)) : null,
        nextMs: resumed && next < r.length ? round(r[next][0] - r[resume][0]) : null,
        samplerMaxDtMs: round(late),
        truncated: episode.truncated === true && !resumed,
      });
    }
  }
  const log = Array.isArray(trace.gapLog) ? trace.gapLog : [];
  const betweenMs = [];
  for (let i = 1; i < log.length; i++) if (log[i][2] === log[i - 1][2]) betweenMs.push(round(log[i][0] - log[i - 1][0]));
  const sampler = trace.sampler ?? null;
  return {
    status: trace.status ?? null, sampler, kept: episodes.length, dropped: sampler?.dropped ?? null,
    logged: log.length, betweenMs, negative, gaps,
  };
}
