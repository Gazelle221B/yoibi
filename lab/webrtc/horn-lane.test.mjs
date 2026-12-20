import { test } from 'node:test';
import assert from 'node:assert/strict';
import { auditHornLane, collectHornLanes, pilotPass } from './horn-lane.mjs';

const encode = str => new TextEncoder().encode(str);
const frame = i => 'R[["signal",3,"ship",'+i+'],{"proof":"fixture"}]';
const unordered = {label:'reliable-unordered',ordered:false,maxPacketLifeTime:null,maxRetransmits:null};
const ordered = {...unordered, ordered:true, label:'reliable'};
function wire(lane, channel, i) {
  const outer = encode('xxxRRyy'+frame(i)+'zz');
  lane.sent(channel, new DataView(outer.buffer, 2, outer.length-3));
}
test('the physical lane audit separates local fallback, forwarded packets and a lost SDK request', () => {
  const lane = auditHornLane();
  for (const i of [1,2,3,4]) lane.request(encode(frame(i)));
  wire(lane, unordered, 1);
  wire(lane, ordered, 2);
  wire(lane, {...unordered,maxRetransmits:0}, 3);
  wire(lane, ordered, 8);
  lane.sent(ordered, encode('R[["hello",3,"ship",1],{}]'));
  lane.receive('bank', 'ship', 1, 4);
  lane.receive('ack', 'ship', 4, 15);
  lane.receive('signal', 'ship', 12, 20);
  lane.reject('ship', 8, 'replay');
  assert.deepEqual(lane.report(), {requested:4, unordered:1, ordered:1, other:1, unmatched:1,
    forwarded:1, forwardedOrdered:1, reversed:1, replay:1, rawMaxMs:8,
    bankCount:1, bankMaxMs:3, ackCount:1, ackMaxMs:11});
  assert.equal(lane.report().requested,0);
});
test('the pilot requires observed unordered sends, no replay, timely arrivals and unchanged coverage', () => {
  const lane = auditHornLane();
  lane.request(encode(frame(1)));
  wire(lane, unordered, 1);
  lane.receive('signal', 'ship',1,1000);
  const summary = {mutual:{expected:10000,delivered:9997},
    lanes:collectHornLanes([{lanes:lane.report()},{lanes:lane.report()}])};
  assert.equal(summary.lanes.bankMaxMs,null);
  assert.equal(summary.lanes.rawMaxMs,999);
  assert.equal(pilotPass(summary),true);
  for (const patch of [{ordered:1},{rawMaxMs:1000},{rawMaxMs:null},{other:1},
    {unmatched:1},{replay:1},{reversed:1},{unordered:0},{requested:0}]) {
    assert.equal(pilotPass({...summary,lanes:{...summary.lanes,...patch}}),false);
  }
  assert.equal(pilotPass({...summary,mutual:{expected:10000,delivered:9996}}),false);
  assert.throws(()=>collectHornLanes([{}]), /Missing/);
});
