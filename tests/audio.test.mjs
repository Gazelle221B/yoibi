import test, { afterEach, beforeEach } from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';

const FRAMES = 16_384;
const WRITTEN = 0, TAKEN = 1, BEATS = 2, GAPS = 3, CLOSED = 4;
const settle = (ms = 5) => new Promise(resolve => setTimeout(resolve, ms));

// ---------------------------------------------------------------- the worklet

class Port {
  sent = [];
  postMessage(data) { this.sent.push(data); this.peer?.onmessage?.({ data }); }
}
let Processor;
globalThis.AudioWorkletProcessor = class { port = new Port(); };
globalThis.registerProcessor = (name, type) => { Processor = { name, type }; };
await import('../web/audio-worklet.js');

/** The program's side of the ring, at odd addresses inside a larger memory. */
function makeRing(start = 0) {
  const buffer = new SharedArrayBuffer(1 << 18);
  const words = 1024, samples = 8192;
  const control = new Int32Array(buffer, words, 7);
  const data = new Float32Array(buffer, samples, FRAMES * 2);
  control[WRITTEN] = control[TAKEN] = start;
  return {
    options: { buffer, words, samples, frames: FRAMES }, control,
    push(count, value) {
      for (let i = 0; i < count; i++) {
        const at = (control[WRITTEN] & (FRAMES - 1)) * 2;
        const x = typeof value === 'function' ? value(i) : value;
        data[at] = x;
        data[at + 1] = -x;
        control[WRITTEN]++;
      }
    },
    get filled() { return (control[WRITTEN] - control[TAKEN]) | 0; },
  };
}
function makeSpeakers(ring) {
  const node = new Processor.type({ processorOptions: ring.options });
  return {
    port: node.port,
    play(quanta) {
      const left = [], right = [];
      let alive = true;
      for (let i = 0; i < quanta; i++) {
        const out = [new Float32Array(128), new Float32Array(128)];
        alive = node.process([], [out], {});
        left.push(...out[0]);
        right.push(...out[1]);
      }
      return { left, right, alive };
    },
  };
}
const smooth = x => x.every((v, i) => i === 0 || Math.abs(v - x[i - 1]) < 0.01);

test('the worklet and the mixer agree on the layout and the rules', async () => {
  const rust = await readFile(new URL('../src/speakers/ring.rs', import.meta.url), 'utf8');
  const js = await readFile(new URL('../web/audio-worklet.js', import.meta.url), 'utf8');
  for (const name of ['WRITTEN', 'TAKEN', 'BEATS', 'GAPS', 'CLOSED', 'HEAD']) {
    const [, there] = rust.match(new RegExp(`const ${name}: \\w+ = (\\d+);`));
    const [, here] = js.match(new RegExp(`\\b${name} = (\\d+)`));
    assert.equal(here, there, name);
  }
  assert.match(rust, /const FRAMES: usize = 16_384;/);
  assert.match(rust, /const STEP: f32 = 1\.0 \/ 128\.0;/);
  assert.match(js, /const STEP = 1 \/ 128;/);
  assert.equal(Processor.name, 'yoibi-speakers');
});

test('samples play in order across the seam of the ring and of its counters', () => {
  for (const start of [0, FRAMES - 100, 0x7fffffff - 100, -100]) {
    const ring = makeRing(start);
    const speakers = makeSpeakers(ring);
    assert.ok(speakers.play(2).left.every(x => x === 0));
    ring.push(1280, i => 1 + i);
    const { left, right } = speakers.play(5);
    assert.ok(left[0] > 0 && left[0] < 0.01, 'starts softly');
    for (let i = 128; i < 640; i++) assert.ok(left[i] === 1 + i && right[i] === -1 - i);
    assert.equal(ring.filled, 640);
    assert.equal(ring.control[BEATS], 7);
    assert.equal(ring.control[GAPS], 0);
  }
});

