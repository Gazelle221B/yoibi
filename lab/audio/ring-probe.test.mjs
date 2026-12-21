import test, { afterEach, beforeEach } from 'node:test';
import assert from 'node:assert/strict';
import { resolveObjectURL } from 'node:buffer';
import { installRingProbe, summarizeRing } from './ring-probe.mjs';

const FRAMES = 16_384, RATE = 48_000, BEAT_MS = (128 / RATE) * 1000;
const WRITTEN = 0, TAKEN = 1, BEATS = 2, GAPS = 3, CLOSED = 4;

// The real worklet, as tests/audio.test.mjs runs it.
let Processor;
globalThis.AudioWorkletProcessor = class { port = { postMessage() {} }; };
globalThis.registerProcessor = (name, type) => { Processor = type; };
await import('../../web/audio-worklet.js');

const clock = { t: 0 };
const fakePerformance = { now: () => clock.t, timeOrigin: 1_000 };
const realPerformance = Object.getOwnPropertyDescriptor(globalThis, 'performance');
const tasks = [];
const pump = (limit = 1) => { for (let i = 0; i < limit && tasks.length; i++) tasks.shift()(); };
let world;

class FakeContext extends EventTarget {
  state = 'running';
  sampleRate = RATE;
  frames = 0;
  get currentTime() { return this.frames / this.sampleRate; }
  set(state) { this.state = state; this.dispatchEvent(new Event('statechange')); }
}
class BaseNode {
  constructor(context, name, options) {
    if (name === 'broken') throw new RangeError('no such processor');
    Object.assign(this, { context, name, options });
  }
}
// Joins the probe's worker script in this thread, with time that passes only while it waits.
const workers = [];
class FakeWorker {
  inbox = [];
  constructor(url, options) {
    if (globalThis.refuseWorker) throw new DOMException('blocked', 'SecurityError');
    Object.assign(this, { url, options });
    workers.push(this);
    this.ready = resolveObjectURL(url).text().then(source => {
      const self = { postMessage: data => tasks.push(() => this.onmessage?.({ data })) };
      const atomics = {
        load: Atomics.load,
        wait(cell, at, value, ms) {
          if (Atomics.load(cell, at) !== value) return 'not-equal';
          world ? world.advance(ms) : (clock.t += ms);
          return 'timed-out';
        },
      };
      if (!globalThis.deafWorker) {
        new Function('self', 'performance', 'Atomics', 'setTimeout', source)(self, fakePerformance, atomics,
          fn => tasks.push(fn));
      }
      this.self = self;
      for (const data of this.inbox) tasks.push(() => self.onmessage?.({ data }));
      this.inbox = null;
    });
  }
  postMessage(data) {
    if (this.inbox) this.inbox.push(data);
    else tasks.push(() => this.self.onmessage?.({ data }));
  }
  terminate() { this.terminated = true; }
}

beforeEach(() => {
  clock.t = 0;
  tasks.length = workers.length = 0;
  world = undefined;
  Object.defineProperty(globalThis, 'performance', { value: fakePerformance, configurable: true, writable: true });
  Object.assign(globalThis, {
    top: globalThis, AudioWorkletNode: BaseNode, Worker: FakeWorker, refuseWorker: false, deafWorker: false,
    document: Object.assign(new EventTarget(), { hidden: false }),
  });
});
afterEach(() => {
  Object.defineProperty(globalThis, 'performance', realPerformance);
  for (const name of ['yoibiRingProbe', 'finishYoibiRingProbe', 'top', 'document', 'Worker']) delete globalThis[name];
});

function makeRing() {
  const buffer = new SharedArrayBuffer(1 << 18), words = 1024, samples = 8192;
  return { buffer, control: new Int32Array(buffer, words, 7), options: { buffer, words, samples, frames: FRAMES } };
}

