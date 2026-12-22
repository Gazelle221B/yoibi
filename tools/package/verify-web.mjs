import assert from 'node:assert/strict';
import { readFile, readdir, stat } from 'node:fs/promises';
import { resolve, join } from 'node:path';
import { pathToFileURL } from 'node:url';
const root = resolve(process.argv[2] ?? '');
assert.ok(process.argv[2], 'Pass an extracted web package directory');
const { harbour } = await import(pathToFileURL(join(root, 'tools/harbour.mjs')));
const { WebSocket } = await import(pathToFileURL(join(root, 'node_modules/ws/wrapper.mjs')));
const app = await harbour();
try {
  const songs=(await readdir(join(root,'dist/assets/songs'))).filter(n=>n.endsWith('.ogg'));
  assert.equal(songs.length,29,'Expected 15 songs and 14 voice cues');
  const assets=['/', '/pkg/yoibi_bg.wasm', '/pkg/yoibi.js', '/bridge.js', '/companion.html', '/companion.js',
    '/assets/ship.woff2', '/assets/cinzel.woff2', '/assets/plates/book.mp4', '/assets/plates/stamp.png',
    '/assets/plates/inn.png', '/assets/plates/flight.png', '/audio.js','/watch.js','/audio-worklet.js',
    '/style.css','/mark.svg','/mistlib_wasm_bg.wasm',...songs.map(n=>'/assets/songs/'+n)];
  for (const path of assets) {
    const response = await fetch(app.origin + path, { method: 'HEAD' });
    assert.equal(response.status, 200, path);
    assert.equal(response.headers.get('cross-origin-opener-policy'), 'same-origin');
    assert.equal(response.headers.get('cross-origin-embedder-policy'), 'require-corp');
    assert.ok(Number(response.headers.get('content-length')) > 0);
  }
  assert.match((await fetch(app.origin + '/pkg/yoibi_bg.wasm', { method: 'HEAD' })).headers.get('content-type'), /application\/wasm/);
  // The extra sounds are optional. When they ship, they are served and credited.
  const pak = await stat(join(root, 'dist/assets/yoibi.pak')).catch(() => null);
  if (pak) {
    const response = await fetch(app.origin + '/assets/yoibi.pak', { method: 'HEAD' });
    assert.equal(response.status, 200, '/assets/yoibi.pak');
    assert.equal(Number(response.headers.get('content-length')), pak.size);
  }
  const rtc=await (await fetch(app.origin+'/webrtc.json')).json();
  const overlay=await (await fetch(app.origin+'/overlay.json')).json();
  assert.ok(rtc.record.ships>0 && rtc.voyage.record.ships>0 && overlay.joinProximityScale.length);
  const part=await fetch(app.origin+'/assets/plates/book.mp4',{headers:{range:'bytes=0-15'}});
  assert.equal(part.status,206);
  assert.equal((await part.arrayBuffer()).byteLength,16);
  const relay = new WebSocket(app.origin.replace('http:', 'ws:') + '/relay', { origin: app.origin });
  try {
    await new Promise((yes, no) => { relay.once('open', yes); relay.once('error', no); });
    relay.close();
    await new Promise(yes => relay.once('close', yes));
  } catch (error) { relay.close(); throw error; }
  for (const file of ['docs/third-party.md', 'docs/credits.md', 'README.txt']) assert.ok((await stat(join(root, file))).size);
  const credits = await readFile(join(root, 'docs/credits.md'), 'utf8');
  assert.doesNotMatch(credits,/MiniMax/);
  assert.match(credits,/ACE Music/);
  assert.match(credits,/Fish Audio Drama 3/);
  assert.match(credits,/Built with Fish Audio/);
  for (const pack of ['Light Naval Cannon Blast Sound Effects Pack', 'Golden Age Of Sail', 'Sea Waves Loops Vol.2', 'MEDIEVAL TAVERN & INN SFX PACK']) {
    assert.ok(credits.includes(pack), pack);
  }
  console.log('Extracted web package passed HTTP, COOP/COEP, Wasm MIME, WebSocket and notice checks');
} finally { await app.close(); }