test('a gap is soft, counted once and followed by a head start', () => {
  const ring = makeRing();
  const speakers = makeSpeakers(ring);
  ring.push(700, 0.5);
  const { left } = speakers.play(8);
  assert.ok(left[400] === 0.5 && left[699] < 0.01 && left.slice(700).every(x => x === 0));
  assert.ok(smooth(left));
  assert.equal(ring.control[GAPS], 1);
  ring.push(511, 0.5);
  assert.ok(speakers.play(3).left.every(x => x === 0));
  ring.push(400, 0.5);
  const again = speakers.play(3).left;
  assert.ok(smooth([0, ...again]) && again.at(-1) === 0.5);
  assert.equal(ring.control[GAPS], 1);
});

test('running dry at a quantum boundary does not count the length of the pause', () => {
  const ring = makeRing();
  const speakers = makeSpeakers(ring);
  const missed = () => ring.control[BEATS] * 128 - ring.control[TAKEN];
  ring.push(512, 0.5);
  speakers.play(4);
  assert.equal(ring.control[GAPS], 1);
  assert.equal(missed(), 0);
  ring.push(512, 0.5);
  const resumed = speakers.play(4);
  assert.ok(resumed.left.every(x => x > 0));
  assert.equal(ring.control[GAPS], 2);
  assert.equal(missed(), 0);
  // The next quantum has too little to resume, even with samples available.
  ring.push(384, 0.5);
  assert.ok(speakers.play(3).left.every(x => x === 0));
  assert.equal(ring.control[GAPS], 2);
  assert.equal(missed(), 384);
  ring.push(256, 0.5);
  speakers.play(4);
  assert.equal(missed(), 384);
});

test('rest fades out, holds the ring, reports once and goes on where it was', () => {
  const ring = makeRing();
  const speakers = makeSpeakers(ring);
  ring.push(4000, 0.5);
  speakers.play(4);
  speakers.port.onmessage({ data: 'rest' });
  const { left, alive } = speakers.play(6);
  assert.ok(alive && smooth([0.5, ...left]) && left.slice(128).every(x => x === 0));
  assert.deepEqual(speakers.port.sent, ['resting']);
  assert.equal(ring.filled, 4000 - 5 * 128);
  speakers.port.onmessage({ data: 'play' });
  const back = speakers.play(2).left;
  assert.ok(smooth([0, ...back]) && back.at(-1) === 0.5);
  assert.equal(ring.control[GAPS], 0);
  Atomics.store(ring.control, CLOSED, 1);
  assert.equal(speakers.play(1).alive, false);
});

// -------------------------------------------------------------------- the page

const page = {};
class FakeContext extends EventTarget {
  state = 'suspended';
  baseLatency = 0.01;
  outputLatency = 0.2;
  destination = {};
  constructor(options = {}) {
    super();
    if (page.refuseRate && options.sampleRate) throw new Error('NotSupportedError');
    this.sampleRate = options.sampleRate ?? 44_100;
    page.contexts.push(this);
    page.log.push('context');
    this.audioWorklet = {
      addModule: async url => {
        page.log.push(`worklet ${url}`);
        if (page.noWorklet) throw new Error('no worklet');
      },
    };
  }
  async resume() { page.log.push('resume'); this.state = 'running'; }
  async suspend() { page.log.push('suspend'); this.state = 'suspended'; }
  async close() { page.log.push('close'); await settle(); this.state = 'closed'; page.log.push('closed'); }
}
class FakeNode {
  port = new Port();
  constructor(context, name, options) {
    Object.assign(this, { context, name, options });
    page.nodes.push(this);
    // The real worklet answers a rest from its own thread.
    this.port.postMessage = data => {
      this.port.sent.push(data);
      if (data === 'rest') setTimeout(() => this.port.onmessage({ data: 'resting' }), 1);
    };
  }
  connect(target) { this.target = target; }
  disconnect() { this.target = undefined; }
}
class FakeWorker {
  sent = [];
  constructor(url, options) {
    if (page.noWorker) throw new Error('no worker');
    Object.assign(this, { url, options });
    page.workers.push(this);
  }
  postMessage(data) { this.sent.push(data); }
  terminate() { this.terminated = true; }
}
function makeWasm() {
  const calls = [];
  return {
    calls,
    speakersOpen(rate, gulp, courier) {
      this.courier = courier;
      calls.push(['open', rate, gulp]);
      return Uint32Array.of(1024, 8192, FRAMES);
    },
    speakersProgram: () => ['the module', 'https://yoibi.test/sea/pkg/yoibi.js'],
    speakersDeliver: (id, bytes) => calls.push(['deliver', id, [...bytes]]),
    speakersMiss: (id, reason) => calls.push(['miss', id, reason]),
    speakersDelay: frames => calls.push(['delay', frames]),
    speakersClose() { calls.push(['close']); page.log.push('released'); },
  };
}
const memory = { buffer: new SharedArrayBuffer(1 << 18) };