/** A context whose worklet is the real one, and a feeder that keeps 45 ms ahead unless it stalls. */
function makeWorld({ begin = 100, stalls = [], ahead = 2160 } = {}) {
  const ring = makeRing(), ctx = new FakeContext();
  const processor = new Processor({ processorOptions: ring.options });
  const lost = [];
  let next = 0, flowed = false;
  const { control } = ring;
  const beat = () => {
    if (clock.t >= begin && !stalls.some(([a, b]) => clock.t >= a && clock.t < b)) {
      while (((control[WRITTEN] - control[TAKEN]) | 0) + 128 <= ahead) Atomics.add(control, WRITTEN, 128);
    }
    const before = control[TAKEN];
    processor.process([], [[new Float32Array(128), new Float32Array(128)]]);
    ctx.frames += 128;
    const took = (control[TAKEN] - before) | 0;
    if (flowed && took < 128) lost.push([clock.t, 128 - took]);
    flowed ||= took > 0;
  };
  return {
    ...ring, ctx, processor,
    advance(ms) {
      const end = clock.t + ms;
      for (; next <= end; next += BEAT_MS) {
        clock.t = Math.max(clock.t, next);
        if (ctx.state === 'running') beat();
      }
      clock.t = end;
    },
    truth: (from, to) => lost.filter(([t]) => t >= from && t < to).reduce((n, [, x]) => n + x, 0),
  };
}

test('only the speakers of the top frame are watched, and nothing is written', async () => {
  globalThis.top = {};
  installRingProbe({ trace: false });
  assert.equal(globalThis.yoibiRingProbe, undefined, 'a frame inside the page is left alone');
  assert.equal(globalThis.AudioWorkletNode, BaseNode);

  globalThis.top = globalThis;
  installRingProbe();
  const nothing = globalThis.yoibiRingProbe();
  assert.equal(nothing.ready, false);
  assert.equal(nothing.trace, 'off');
  for (const key of ['rate', 'beats', 'taken', 'written', 'gaps', 'filled', 'state']) assert.equal(nothing[key], null, key);

  const ring = makeRing(), ctx = new FakeContext();
  const other = new AudioWorkletNode(ctx, 'someone-else', { processorOptions: ring.options });
  assert.equal(globalThis.yoibiRingProbe().epoch, -1);
  assert.throws(() => new AudioWorkletNode(ctx, 'broken', {}), RangeError, 'errors pass through as they were');
  new AudioWorkletNode(ctx, 'yoibi-speakers', {});
  assert.equal(globalThis.yoibiRingProbe().epoch, -1, 'options without a ring are noted, not fatal');
  assert.equal(globalThis.yoibiRingProbe().errors, 1);

  ring.control.set([5, -16, 900, 3]);
  const node = new AudioWorkletNode(ctx, 'yoibi-speakers', { processorOptions: ring.options });
  assert.ok(node instanceof BaseNode && other instanceof BaseNode);
  assert.equal(node.options.processorOptions, ring.options);
  const bytes = new Uint8Array(ring.buffer).slice();
  clock.t = 12.5;
  const row = globalThis.yoibiRingProbe();
  assert.deepEqual(
    [row.ready, row.ms, row.epoch, row.rate, row.state, row.hidden, row.beats, row.taken, row.written, row.gaps, row.filled],
    [true, 12.5, 0, RATE, 'running', false, 900, 2 ** 32 - 16, 5, 3, 21],
  );
  assert.equal(JSON.stringify(row).includes('1024'), false, 'no addresses');
  assert.deepEqual(new Uint8Array(ring.buffer), bytes, 'reading writes nothing');

  Atomics.store(ring.control, CLOSED, 1);
  assert.equal(globalThis.yoibiRingProbe().ready, false);
  Atomics.store(ring.control, CLOSED, 0);
  ctx.set('closed');
  ring.control.fill(-1);
  const gone = globalThis.yoibiRingProbe();
  assert.deepEqual([gone.ready, gone.state, gone.beats], [false, 'closed', null], 'freed memory is not read');

  const again = makeRing();
  new AudioWorkletNode(new FakeContext(), 'yoibi-speakers', { processorOptions: again.options });
  const next = globalThis.yoibiRingProbe();
  assert.deepEqual([next.ready, next.epoch, next.nodes], [true, 1, 2]);
  const end = await globalThis.finishYoibiRingProbe();
  assert.equal(end.status, 'off');
  assert.deepEqual(end.events.map(e => [e.kind, e.value, e.epoch]),
    [['node', 'running', 0], ['state', 'closed', 0], ['node', 'running', 1]]);
});

