import { constants, copyFileSync, lstatSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { browserBundles } from './browser-bundles.mjs';

if (process.argv.length !== 3 || !process.argv[2]) {
  throw new Error('Usage: node tools/package-pages.mjs <new-output-directory>');
}
const root = resolve(import.meta.dirname, '..');
const output = resolve(process.argv[2]);
const files = new Map();

// Check each parent as well as the leaf so a junction cannot redirect an allowed path.
function include(source, target = source) {
  const path = join(root, source);
  for (let parent = dirname(path); parent !== root; parent = dirname(parent)) {
    if (!lstatSync(parent).isDirectory()) throw new Error('Invalid Pages directory: ' + parent);
  }
  const info = lstatSync(path);
  if (!info.isFile() || !info.size || files.has(target)) throw new Error('Invalid Pages file: ' + source);
  files.set(target, path);
  return path;
}

const songs = 'embers fire glass gulls gun hammer heave home hush land leak loot lost port red return sail start storm tavern thread whale count dawn capstan sunk mend full morn';
for (const name of [
  'index.html', 'style.css', 'mark.svg', 'audio.js', 'audio-worklet.js', 'watch.js', 'companion.html',
  'mistlib_wasm_bg.wasm', 'overlay.json', 'webrtc.json', 'pkg/yoibi.js', 'pkg/yoibi_bg.wasm',
  'assets/cinzel.woff2', 'assets/ship.woff2', 'assets/licenses/Cinzel.txt', 'assets/licenses/NotoSerifJP.txt',
  'assets/plates/book.mp4', 'assets/plates/flight.png', 'assets/plates/inn.png', 'assets/plates/stamp.png',
  ...songs.split(' ').map(song => 'assets/songs/' + song + '.ogg'),
]) include('dist/' + name, name);

// Bought sounds join only when YOIBI_EXTRA_PAK names their pak. A copy in dist/ is never enough.
if (process.env.YOIBI_EXTRA_PAK) {
  const pak = resolve(process.env.YOIBI_EXTRA_PAK);
  const info = lstatSync(pak);
  const head = readFileSync(pak).subarray(0, 8).toString('latin1');
  if (!info.isFile() || head !== 'YOIBIPAK') throw new Error('Invalid extra pak: ' + pak);
  files.set('assets/yoibi.pak', pak);
}

const glue = readFileSync(files.get('pkg/yoibi.js'), 'utf8');
const workers = [...glue.matchAll(/from\s+['"]\.\/(snippets\/wasm-bindgen-rayon-[a-f0-9]{16}\/src\/workerHelpers\.no-bundler\.js)['"]/g)];
if (workers.length !== 1) throw new Error('Expected one wasm-bindgen-rayon worker import');
const worker = 'pkg/' + workers[0][1];
include('dist/' + worker, worker);

for (const name of ['pages-start.js', 'yoibi-sw.js', 'pages.css']) include('web/' + name, name);
include('docs/credits.md');
include('docs/third-party.md');
include('docs/licenses/mist-sources.json');
include('docs/licenses/upstream.json');
const inventory = JSON.parse(readFileSync(include('docs/licenses/inventory.json'), 'utf8'));
if (!Array.isArray(inventory) || !inventory.length) throw new Error('Invalid license inventory');
for (const { notice } of inventory) {
  if (typeof notice !== 'string' || !/^(?:(?:cargo|npm)_[\w.-]+\.txt|rust-library-[\w.-]+\.html)$/.test(notice)) {
    throw new Error('Invalid license notice: ' + notice);
  }
  include('docs/licenses/' + notice);
}

// The page names the pak only when the site carries it, whatever dist/ said.
const extra = /\s*<meta name="yoibi-extra"[^>]*>/g;
const charset = '<meta charset="utf-8">';
let html = readFileSync(files.get('index.html'), 'utf8').replace(extra, '');
if (files.has('assets/yoibi.pak')) {
  if (html.split(charset).length !== 2) throw new Error('Expected exactly one ' + charset);
  html = html.replace(charset, charset + '\n  <meta name="yoibi-extra" content="yoibi.pak">');
}
const entry = 'src="./bridge.js"';
if (html.split(entry).length !== 2) throw new Error('Expected exactly one ' + entry);

const bundles = await browserBundles(root, { pages:true });

// Reserve a new directory only after preflight. Never merge with a prior release.
mkdirSync(output);
for (const [name, source] of files) {
  const target = join(output, name);
  mkdirSync(dirname(target), { recursive: true });
  if (name === 'index.html') {
    writeFileSync(target, html.replace(entry, 'src="./pages-start.js"'), { flag: 'wx' });
  } else {
    copyFileSync(source, target, constants.COPYFILE_EXCL);
  }
}
for (const name of ['bridge.js','companion.js']) {
  writeFileSync(join(output, name), bundles.get(name), { flag:'wx' });
}
writeFileSync(join(output, '.nojekyll'), '', { flag: 'wx' });
console.log('YOIBI Pages · ' + (files.size + bundles.size + 1) + ' files · ' + output);