let enableAudio, number = 0;
beforeEach(async () => {
  Object.assign(page, {
    contexts: [], nodes: [], workers: [], log: [], requests: [], answers: new Map(),
    noWorklet: false, noWorker: false, refuseRate: false, listeners: new EventTarget(),
  });
  globalThis.AudioContext = FakeContext;
  globalThis.AudioWorkletNode = FakeNode;
  globalThis.Worker = FakeWorker;
  globalThis.location = { href: 'https://yoibi.test/sea/index.html?seed=4' };
  globalThis.document = Object.assign(new EventTarget(), { hidden: false });
  globalThis.addEventListener = (...args) => page.listeners.addEventListener(...args);
  globalThis.removeEventListener = (...args) => page.listeners.removeEventListener(...args);
  globalThis.fetch = (url, { signal }) => new Promise((resolve, reject) => {
    page.requests.push({ url, signal });
    page.answers.set(url.split('/').at(-1), resolve);
    signal.addEventListener('abort', () => reject(signal.reason));
  });
  // Each test starts with a fresh page.
  ({ enableAudio } = await import(`../web/audio.js?${number++}`));
});
let handle;
afterEach(async () => { await handle?.close(); handle = undefined; });

const hide = hidden => {
  document.hidden = hidden;
  document.dispatchEvent(new Event('visibilitychange'));
};

test('a click starts the context before anything is awaited and wires both ends to one ring', async () => {
  const wasm = makeWasm();
  const opening = enableAudio(wasm, memory);
  assert.deepEqual(page.log.slice(0, 2), ['context', 'resume'], 'inside the gesture');
  const twice = enableAudio(wasm, memory);
  handle = await opening;
  assert.equal(await twice, handle);
  assert.equal(page.contexts.length, 1);
  assert.equal(handle.state, 'running');
  assert.ok(page.log.includes('worklet https://yoibi.test/sea/audio-worklet.js'));
  assert.deepEqual(wasm.calls, [['open', 48_000, 480]]);
  const [node] = page.nodes;
  assert.equal(node.name, 'yoibi-speakers');
  assert.equal(node.target, page.contexts[0].destination);
  assert.deepEqual(node.options.outputChannelCount, [2]);
  assert.equal(node.options.processorOptions.buffer, memory.buffer);
  const { words, samples, frames } = node.options.processorOptions;
  assert.deepEqual([words, samples, frames], [1024, 8192, FRAMES]);
  const [worker] = page.workers;
  assert.equal(worker.options.type, 'module');
  assert.deepEqual(worker.sent, [{
    module: 'the module', main: 'https://yoibi.test/sea/pkg/yoibi.js', memory,
  }]);
});

test('the worker joins the program once and feeds one ring after the other', async () => {
  handle = await enableAudio(makeWasm(), memory);
  const script = await (await import('node:buffer')).resolveObjectURL(page.workers[0].url).text();
  const asModule = code => `data:text/javascript,${encodeURIComponent(code)}`;
  const main = asModule(`
    export default async options => { globalThis.heard.push(options); };
    export const speakersFeed = () => { globalThis.heard.push('feed'); if (globalThis.sink) throw Error('sunk'); };`);
  globalThis.heard = [];
  globalThis.self = { postMessage: data => globalThis.heard.push(data) };
  try {
    await import(asModule(script));
    const join = { data: { module: 'm', main, memory: 'shared' } };
    await self.onmessage(join);
    await self.onmessage(join);
    assert.deepEqual(heard, [{ module_or_path: 'm', memory: 'shared' }, 'feed', 'feed']);
    globalThis.sink = true;
    await self.onmessage(join);
    assert.equal(heard.at(-1), 'Error: sunk');
  } finally {
    delete globalThis.self;
    delete globalThis.heard;
    delete globalThis.sink;
  }
});

