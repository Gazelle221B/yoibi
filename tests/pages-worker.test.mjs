import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { runInNewContext } from 'node:vm';

const scope = 'https://owner.example/yoibi/';
const script = readFileSync(new URL('../web/yoibi-sw.js', import.meta.url), 'utf8');

function serve(response = new Response('content')) {
  const handlers = {};
  const requests = [];
  const self = {
    registration: { scope },
    addEventListener: (event, handler) => { handlers[event] = handler; },
  };
  runInNewContext(script, { self, URL, Headers, Response, fetch: (request, options) => {
    requests.push({ url:request.url, cache:options?.cache });
    return Promise.resolve(response);
  }});
  function route(path, options = {}) {
    const request = { url:new URL(path,scope).href, method:'GET', headers:new Headers(), ...options };
    let result;
    handlers.fetch({ request, respondWith: value => { result = value; } });
    return result;
  }
  return { route, requests };
}

test('Pages isolates the game navigation and preserves the streamed document and MIME type', async () => {
  for (const path of ['', '?seed=44', 'index.html?fresh']) {
    const { route } = serve(new Response('宵火', {headers:{'Content-Type':'text/html; charset=utf-8'}}));
    const page = await route(path, {mode:'navigate'});
    assert.equal(page.headers.get('Cross-Origin-Opener-Policy'), 'same-origin');
    assert.equal(page.headers.get('Cross-Origin-Embedder-Policy'), 'require-corp');
    assert.equal(page.headers.get('Referrer-Policy'), 'no-referrer');
    assert.equal(page.headers.get('Cache-Control'), 'no-cache');
    assert.match(page.headers.get('Content-Security-Policy'), /'wasm-unsafe-eval'/);
    assert.match(page.headers.get('Content-Security-Policy'), /connect-src 'self' wss:/);
    assert.equal(page.headers.get('Content-Type'), 'text/html; charset=utf-8');
    assert.equal(await page.text(), '宵火');
  }
});

test('The game can mount only its own companion, which has no remote relay permission', async () => {
  const frame=(await serve().route('companion.html',{mode:'navigate',destination:'iframe'})).headers;
  assert.equal(frame.get('Cross-Origin-Embedder-Policy'),'require-corp');
  assert.equal(frame.get('Cross-Origin-Resource-Policy'),'same-origin');
  assert.equal(frame.get('Cross-Origin-Opener-Policy'),null);
  assert.equal(frame.get('Referrer-Policy'),'no-referrer');
  const policy=frame.get('Content-Security-Policy');
  assert.match(policy,/connect-src 'self';/);
  assert.match(policy,/frame-ancestors 'self';/);
  assert.doesNotMatch(policy,/wss?:/);
  const game=await serve().route('',{mode:'navigate'});
  assert.equal(game.headers.get('Content-Security-Policy').split('frame-src ')[1],scope+'companion.html');
  assert.equal(game.headers.get('Server-Timing'),'yoibi-escorts');
  assert.equal(frame.get('Server-Timing'),null);
  assert.equal(serve().route('companion.html.old',{mode:'navigate'}),undefined);
});

test('Other projects, notices, Range requests and non-GETs bypass the game worker', () => {
  const { route, requests } = serve();
  const nav = {mode:'navigate'};
  assert.equal(route('../yoibi-other/',nav), undefined);
  assert.equal(route('docs/licenses/rust-library-stable.html',nav), undefined);
  assert.equal(route('https://elsewhere.example/yoibi/',nav), undefined);
  assert.equal(route('https://elsewhere.example/yoibi/watch.js',{destination:'worker'}), undefined);
  assert.equal(route('../yoibi-old/main.js'), undefined);
  assert.equal(route('bridge.js',{method:'POST'}), undefined);
  assert.equal(route('pkg/yoibi_bg.wasm',{headers:new Headers({range:'bytes=0-31'})}), undefined);
  assert.equal(route('assets/plates/book.mp4',{headers:new Headers({range:'bytes=200-487'})}), undefined);
  assert.equal(route('assets/songs/heave.ogg'), undefined);
  assert.deepEqual(requests, []);
});

test('Worker scripts are isolated, game code is revalidated, and partial or failed responses pass through', async () => {
  for (const destination of ['worker','sharedworker','audioworklet']) {
    const { route } = serve();
    const worker = await route('watch.js',{destination});
    assert.equal(worker.headers.get('Cross-Origin-Embedder-Policy'), 'require-corp');
    assert.equal(worker.headers.get('Cross-Origin-Opener-Policy'), null);
  }
  for (const file of ['bridge.js','pkg/yoibi_bg.wasm?v=2','webrtc.json','pages.css','assets/yoibi.pak']) {
    const original = new Response('bytes', {headers:{'Cache-Control':'max-age=600', ETag:'"tag"'}});
    const { route, requests } = serve(original);
    const result = await route(file);
    assert.equal(result.headers.get('Cache-Control'), 'no-cache');
    assert.equal(result.headers.get('ETag'), '"tag"');
    assert.equal(result.headers.get('Cross-Origin-Embedder-Policy'), null);
    assert.equal(await result.text(), 'bytes');
    assert.equal(requests[0].cache, 'no-cache');
  }
  for (const status of [206, 404, 500]) {
    const original = new Response('original', {status});
    assert.equal(await serve(original).route('',{mode:'navigate'}), original);
  }
});
