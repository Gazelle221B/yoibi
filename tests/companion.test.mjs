import test from 'node:test';
import assert from 'node:assert/strict';
import { formationTarget, followStep, openVessel } from '../web/mist/companion.js';
import { position, validShip } from '../web/mist/fleet-protocol.js';

test('formation stays inside world at every rim bearing with distinct escorts', () => {
  for (let a = 0; a < Math.PI * 2; a += 0.1) {
    for (let yaw = 0; yaw < Math.PI * 2; yaw += 0.5) {
      const leader = { x: 1079 * Math.sin(a), z: 1079 * Math.cos(a), yaw };
      const points = [0, 1, 2].map(i => formationTarget(leader, i));
      points.forEach((p, i) => {
        assert.ok(position(p));
        assert.ok(Math.abs(Math.hypot(p.x - leader.x, p.z - leader.z) - [135,185,220][i]) < 1e-8);
      });
      for (let i=0;i<3;i++) for (let j=i+1;j<3;j++) {
        assert.ok(Math.hypot(points[i].x-points[j].x,points[i].z-points[j].z)>40);
      }
    }
  }
});

test('turn and timer stall obey wire speed and preserve valid ordinary state', () => {
  const leader = { x: 700, z: 200, yaw: 2.2, tide: 17, song: 3, second: 12.5 };
  let state = { x: 0, z: 0, yaw: 0, speed: 0, hp: 100, cargo: 0, dim: false, score: 0, voyages: 0, tide: 0 };
  for (const dt of [0, .1, .25, 10, -.1, .1]) {
    const before = state;
    state = followStep(state, leader, 0, dt);
    assert.ok(validShip(state));
    assert.ok(state.speed <= 56.00000001);
    assert.ok(Math.hypot(state.x-before.x,state.z-before.z)<=56*Math.max(0,Math.min(dt,.5))+1e-8);
    assert.equal(state.tide,17);
    assert.equal(state.song,3);
    assert.equal(state.second,12.5);
  }
});

test('formation clears port rocks and turns around an island on the route', () => {
  const shoals=[{x:-54,z:-73,radius:26},{x:88,z:-113,radius:37},{x:-133,z:-190,radius:41}];
  const leader={x:0,z:0,yaw:0,speed:0};
  for (const idx of [0,1,2]){
    const p=formationTarget(leader,idx,shoals);
    for(const s of shoals)assert.ok(Math.hypot(p.x-s.x,p.z-s.z)>s.radius+21);
  }
  const target=formationTarget(leader,0);
  const obstacle={x:target.x+125,z:target.z,radius:55};
  let state={x:target.x+250,z:target.z,yaw:0,speed:0};
  for(let i=0;i<160;i++){
    state=followStep(state,leader,0,.1,[obstacle]);
    assert.ok(Math.hypot(state.x-obstacle.x,state.z-obstacle.z)>obstacle.radius+10);
    assert.ok(state.speed<=42.0001);
  }
  assert.ok(Math.hypot(state.x-target.x,state.z-target.z)<1);
});

test('vessels reject external relay endpoints before creating keys or a node', async () => {
  for (const relay of ['wss://relay.example/relay', 'ws://192.168.1.2:3000/relay',
    'ws://localhost:3000/relay?external=1', 'ws://user@127.0.0.1:3000/relay']) {
    await assert.rejects(openVessel({sea:'anything',seed:1,relay}), /このPC/);
  }
});