test('a stalled feeder is found by polling and by the trace, within a beat of the truth', async () => {
  installRingProbe({ trace: true });
  const stalls = [[1000, 1150], [3000, 3080]];
  world = makeWorld({ stalls });
  const { ctx, processor } = world;
  new AudioWorkletNode(ctx, 'yoibi-speakers', { processorOptions: world.options });
  await workers[0].ready;
  const hide = hidden => {
    document.hidden = hidden;
    document.dispatchEvent(new Event('visibilitychange'));
  };
  // What web/audio.js does when the tab is hidden for a while and shown again.
  const script = [
    [2000, () => { hide(true); processor.port.onmessage({ data: 'rest' }); }],
    [2150, () => ctx.set('suspended')],
    [2500, () => { hide(false); processor.port.onmessage({ data: 'play' }); ctx.set('running'); }],
  ];
  const rows = [];
  let polled = -Infinity;
  while (clock.t < 4000) {
    if (tasks.length) pump();
    else world.advance(2);
    while (script.length && clock.t >= script[0][0]) script.shift()[1]();
    if (clock.t - polled >= 20) {
      rows.push(globalThis.yoibiRingProbe());
      polled = clock.t;
    }
  }
  assert.equal(rows.at(-1).trace, 'running');
  const finishing = globalThis.finishYoibiRingProbe();
  pump(100);
  const trace = await finishing;
  assert.equal(trace.status, 'done');
  assert.ok(workers[0].terminated);
  assert.ok(JSON.stringify(trace).length < 200_000);
  assert.equal(JSON.stringify(trace).includes('buffer'), false);

  const sum = summarizeRing(rows, trace);
  const truth = stalls.map(([a, b]) => world.truth(a, b + 200));
  assert.ok(truth[0] > 4000 && truth[1] > 1000, `${truth}`);
  assert.equal(sum.gaps.total, 2);
  assert.equal(sum.gaps.running, 2);
  assert.ok(sum.timeMs.startup > 0 && sum.timeMs.intended >= 450, JSON.stringify(sum.timeMs));
  assert.equal(sum.timeMs.unknown, 0);
  assert.equal(sum.episodes.length, 2, 'the rest of a hidden tab is no episode');
  sum.episodes.forEach((episode, i) => {
    assert.ok(episode.lo <= truth[i] && truth[i] <= episode.hi, `${i}: ${JSON.stringify(episode)} ${truth[i]}`);
    assert.ok(episode.beats > 0 && episode.gaps === 1 && !episode.cut);
  });
  assert.equal(sum.episodes[0].since, 'flow');
  assert.equal(sum.episodes[1].since, 'resume');
  assert.ok(sum.episodes[1].sinceMs > 400 && sum.episodes[1].sinceMs < 600, `${sum.episodes[1].sinceMs}`);
  assert.ok(sum.peakFilled >= 2000 && sum.peakFilled <= 2160);
  assert.equal(sum.quantum.ok, true);
  assert.ok(Math.abs(sum.quantum.clock.median - 128) < 1);

  const fine = sum.trace;
  assert.equal(fine.status, 'done');
  assert.equal(fine.sampler.mode, 'wait');
  assert.ok(fine.sampler.samples > 1500 && fine.sampler.maxDt <= 3, JSON.stringify(fine.sampler));
  assert.deepEqual([fine.kept, fine.dropped, fine.logged, fine.negative], [2, 0, 2, 0]);
  assert.ok(Math.abs(fine.betweenMs[0] - 2000) < 60, `${fine.betweenMs}`);
  fine.gaps.forEach((gap, i) => {
    assert.ok(gap.resumed && Math.abs(gap.frames - truth[i]) <= 128, `${i}: ${gap.frames} ${truth[i]}`);
    const [from, to] = stalls[i];
    // About 2032 frames were left when the writer stopped: 42 ms, less what the samples miss.
    assert.ok(gap.writerQuietMs >= 34 && gap.writerQuietMs <= 44 && gap.atMs - from < 46, JSON.stringify(gap));
    assert.ok(Math.abs(gap.atMs + gap.writerBackMs - to) < 6, `${gap.atMs} ${gap.writerBackMs}`);
    // Dry from the gap until a beat after the writer came back.
    const dry = to - gap.atMs;
    assert.ok(gap.dryMs.lo <= dry + 3 && gap.dryMs.hi >= dry, JSON.stringify(gap.dryMs));
    assert.ok(Math.abs(gap.quietMs - dry) < 3, `${gap.quietMs} ${dry}`);
    assert.ok(gap.beatsWhileDry > 0 && gap.filledBefore < 256 && gap.peakBefore >= 1900);
    assert.ok(gap.samplerMaxDtMs <= 3 && !gap.truncated);
  });
});

