import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { runInNewContext } from 'node:vm';

const base = 'https://example.test/yoibi/';
const worker = base+'yoibi-sw.js';
// Isolate navigation and the game import; run the actual bootstrap and history guard.
const script = readFileSync(new URL('../web/pages-start.js',import.meta.url),'utf8')
  .replace('import.meta.url',JSON.stringify(base+'pages-start.js'))
  .replace("import('./bridge.js')",'loadGame()');

async function visit({marker=false, reloading=false, failed=false, installing=false}={}) {
  const calls=[];
  const active={scriptURL:worker,state:'activated'};
  const registration={
    scope:base, active,
    async update(){
      calls.push('update');
      if(failed)throw Error('failed');
      if(installing)this.installing={
        scriptURL:worker,state:'installing',
        addEventListener(type,listener){
          assert.equal(type,'statechange');
          queueMicrotask(()=>{calls.push('activate');this.state='activated';listener();});
        },
      };
    },
  };
  const history={state:reloading?{yoibiIsolationReload:true}:null,replaceState(value){this.state=value;}};
  await runInNewContext(script,{
    URL, setTimeout, clearTimeout, window:{crossOriginIsolated:true}, history,
    navigator:{gpu:{},serviceWorker:{controller:active,getRegistration:async()=>registration}},
    performance:{getEntriesByType:()=>[{serverTiming:marker?[{name:'yoibi-escorts'}]:[]} ]},
    location:{reload:()=>calls.push('reload')},loadGame:()=>calls.push('play'),
    document:{
      createElement:()=>({}),getElementById:()=>({after(){}}),querySelector:()=>null,head:{append(){}},
    },
  });
  return {calls,history};
}

test('a new worker cannot retroactively change the old navigation policy',async()=>{
  const {calls,history}=await visit();
  assert.deepEqual(calls,['update','reload']);
  assert.equal(history.state.yoibiIsolationReload,true);
  assert.deepEqual((await visit({installing:true})).calls,['update','activate','reload']);
});

test('the current policy enters the game immediately, failed upgrades preserve solo play',async()=>{
  assert.deepEqual((await visit({marker:true})).calls,['play']);
  assert.deepEqual((await visit({failed:true})).calls,['update','play']);
});

test('a controlled reload consumes the one-shot guard even if the marker is unavailable',async()=>{
  for (const marker of [true,false]){
    const {calls,history}=await visit({reloading:true,marker});
    assert.deepEqual(calls,['play']);
    assert.equal(history.state,null);
  }
});