test('recordings are fetched beside the page, and refusals are reported', async () => {
  const wasm = makeWasm();
  handle = await enableAudio(wasm, memory);
  wasm.calls.length = 0;
  assert.equal(wasm.courier(3, 'thread.ogg'), undefined);
  wasm.courier(12, 'start.ogg');
  wasm.courier(13, 'land.ogg');
  assert.equal(page.requests[0].url, 'https://yoibi.test/sea/assets/songs/thread.ogg');
  page.answers.get('thread.ogg')(new Response(Uint8Array.of(1, 2, 3)));
  assert.deepEqual(wasm.calls, [], 'never from inside the program');
  page.answers.get('start.ogg')(new Response('gone', { status: 404 }));
  page.answers.get('land.ogg')({ ok: true, arrayBuffer: async () => { throw new Error('cut off'); } });
  await settle();
  assert.deepEqual(wasm.calls.sort((a, b) => a[1] - b[1]), [
    ['deliver', 3, [1, 2, 3]], ['miss', 12, 'start.ogg: HTTP 404'], ['miss', 13, 'cut off'],
  ]);
});

test('a page that names no pak never asks for one', async () => {
  const wasm = makeWasm();
  handle = await enableAudio(wasm, memory);
  wasm.calls.length = 0;
  wasm.courier(255, 'yoibi.pak');
  await settle();
  assert.deepEqual(page.requests, []);
  assert.deepEqual(wasm.calls.filter(c => c[0] === 'miss'), [['miss', 255, 'yoibi.pak: not in this build']]);
});

test('the optional pak is fetched from the assets folder, and its absence is only a miss', async () => {
  const wasm = makeWasm();
  document.querySelector = query => (query === 'meta[name="yoibi-extra"]' ? { content: 'yoibi.pak' } : null);
  handle = await enableAudio(wasm, memory);
  wasm.calls.length = 0;
  wasm.courier(255, 'yoibi.pak');
  wasm.courier(254, 'yoibi.pak');
  assert.deepEqual(page.requests.map(r => r.url), [
    'https://yoibi.test/sea/assets/yoibi.pak', 'https://yoibi.test/sea/assets/yoibi.pak',
  ]);
  page.requests.length = 0;
  page.answers.get('yoibi.pak')(new Response('gone', { status: 404 }));
  await settle();
  assert.deepEqual(wasm.calls.filter(c => c[0] === 'miss'), [['miss', 254, 'yoibi.pak: HTTP 404']]);
});

test('a request that is taken back is aborted and says nothing, even when asked for again', async () => {
  const wasm = makeWasm();
  handle = await enableAudio(wasm, memory);
  wasm.calls.length = 0;
  wasm.courier(0, 'heave.ogg');
  const early = page.answers.get('heave.ogg');
  wasm.courier(0, undefined);
  wasm.courier(1, 'home.ogg');
  wasm.courier(0, 'heave.ogg');
  assert.deepEqual(page.requests.map(r => r.signal.aborted), [true, false, false]);
  early(new Response(Uint8Array.of(9)));
  page.answers.get('heave.ogg')(new Response(Uint8Array.of(7)));
  await settle();
  assert.deepEqual(wasm.calls, [['deliver', 0, [7]]]);
  const closed = handle.close();
  assert.ok(page.requests[1].signal.aborted);
  await closed;
  assert.deepEqual(wasm.calls.slice(1), [['close']]);
});

