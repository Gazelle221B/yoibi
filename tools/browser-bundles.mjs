import { build } from 'esbuild';
import { basename } from 'node:path';

// Only the static host needs a private signaling transport. Bind WebSocket in
// the bundled modules at build time, never by replacing it on the browser.
export async function browserBundles(root, { pages = false, plugins = [] } = {}) {
  const result = await build({
    absWorkingDir:root, plugins, entryPoints:['web/bridge.js','web/companion.js'],
    outdir:'dist', bundle:true, format:'esm', platform:'browser', write:false, metafile:true,
    external:['./pkg/yoibi.js','./audio.js'], target:'es2022', legalComments:'eof', minify:true,
    define:{ 'import.meta.yoibiPages':String(pages) },
    inject:pages ? ['web/mist/harbour-socket.js'] : [],
  });
  const js = new Map(result.outputFiles.map(file => [basename(file.path),file.contents]));
  for (const name of ['bridge.js','companion.js']) {
    if (!js.get(name)?.length) throw Error('Missing game module '+name);
    const meta = result.metafile.outputs['dist/'+name];
    const includes = path => meta.inputs[path]?.bytesInOutput > 0;
    // A direct import also pulls in the adapter. Check the generated call site
    // so a broken esbuild injection cannot silently send private signaling out.
    const nativeCall = /new WebSocket\s*\(/.test(new TextDecoder().decode(js.get(name)));
    if (nativeCall === pages || includes('web/mist/harbour-socket.js') !== pages) {
      throw Error('Unexpected signaling transport in '+name);
    }
    for (const path of ['web/mist/harbour-relay.js','tools/relay-core.mjs']) {
      if (includes(path) !== (pages && name === 'bridge.js')) {
        throw Error('Unexpected relay membership for '+path+' in '+name);
      }
    }
    if (name === 'companion.js') {
      for (const [path, info] of Object.entries(meta.inputs)) {
        if (info.bytesInOutput && /(?:^|\/)(?:logbook(?:-keys)?\.js|mistvault\/|manifest\.js)/.test(path)) {
          throw Error('A companion must never include the player logbook: '+path);
        }
      }
    }
  }
  return js;
}