test('counters wrap, a beat in flight is no gap, and what can not be judged stays unknown', () => {
  const row = (ms, beats, taken, gaps = 0, more = {}) => ({
    ready: true, ms, epoch: 0, rate: RATE, state: 'running', hidden: false, frames: FRAMES,
    beats: beats >>> 0, taken: taken >>> 0, written: (taken + 2000) >>> 0, gaps, filled: 2000, ...more,
  });
  const top = 2 ** 32;
  // Every 100 ms, 37.5 beats. A snapshot may count the beat in flight before its frames.
  const calm = [];
  for (let i = 0; i < 40; i++) {
    const beats = top - 600 + Math.floor(i * 37.5) + (i % 3 === 1 ? 1 : 0);
    calm.push(row(i * 100, beats, (top - 700) * 128 + Math.floor(i * 37.5) * 128));
  }
  const quiet = summarizeRing(calm);
  assert.equal(quiet.episodes.length, 0, JSON.stringify(quiet.episodes[0]));
  assert.equal(quiet.timeMs.running, 3900);
  assert.equal(quiet.quantum.negative, 0);

  // A gap of 1000 frames, across the wrap of BEATS.
  const dry = calm.map(r => ({ ...r }));
  for (let i = 20; i < 40; i++) {
    dry[i] = row(i * 100, calm[i].beats, calm[i].taken - 1000, 1);
  }
  const [episode] = summarizeRing(dry).episodes;
  assert.ok(episode.lo <= 1000 && 1000 <= episode.hi && episode.gaps === 1, JSON.stringify(episode));
  assert.ok(Math.abs(episode.quietMs - 1000 / 48) < 3);

  // A device that takes 256 frames a beat breaks the premise, and says so.
  const wide = calm.map((r, i) => ({ ...r, taken: (r.taken + i * 37 * 128) >>> 0 }));
  const odd = summarizeRing(wide);
  assert.equal(odd.quantum.ok, false);
  assert.ok(odd.quantum.negative > 30 && odd.timeMs.unknown > 3000);

  const mixed = [
    { ready: false, ms: 0, epoch: -1 },
    row(100, 1000, 0, 0, { state: 'suspended' }),
    row(200, 1037, 0),
    row(300, 1075, 128 * 30),
    row(400, 1112, 128 * 67, 0, { filled: FRAMES + 1 }),
    row(500, 1150, 128 * 105, 2),
    { ...row(600, 3, 3 * 128), epoch: 1 },
    { ready: false, ms: 700, epoch: 1, state: 'closed' },
  ];
  const parts = summarizeRing(mixed);
  assert.deepEqual(parts.timeMs, { running: 0, intended: 100, startup: 100, unknown: 200, unready: 200, switch: 100 });
  assert.equal(parts.gaps.unjudged, 2, 'gaps seen where nothing can be judged are not dropped');
  assert.equal(parts.episodes.length, 0);
  assert.equal(summarizeRing([]).rate, null);
});