test('a fetch that hangs is given up after half a minute', async t => {
  t.mock.timers.enable({ apis: ['setTimeout', 'setInterval'] });
  const wasm = makeWasm();
  const mine = await enableAudio(wasm, memory);
  wasm.courier(4, 'gulls.ogg');
  t.mock.timers.tick(30_000);
  await new Promise(setImmediate);
  assert.deepEqual(wasm.calls.find(call => call[0] === 'miss'), ['miss', 4, 'gulls.ogg: timeout']);
  assert.deepEqual(wasm.calls.find(call => call[0] === 'delay'), ['delay', 9600]);
  t.mock.timers.reset();
  await mine.close();
});

test('a hidden tab fades out before it sleeps and comes back by itself', async () => {
  handle = await enableAudio(makeWasm(), memory);
  const [context] = page.contexts, [node] = page.nodes;
  hide(true);
  assert.deepEqual(node.port.sent, ['rest']);
  assert.equal(context.state, 'running', 'still fading');
  await settle(20);
  assert.equal(handle.state, 'suspended');
  page.listeners.dispatchEvent(new Event('pointerdown'));
  assert.equal(context.state, 'suspended');
  hide(false);
  await settle();
  assert.equal(handle.state, 'running');
  assert.equal(node.port.sent.at(-1), 'play');
  // A glance at another tab: visible again before the fade is over.
  hide(true);
  hide(false);
  await settle(20);
  assert.equal(handle.state, 'running');
  assert.equal(node.port.sent.at(-1), 'play');
  // The system took the sound away. A touch asks for it again.
  context.state = 'interrupted';
  page.listeners.dispatchEvent(new Event('pointerdown'));
  await settle();
  assert.equal(handle.state, 'running');
});

test('closing releases the ring only after the context, once, and the sound can start again', async () => {
  const wasm = makeWasm();
  const first = await enableAudio(wasm, memory);
  const gone = first.close();
  assert.equal(first.close(), gone);
  const reopening = enableAudio(wasm, memory);
  assert.equal(page.contexts.length, 2, 'the new gesture is not wasted');
  assert.deepEqual(wasm.calls.map(call => call[0]), ['open']);
  handle = await reopening;
  assert.notEqual(handle, first);
  assert.deepEqual(wasm.calls.map(call => call[0]), ['open', 'close', 'open']);
  const order = page.log.filter(entry => ['closed', 'released'].includes(entry));
  assert.deepEqual(order, ['closed', 'released']);
  assert.equal(first.state, 'closed');
  assert.equal(page.workers.length, 1, 'one worker serves both');
  assert.equal(page.workers[0].sent.length, 2);
  // The old handle has no power over the new sound.
  await first.close();
  assert.equal(await enableAudio(wasm, memory), handle);
  hide(true);
  await settle(20);
  assert.equal(page.contexts[0].state, 'closed');
  assert.equal(handle.state, 'suspended');
});

test('whatever fails while opening leaves nothing behind and may be tried again', async () => {
  const wasm = makeWasm();
  page.noWorklet = true;
  await assert.rejects(enableAudio(wasm, memory), /no worklet/);
  page.noWorklet = false;
  page.noWorker = true;
  await assert.rejects(enableAudio(wasm, memory), /no worker/);
  page.noWorker = false;
  assert.deepEqual(page.contexts.map(context => context.state), ['closed', 'closed']);
  assert.deepEqual(wasm.calls.map(call => call[0]), ['open', 'close']);
  page.refuseRate = true;
  handle = await enableAudio(wasm, memory);
  assert.deepEqual(wasm.calls.at(-1), ['open', 44_100, 441]);
});

test('a mixer that breaks turns the sound off and a new worker takes over', async t => {
  const errors = t.mock.method(console, 'error', () => {});
  const wasm = makeWasm();
  const first = await enableAudio(wasm, memory);
  page.workers[0].onmessage({ data: 'RuntimeError: unreachable' });
  assert.match(errors.mock.calls[0].arguments[0].message, /mixer stopped: RuntimeError/);
  await first.close();
  assert.equal(first.state, 'closed');
  assert.ok(page.workers[0].terminated);
  handle = await enableAudio(wasm, memory);
  assert.equal(page.workers.length, 2);
});
