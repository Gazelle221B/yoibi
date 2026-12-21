// Build a fresh static origin for each series. Do not start the WebSocket relay.
// Every room gets a fresh browser. A threshold miss is data, not a lost sample.
import assert from 'node:assert/strict';
import { mkdir, writeFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { prepare } from './build.mjs';
import { serve } from './origin.mjs';
import { trial } from './trial.mjs';
import { SERIES } from './criteria.mjs';

const [dir,flag,...rest]=process.argv.slice(2);
assert.ok(dir&&!rest.length&&[undefined,'--explore','--control'].includes(flag),
  'Usage: node lab/webrtc/harbour/run.mjs <new-directory> [--control | --explore]');
const sizes=flag==='--explore'?[9,11]:flag==='--control'?[3]:SERIES;
const out=resolve(dir),site=join(out,'site');
await mkdir(out);
await prepare(site);
const {base,close}=await serve(site);
try{
  for(const [i,n] of sizes.entries()){
    const folder=join(out,(i+1)+'-'+n);
    await mkdir(folder);
    const result=await trial(base,n,folder);
    await writeFile(join(folder,'measured.json'),JSON.stringify(result,null,2)+'\n',{flag:'wx'});
    console.log(JSON.stringify(result));
    // Do not increase connection pressure after a failed handshake or severe stalls.
    if(!result.complete||result.frame.p95>48||result.rtc.overflow>25){
      process.exitCode=1;
      break;
    }
  }
}finally{
  close();
}
