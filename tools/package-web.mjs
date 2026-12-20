import { cp, mkdir, readFile, writeFile, stat } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { resolve } from 'node:path';
import { build } from 'esbuild';
const here=fileURLToPath(new URL('../',import.meta.url));
const dist=resolve(here,'dist');
await mkdir(dist,{recursive:true});
const copy=(from,to)=>cp(resolve(here,from),resolve(dist,to),{recursive:true});
for(const name of ['index.html','companion.html','style.css','audio.js','audio-worklet.js','watch.js','pkg','mark.svg']){
  await copy('web/'+name,name);
}
for(const name of ['songs','plates','licenses'])await copy('assets/'+name,'assets/'+name);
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
await build({
  absWorkingDir:here, entryPoints:['web/bridge.js','web/companion.js'],outdir:'dist',bundle:true,format:'esm',platform:'browser',
  external:['./pkg/yoibi.js','./audio.js'],target:'es2022',legalComments:'eof',minify:true,
});
const wasm=await stat(resolve(dist,'pkg','yoibi_bg.wasm'));
console.log('YOIBI WebGPU · '+(wasm.size/1048576).toFixed(2)+' MiB wasm · dist/');
