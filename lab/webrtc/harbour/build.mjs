// A local measurement build only. No files in the game or in dist are edited.
// Fail on a stale patch, even when a production literal appears more than once.
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { join, relative, resolve, sep } from 'node:path';
import { execFileSync } from 'node:child_process';
import { browserBundles } from '../../../tools/browser-bundles.mjs';
import { STAGES } from './criteria.mjs';

const root=resolve(import.meta.dirname,'../../..');

export async function labBundles() {
  const targets={
   'escort.js':[
    ['export const ESCORTS = 3;', "const n = Number(new URL(location.href).searchParams.get('trial')??3); export const ESCORTS = "+JSON.stringify(STAGES)+".includes(n) ? n : 3;"],
    ['    document.body.append(frame);','    if(index<3) document.body.append(frame);else setTimeout(()=>{if(!closed)document.body.append(frame);},(index-2)*400);'],
   ],
   'mist/companion.js':[
    ['const distances = [135,185,220];','const distances = [135,185,220,210,196,238,240,175,215,225,180];'],
    ['const bearings = [-.46,.47,Math.PI];','const bearings = [-.46,.47,Math.PI,-1.23,1.24,-2.15,2.17,-2.74,2.76,-.87,.86];'],
    ['index > 2','index >= distances.length'],
    ['[-.7,0,.7][index]','[-.7,0,.7,-1.1,1.1,-.34,.34,-.94,.94,-.49,.49][index]'],
    ['!ship.linked && clock>=nextCall','index<3 && !ship.linked && clock>=nextCall'],
    ['  function tick() {','  window.harbourLoad=()=>{const {overflow,held,expired}=vessel.fleet.stats();return {overflow,held,expired};};\n  function tick() {']
   ],
   'course.js':[
    ['  function status(){',`  window.harbourLoad=()=>{
      const f=room?.fleet;
      const {overflow,held,expired}=f?.stats()??{overflow:0,held:0,expired:0};
      const now=Date.now();
      return {overflow,held,expired,ages:f?.ships().map(ship=>Math.max(0,now-ship.sentAt))??[]};
    };
    function status(){`]
   ]
  };
  const changed=new Set();
  const test={name:'temporary-fleet',setup(api){
   api.onLoad({filter:/[\\/](escort|companion|course)\.js$/},({path})=>{
    const from=relative(join(root,'web'),path).split(sep).join('/');
    if(!Object.hasOwn(targets,from))return;
    let contents=readFileSync(path,'utf8').replaceAll('\r','');
    for(const [a,b] of targets[from]){
     assert.equal(contents.split(a).length,2,from+' expected one '+a);
     contents=contents.replace(a,b);
    }
    changed.add(from);return {contents,loader:'js'};
   });
  }};
  const js=await browserBundles(root,{pages:true,plugins:[test]});
  assert.equal(changed.size,Object.keys(targets).length);
  for (const bytes of js.values()) assert.ok(new TextDecoder().decode(bytes).includes('harbourLoad'));
  return js;
}

export async function prepare(output) {
  const js=await labBundles();
  // package-pages refuses to merge into an existing directory. Patch only its new copy.
  execFileSync(process.execPath,['tools/package-pages.mjs',output],{cwd:root,windowsHide:true});
  for(const [name,bytes] of js)writeFileSync(join(output,name),bytes);
}