test('a page that refuses the worker keeps its sound and says why', async t => {
  globalThis.refuseWorker = true;
  installRingProbe({ trace: true });
  const ring = makeRing();
  ring.control.set([2000, 128, 1]);
  new AudioWorkletNode(new FakeContext(), 'yoibi-speakers', { processorOptions: ring.options });
  const row = globalThis.yoibiRingProbe();
  assert.deepEqual([row.ready, row.trace], [true, 'failed: SecurityError']);
  assert.equal((await globalThis.finishYoibiRingProbe()).status, 'failed: SecurityError');

  for (const name of ['yoibiRingProbe', 'finishYoibiRingProbe']) delete globalThis[name];
  globalThis.AudioWorkletNode = BaseNode;
  globalThis.refuseWorker = false;
  globalThis.deafWorker = true;
  installRingProbe({ trace: true });
  await workers[0].ready;
  assert.equal(globalThis.yoibiRingProbe().trace, 'starting', 'a worker that never ran is not called running');
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const finishing = globalThis.finishYoibiRingProbe();
  t.mock.timers.tick(5_000);
  const end = await finishing;
  assert.equal(end.status, 'no answer');
  assert.ok(workers[0].terminated);
});

test('the probe needs nothing from its module, as addInitScript sends it', async () => {
  const { createContext, runInContext } = await import('node:vm');
  class Node { constructor(context, name, options) { Object.assign(this, { context, name, options }); } }
  const sandbox = { performance: fakePerformance, AudioWorkletNode: Node };
  sandbox.top = sandbox.globalThis = sandbox;
  createContext(sandbox);
  runInContext(`(${installRingProbe})(${JSON.stringify({ trace: false })})`, sandbox);
  const ring = makeRing();
  ring.control.set([700, 100, 9]);
  runInContext('new AudioWorkletNode({ sampleRate: 44100, state: "running", currentTime: 0 }, "yoibi-speakers", opts)',
    Object.assign(sandbox, { opts: { processorOptions: ring.options } }));
  const row = runInContext('yoibiRingProbe()', sandbox);
  assert.deepEqual([row.ready, row.rate, row.filled, row.hidden], [true, 44_100, 600, null]);
});

/** Rows as the probe's worker keeps them, read only at the given times: the worker was late in between. */
function sampleAt(times, options) {
  world = makeWorld(options);
  const { control } = world;
  return times.map(t => {
    world.advance(t - clock.t);
    return [t, control[BEATS] >>> 0, control[TAKEN] >>> 0, control[WRITTEN] >>> 0, control[GAPS] >>> 0];
  });
}
const range = (from, to, step = 2) => Array.from({ length: Math.ceil((to - from) / step) }, (_, i) => from + i * step);
const fine = (rows, truncated = false) =>
  summarizeRing([{ ms: 0, rate: RATE }], { status: 'done', episodes: [{ epoch: 0, truncated, rows }], gapLog: [] }).trace;

