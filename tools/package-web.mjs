import { cp, mkdir, open, readFile, rm, writeFile, stat } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { resolve } from 'node:path';
import { browserBundles } from './browser-bundles.mjs';
const here=fileURLToPath(new URL('../',import.meta.url));
const dist=resolve(here,'dist');
await mkdir(dist,{recursive:true});
const copy=(from,to)=>cp(resolve(here,from),resolve(dist,to),{recursive:true});
for(const name of ['index.html','companion.html','style.css','audio.js','audio-worklet.js','watch.js','pkg','mark.svg']){
  await copy('web/'+name,name);
}
for(const name of ['songs','plates','licenses'])await copy('assets/'+name,'assets/'+name);
// The extra sounds are bought, not ours to publish in this repository. They join a build only when
// YOIBI_EXTRA_PAK names a pak outside it. Without one, an old copy must not linger in dist/.
const pak=resolve(dist,'assets','yoibi.pak');
await rm(pak,{force:true});
if(process.env.YOIBI_EXTRA_PAK){
  const source=resolve(process.env.YOIBI_EXTRA_PAK);
  const file=await open(source);
  const head=Buffer.alloc(8);
  await file.read(head,0,8,0);
  await file.close();
  if(head.toString('latin1')!=='YOIBIPAK')throw new Error('YOIBI_EXTRA_PAK is not a YOIBI pak: '+source);
  await cp(source,pak);
  // The page names the pak, so a build without one never asks for it.
  const page=resolve(dist,'index.html');
  const html=await readFile(page,'utf8');
  const charset='<meta charset="utf-8">';
  if(html.split(charset).length!==2)throw new Error('Expected exactly one '+charset);
  await writeFile(page,html.replace(charset,charset+'\n  <meta name="yoibi-extra" content="yoibi.pak">'));
  console.log('Extra sounds · '+((await stat(pak)).size/1048576).toFixed(2)+' MiB · '+source);
}
await copy('node_modules/@tik-choco/mistlib/mistlib_wasm_bg.wasm','mistlib_wasm_bg.wasm');
for(const name of ['cinzel','ship']){
  const font='assets/'+name+'.woff2';
  if(await stat(resolve(here,font)).catch(()=>null))await copy(font,font);
}
for(const lab of ['overlay','webrtc']){
  const path=resolve(here,'lab',lab,'exhibit.json');
  const json=await readFile(path,'utf8').catch(()=>null);
  if(json)await writeFile(resolve(dist,lab+'.json'),JSON.stringify(JSON.parse(json.replace(/^\uFEFF/,''))));
}
for(const [name,bytes] of await browserBundles(here)) await writeFile(resolve(dist,name),bytes);
const wasm=await stat(resolve(dist,'pkg','yoibi_bg.wasm'));
console.log('YOIBI WebGPU · '+(wasm.size/1048576).toFixed(2)+' MiB wasm · dist/');
