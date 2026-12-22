import test from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

const worker = 'snippets/wasm-bindgen-rayon-0123456789abcdef/src/workerHelpers.no-bundler.js';
const html = '<img src="./assets/plates/inn.png">宵火\r\n<script type="module" src="./bridge.js"></script>';
const notices = ['cargo_example_1.0.txt', 'npm_example_1.0.txt', 'rust-library-stable.html'];

function fixture(t) {
  const root = mkdtempSync(join(tmpdir(), 'yoibi-pages-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  function put(path, content = path) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), content);
  }
  mkdirSync(join(root, 'tools'));
  copyFileSync(new URL('../tools/package-pages.mjs', import.meta.url), join(root, 'tools/package-pages.mjs'));
  put('tools/browser-bundles.mjs', `export async function browserBundles(root,{pages}) {
    if (!pages) throw Error('Not a Pages build');
    return new Map([['bridge.js','pages bridge'],['companion.js','pages companion']]);
  }`);
  const paths = [];
  function group(prefix, names, suffix = '') {
    for (const name of names.split(' ')) paths.push(prefix + name + suffix);
  }
  group('dist/', 'index.html audio.js audio-worklet.js companion.html mark.svg mistlib_wasm_bg.wasm overlay.json style.css watch.js webrtc.json');
  group('dist/pkg/', 'yoibi.js yoibi_bg.wasm ' + worker);
  group('dist/assets/', 'cinzel.woff2 ship.woff2 licenses/Cinzel.txt licenses/NotoSerifJP.txt plates/book.mp4 plates/flight.png plates/inn.png plates/stamp.png');
  group('dist/assets/songs/', 'embers fire glass gulls gun hammer heave home hush land leak loot lost port red return sail start storm tavern thread whale count dawn capstan sunk mend full morn', '.ogg');
  group('web/', 'pages-start.js yoibi-sw.js pages.css');
  group('docs/', 'credits.md third-party.md');
  group('docs/licenses/', 'inventory.json mist-sources.json upstream.json ' + notices.join(' '));
  for (const path of paths) put(path);
  put('dist/index.html', html);
  put('dist/pkg/yoibi.js', "import { startWorkers } from './" + worker + "';");
  put('docs/licenses/inventory.json', JSON.stringify(notices.map(notice => ({ notice }))));
  // Only an explicit pak joins, never whatever the shell running the tests happens to name.
  const run = (pak) => {
    const env = { ...process.env };
    delete env.YOIBI_EXTRA_PAK;
    if (pak) env.YOIBI_EXTRA_PAK = pak;
    return spawnSync(process.execPath, ['tools/package-pages.mjs', 'site'], { cwd: root, encoding: 'utf8', env });
  };
  const read = path => readFileSync(join(root, path), 'utf8');
  return { paths, put, run, read, site: join(root, 'site') };
}

test('Pages publishes only the game, bootstrap, notices and .nojekyll', t => {
  const { site, paths, put, run, read } = fixture(t);
  for (const file of ['dist/.env', 'dist/bridge.js', 'dist/companion.js', 'dist/assets/songs/private.ogg',
    'dist/pkg/' + worker.replace('01234567', 'deadbeef'), 'docs/licenses/private.txt']) put(file);
  const result = run();
  assert.equal(result.status, 0, result.stderr);
  const actual = readdirSync(site, { recursive: true, withFileTypes: true }).filter(x => x.isFile());
  assert.equal(actual.length, paths.length + 3);
  assert.equal(read('site/.nojekyll'), '');
  assert.equal(read('site/bridge.js'), 'pages bridge');
  assert.equal(read('site/companion.js'), 'pages companion');
  assert.equal(read('dist/index.html'), html);
  for (const source of paths) {
    const name = source.replace(/^(dist|web)\//, '');
    const expected = name === 'index.html' ? html.replace('./bridge.js', './pages-start.js') : read(source);
    assert.equal(read('site/' + name), expected);
  }
});

test('Pages carries the extra sounds only when YOIBI_EXTRA_PAK names a pak', t => {
  const { site, paths, put, run, read } = fixture(t);
  // A copy in dist/ from an earlier build is not enough, and neither is its page naming it.
  const named = '<meta name="yoibi-extra" content="yoibi.pak">';
  const page = `<meta charset="utf-8">\n  ${named}\n<script type="module" src="./bridge.js"></script>`;
  put('dist/index.html', page);
  put('dist/assets/yoibi.pak', 'YOIBIPAK stale');
  assert.equal(run().status, 0);
  assert.equal(existsSync(join(site, 'assets/yoibi.pak')), false);
  assert.equal(read('site/index.html').includes('yoibi-extra'), false);
  rmSync(site, { recursive: true });
  const outside = mkdtempSync(join(tmpdir(), 'yoibi-pak-'));
  t.after(() => rmSync(outside, { recursive: true, force: true }));
  const pak = join(outside, 'extra.pak');
  writeFileSync(pak, 'YOIBIPAK fresh');
  const result = run(pak);
  assert.equal(result.status, 0, result.stderr);
  assert.equal(read('site/assets/yoibi.pak'), 'YOIBIPAK fresh');
  assert.equal(read('site/index.html').split(named).length, 2, 'named once');
  const actual = readdirSync(site, { recursive: true, withFileTypes: true }).filter(x => x.isFile());
  assert.equal(actual.length, paths.length + 4);
  rmSync(site, { recursive: true });
  writeFileSync(pak, 'not a pak');
  assert.match(run(pak).stderr, /Invalid extra pak/);
  assert.match(run(join(outside, 'missing.pak')).stderr, /ENOENT/);
  assert.equal(existsSync(site), false);
});

test('Pages refuses existing output, even when empty', t => {
  const { site, run, put, read } = fixture(t);
  mkdirSync(site);
  assert.match(run().stderr, /EEXIST/);
  put('site/index.html', 'keep');
  assert.match(run().stderr, /EEXIST/);
  assert.equal(read('site/index.html'), 'keep');
});

test('Pages validates inputs before creating output', t => {
  const { site, put, run, read } = fixture(t);
  for (const [file, value, error] of [
    ['dist/index.html', html + html, /exactly one/],
    ['dist/index.html', 'missing', /exactly one/],
    ['dist/pkg/yoibi.js', 'missing', /worker import/],
    ['dist/assets/licenses/Cinzel.txt', '', /Cinzel/],
    ['dist/companion.html', '', /companion/],
    ['dist/assets/songs/count.ogg', '', /count/],
    ['dist/assets/songs/morn.ogg', '', /morn/],
    ['docs/licenses/inventory.json', '[{"notice":"../secret.txt"}]', /Invalid license notice/],
    ['docs/licenses/inventory.json', '[{"notice":"cargo_missing.txt"}]', /cargo_missing/],
  ]) {
    const original = read(file);
    put(file, value);
    const result = run();
    assert.notEqual(result.status, 0);
    assert.match(result.stderr, error);
    assert.equal(existsSync(site), false);
    put(file, original);
  }
});
