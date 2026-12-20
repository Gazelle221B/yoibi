import assert from 'node:assert/strict';
import test from 'node:test';
import { voyageSlot } from '../web/checkpoint.js';
const storage=()=>{
  const data=new Map();
  return {getItem:k=>data.get(k)??null,setItem:(k,v)=>data.set(k,v)};
};
const locks=available=>({request:(_,options,cb)=>Promise.resolve(cb(available))});
test('a second voyage persists only in the second tab',async()=>{
  globalThis.localStorage=storage();globalThis.sessionStorage=storage();
  const messages=[];
  const a=await voyageSlot('v',s=>messages.push(s),locks(true));
  assert.equal(a.read(),null);
  assert.ok(a.write('port'));
  const b=await voyageSlot('v',s=>messages.push(s),locks(false));
  assert.equal(b.read(),'port');assert.ok(b.write('sea'));
  assert.equal(localStorage.getItem('v'),'port');
  assert.equal(b.read(),'sea');assert.equal(messages.length,1);
  b.close();assert.equal(b.write('old'),false);
  assert.ok(a.write('new'));
  const c=await voyageSlot('v',()=>{},locks(false));
  assert.equal(c.read(),'sea');c.close();a.close();
});
test('failed reads and stale tabs cannot replace an existing world',async()=>{
  globalThis.localStorage=storage();globalThis.sessionStorage=storage();
  const a=await voyageSlot('v',()=>{},locks(true));
  localStorage.setItem('v','fresh');assert.equal(a.write('old'),false);a.close();
  const b=await voyageSlot('v',()=>{},locks(true));b.protect();
  assert.equal(b.write('bad'),false);assert.equal(localStorage.getItem('v'),'fresh');b.close();
});
