// Opens the speakers in the browser. The other half is src/speakers/web.rs.
//
//   page      starts the context, fetches recordings
//   worker    runs the mixer and fills a ring in the program's shared memory
//   worklet   plays the ring
//
// The worker joins the program in the way wasm-bindgen-rayon's do, from a script of its own, so
// that the mixer does not depend on how busy the pool is.
const RATE = 48_000;
const FETCH_MS = 30_000;
const FADE_MS = 120;

const WORKER = `
let program;
self.onmessage = async ({ data: { module, main, memory } }) => {
  try {
    program ??= import(main).then(async wasm => {
      await wasm.default({ module_or_path: module, memory });
      return wasm;
    });
    (await program).speakersFeed();
  } catch (error) {
    self.postMessage(String(error));
  }
};`;

const here = path => new URL(path, location.href).href;
const pause = ms => new Promise(resolve => setTimeout(resolve, ms));

// One worker serves every context of this page in turn. Its thread can not be given back.
let worker;
let current;
let closing = Promise.resolve();

function feed(wasm, memory, onError) {
  if (!worker) {
    const script = URL.createObjectURL(new Blob([WORKER], { type: 'text/javascript' }));
    worker = new Worker(script, { type: 'module', name: 'yoibi-sound' });
  }
  const broken = reason => {
    worker?.terminate();
    worker = undefined;
    onError(new Error(`The mixer stopped: ${reason}`));
  };
  worker.onmessage = ({ data }) => broken(data);
  worker.onerror = event => broken(event.message ?? 'its worker did not start');
  const [module, main] = wasm.speakersProgram();
  worker.postMessage({ module, main, memory });
}

// Fetches recordings for the program. An id without a file takes back an earlier request.
function makeCourier(wasm) {
  const trips = new Map();
  async function bring(file, signal) {
    // The optional pak of extra sounds lies beside the songs' folder, not in it. Only a build that
    // carries one names it in the page, so a build without it never asks for a file it lacks.
    const pak = file.endsWith('.pak');
    if (pak && globalThis.document?.querySelector?.('meta[name="yoibi-extra"]')?.content !== file) {
      throw new Error(`${file}: not in this build`);
    }
    const path = pak ? `./assets/${file}` : `./assets/songs/${file}`;
    const response = await fetch(here(path), { signal });
    if (!response.ok) throw new Error(`${file}: HTTP ${response.status}`);
    return new Uint8Array(await response.arrayBuffer());
  }
  async function travel(id, file) {
    const trip = new AbortController();
    trips.set(id, trip);
    const timer = setTimeout(() => trip.abort(new Error(`${file}: timeout`)), FETCH_MS);
    let report;
    try {
      const bytes = await bring(file, trip.signal);
      report = () => wasm.speakersDeliver(id, bytes);
    } catch (error) {
      report = () => wasm.speakersMiss(id, String(error?.message ?? error));
    }
    clearTimeout(timer);
    // Whoever was called back, or replaced, has nothing to report.
    if (trips.get(id) !== trip) return;
    trips.delete(id);
    report();
  }
  function recall(id) {
    const trip = trips.get(id);
    trips.delete(id);
    trip?.abort();
  }
  return {
    send(id, file) {
      recall(id);
      if (file !== undefined) travel(id, file);
    },
    halt: () => [...trips.keys()].forEach(recall),
  };
}

function makeContext() {
  try {
    return new AudioContext({ latencyHint: 'interactive', sampleRate: RATE });
  } catch {
    return new AudioContext({ latencyHint: 'interactive' });
  }
}

async function open(wasm, memory, context) {
  // Only once the last context is gone may its ring be replaced.
  await Promise.all([context.audioWorklet.addModule(here('./audio-worklet.js')), closing]);
  const frames = seconds => Math.ceil((seconds || 0) * context.sampleRate);
  const courier = makeCourier(wasm);
  const gulp = Math.max(128, frames(context.baseLatency));
  const [words, samples, length] = wasm.speakersOpen(context.sampleRate, gulp, courier.send);

  let node, timer, ended, rested = () => {};
  const gestures = ['pointerdown', 'keydown', 'touchend'];
  const resume = async () => {
    if (ended || document.hidden) return;
    node.port.postMessage('play');
    if (context.state !== 'running') await context.resume();
  };
  const rest = () => {
    const quiet = new Promise(resolve => { rested = resolve; });
    node.port.postMessage('rest');
    return context.state === 'running' ? Promise.race([quiet, pause(FADE_MS)]) : undefined;
  };
  // Browsers also stop a context for a phone call or a lost device. The next touch brings it back.
  const wake = () => { if (context.state !== 'running') resume().catch(() => {}); };
  const follow = async () => {
    if (!document.hidden) return resume();
    await rest();
    if (document.hidden && !ended) await context.suspend();
  };
  const onVisibility = () => { follow().catch(() => {}); };

  function close() {
    if (ended) return ended;
    current = undefined;
    closing = ended = (async () => {
      clearInterval(timer);
      document.removeEventListener('visibilitychange', onVisibility);
      for (const name of gestures) removeEventListener(name, wake, true);
      courier.halt();
      if (node) {
        await rest();
        node.disconnect();
      }
      // The worklet may read the ring until this is done.
      await context.close().catch(() => {});
      wasm.speakersClose();
    })();
    return ended;
  }

  try {
    node = new AudioWorkletNode(context, 'yoibi-speakers', {
      numberOfInputs: 0,
      numberOfOutputs: 1,
      outputChannelCount: [2],
      processorOptions: { buffer: memory.buffer, words, samples, frames: length },
    });
    node.port.onmessage = () => rested();
    const fail = error => { console.error(error); close(); };
    node.onprocessorerror = () => fail(new Error('The audio worklet stopped'));
    feed(wasm, memory, fail);
    node.connect(context.destination);
  } catch (error) {
    await close();
    throw error;
  }
  document.addEventListener('visibilitychange', onVisibility);
  for (const name of gestures) addEventListener(name, wake, { capture: true, passive: true });
  // Headphones without a wire may come and go, and with them a fifth of a second.
  timer = setInterval(() => wasm.speakersDelay(frames(context.outputLatency)), 1000);
  if (document.hidden) onVisibility();

  return {
    close,
    resume,
    /** 'running', 'suspended', 'interrupted' or 'closed'. */
    get state() { return ended ? 'closed' : context.state; },
  };
}

/**
 * Turns the sound on. Call it directly inside a click or key handler, after the thread pool has
 * started, with the program's module and the memory its `default()` returned. Asking again while
 * the sound is on gives the same handle.
 */
export async function enableAudio(wasm, memory) {
  if (current) {
    current.context.resume().catch(() => {});
    return current.handle;
  }
  // A browser only lets the context start if this happens before anything is awaited.
  const context = makeContext();
  context.resume().catch(() => {});
  const mine = { context, handle: open(wasm, memory, context) };
  current = mine;
  try {
    return await mine.handle;
  } catch (error) {
    if (current === mine) current = undefined;
    if (context.state !== 'closed') await context.close().catch(() => {});
    throw error;
  }
}
