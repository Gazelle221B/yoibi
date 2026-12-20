import test from 'node:test';
import assert from 'node:assert/strict';
import { memoryLimits, cpuUsage, stageLoad } from './monitor.mjs';

test('saturation only counts valid samples captured in the stage', () => {
  const samples=[null,0,95,100,12].map((systemBusyPct,at)=>({at,systemBusyPct,chromeCores:at+0.5}));
  assert.deepEqual(stageLoad(samples,0,3),{samples:2,high:1,peak:95,saturated:true,averageCores:2});
  assert.equal(stageLoad(samples,1,5).saturated,true);
  assert.equal(stageLoad(samples,1,2).saturated,false);
  assert.equal(stageLoad(samples,0,1).samples,0);
});

test('memory guards follow the largest requested stage', () => {
  assert.deepEqual(memoryLimits([8,16,48,64]), {maxWorkingSetMiB:10624,minFreeMiB:32768});
  assert.deepEqual(memoryLimits([8,96]), {maxWorkingSetMiB:15424,minFreeMiB:32768});
  for (const stages of [undefined,[],[0],[NaN],[1.5]]) assert.throws(() => memoryLimits(stages));
});
test('CPU deltas are reduced by process type without lifetime spikes', () => {
  const old = new Map([[1,{ms:100,type:'browser'}],[2,{ms:800,type:'renderer'}],[3,{ms:100,type:'network'}],[4,{ms:900,type:'gpu'}]]);
  const now = new Map([[1,{ms:200,type:'browser'}],[2,{ms:1550,type:'renderer'}],[3,{ms:50,type:'network'}],[4,{ms:1275,type:'gpu'}],[5,{ms:100000,type:'renderer'}]]);
  assert.deepEqual(cpuUsage(old,now,750),{browser:100/750,renderer:1,network:0,gpu:.5,other:0});
  assert.deepEqual(cpuUsage(now,new Map(),750),{browser:0,renderer:0,network:0,gpu:0,other:0});
  assert.throws(() => cpuUsage(old,now,0));
});