test('drains the worker did not see apart stay one entry, with nothing negative or made up', () => {
  // The writer stalls twice; the second drain comes about 55 ms after the worklet took again.
  const stalls = [[1000, 1100], [1110, 1200]];
  const holes = {
    // A change in each of two neighbouring samples, as in trace.gaps[2] and [3] of the long run.
    neighbours: [...range(150, 990), 1120, 1170, ...range(1172, 1500)],
    // Both drains in one sample.
    together: [...range(150, 990), ...range(1250, 1500)],
    // The first drain seen well, then dry samples and none of the worklet taking before the second.
    unresumed: [...range(150, 1060), 1170, ...range(1172, 1500)],
  };
  for (const [name, times] of Object.entries(holes)) {
    const rows = sampleAt(times, { stalls });
    const truth = world.truth(900, 1500);
    const { gaps } = fine(rows);
    assert.equal(gaps.length, 1, `${name}: ${JSON.stringify(gaps)}`);
    const [gap] = gaps;
    assert.equal(gap.gaps, 2, name);
    assert.ok(gap.resumed && gap.lo <= truth && truth <= gap.hi, `${name}: ${truth} ${JSON.stringify(gap)}`);
    assert.ok(Math.abs(gap.quietMs - (truth / RATE) * 1000) < 3, name);
    assert.deepEqual([gap.dryMs, gap.beatsWhileDry], [null, null], `${name}: no dry span across the flow between`);
    assert.ok(gap.peakBefore >= 1900 && gap.peakAfter >= 1900, `${name}: ${JSON.stringify(gap)}`);
    assert.ok(gap.writerQuietMs !== null || gap.writerQuietAtLeastMs !== null || gap.atMs - 990 > 100, name);
    assert.doesNotMatch(JSON.stringify(gap), /:-/, name);
  }

  // Seen apart, the two are two entries whose frames add up, with windows that do not overlap.
  const rows = sampleAt(range(150, 1500), { stalls });
  const truth = [world.truth(900, 1105), world.truth(1105, 1500)];
  const { gaps } = fine(rows);
  assert.equal(gaps.length, 2, JSON.stringify(gaps));
  gaps.forEach((gap, i) => {
    assert.ok(gap.gaps === 1 && gap.resumed && gap.lo <= truth[i] && truth[i] <= gap.hi, `${i}: ${truth[i]} ${JSON.stringify(gap)}`);
    assert.ok(gap.dryMs.lo <= gap.dryMs.hi && gap.beatsWhileDry > 0 && gap.writerQuietMs >= 34, JSON.stringify(gap));
  });
  assert.ok(Math.abs(gaps[0].frames + gaps[1].frames - truth[0] - truth[1]) <= 128);
  assert.ok(gaps[1].atMs - gaps[0].atMs > 100 && gaps[0].nextMs > 40, JSON.stringify(gaps));
  assert.doesNotMatch(JSON.stringify(gaps), /:-/);

  // Kept until the end without the worklet taking again: counted, never measured.
  const cut = fine(sampleAt(range(150, 1180), { stalls }), true).gaps;
  assert.deepEqual(cut.map(g => [g.gaps, g.resumed, g.truncated]), [[1, true, false], [1, false, true]]);
  for (const key of ['frames', 'lo', 'hi', 'quietMs', 'dryMs', 'beatsWhileDry', 'peakAfter', 'nextMs']) {
    assert.equal(cut[1][key], null, key);
  }
  assert.ok(cut[1].peakBefore >= 1900 && cut[1].writerQuietMs >= 34, JSON.stringify(cut[1]));
  assert.doesNotMatch(JSON.stringify(cut), /:-/);
});

test('a drain of no frames between beats in flight is no less than none', () => {
  // Each sample before the drain counts the beat in flight before its frames: 128 too many.
  const row = (t, beats, taken, gaps = 0) => [t, beats, taken, taken + 2000, gaps];
  const rows = [
    row(0, 100, 12_800), row(3, 102, 12_928), row(6, 103, 13_056), row(9, 104, 13_184), row(12, 105, 13_312, 1),
    row(15, 106, 13_568, 1), row(18, 107, 13_696, 1), row(21, 108, 13_824, 1),
  ];
  const [gap] = fine(rows).gaps;
  assert.deepEqual([gap.frames, gap.lo, gap.hi, gap.quietMs, gap.gaps], [0, 0, 0, 0, 1], JSON.stringify(gap));
  assert.deepEqual([gap.writerQuietMs, gap.writerQuietAtLeastMs, gap.peakBefore], [0, null, 2000]);
});
