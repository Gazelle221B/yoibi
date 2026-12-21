import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { browserBundles } from '../tools/browser-bundles.mjs';

const root = fileURLToPath(new URL('../',import.meta.url));

test('only Pages routes MistLib through the private socket binding', async () => {
  for (const pages of [false, true]) {
    const bundles = await browserBundles(root, {pages});
    assert.deepEqual([...bundles.keys()].sort(), ['bridge.js','companion.js']);
    for (const [name, bytes] of bundles) {
      const js = new TextDecoder().decode(bytes);
      assert.equal(js.includes('ws://harbour.invalid/yoibi'), pages, name);
      assert.equal(/new WebSocket\s*\(/.test(js), !pages, name);
      assert.equal(/(?:globalThis|window)\.WebSocket\s*=[^=]/.test(js), false, name);
      assert.equal(js.includes('import.meta.yoibiPages'), false, name);
      assert.equal(js.includes('harbourLoad'), false, 'No lab probes in '+name);
      assert.equal(js.includes('searchParams.get("trial")'), false, 'No lab fleet override in '+name);
    }
  }
});

test('a companion build fails if it imports the captain logbook', async t => {
  const dir = mkdtempSync(join(tmpdir(),'yoibi-modules-'));
  t.after(() => rmSync(dir, {recursive:true, force:true}));
  mkdirSync(join(dir,'web/mist'),{recursive:true});
  writeFileSync(join(dir,'web/bridge.js'), 'export const game = url => new WebSocket(url);');
  writeFileSync(join(dir,'web/mist/logbook.js'), 'export const book = "private";');
  writeFileSync(join(dir,'web/companion.js'), 'export {book} from "./mist/logbook.js"; export const join = url => new WebSocket(url);');
  await assert.rejects(browserBundles(dir), /companion must never include the player logbook/);
});
