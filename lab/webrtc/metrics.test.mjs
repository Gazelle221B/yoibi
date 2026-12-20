import { test } from 'node:test';
import assert from 'node:assert/strict';
import { summarize } from './metrics.mjs';

function pair(distance) {
  return [0, 1].map(i => ({
    sent: Array.from({ length: 4 }, (_, j) => [j * 250, j + 1, i * distance, 0]),
    received: [], changes: [], invalid: 0, connected: [1 - i], pcs: 1, loopback: 1,
    channels: 1, bytesReceived: 0
  }));
}
function deliver(rows, i) {
  rows[i].received = rows[1 - i].sent.map(([t, seq, x, z]) => [t, 1 - i, seq, t, x, z]);
}

test('inclusive 450 m, unique updates and sampled state age', () => {
  const rows = pair(450);
  deliver(rows, 0);
  deliver(rows, 1);
  rows[0].received.push(rows[0].received[0]);
  const result = summarize(rows, 0, 1000);
  assert.equal(result.delivered, 8);
  assert.equal(result.recallPct, 100);
  assert.equal(result.duplicates, 1);
  assert.equal(result.ageP95Ms, 200);
  assert.equal(result.reciprocalLinks, 1);
  assert.equal(result.passed, true);
  assert.equal(summarize(pair(451), 0, 1000).expected, 0);
});
test('silent neighbor stays in denominator and contributes infinite age', () => {
  const rows = pair(300);
  deliver(rows, 0);
  const result = summarize(rows, 0, 1000);
  assert.equal(result.recallPct, 50);
  assert.equal(result.ageP95Ms, null);
  assert.equal(result.gaps, 1);
  assert.equal(result.maxGapMs, 1000);
  assert.equal(result.freshPct, 50);
  assert.equal(result.passed, false);
});
test('mismatched payload rejected, old sequences do not refresh state', () => {
  const rows = pair(300);
  deliver(rows, 0);
  deliver(rows, 1);
  rows[0].received[0][4]++;
  rows[1].received[0][0] = 950;
  const result = summarize(rows, 0, 1000);
  assert.equal(result.invalid, 1);
  assert.equal(result.delivered, 7);
  assert.equal(result.passed, false);
});

test('open channels alone do not prove loopback connectivity', () => {
  const rows = pair(300);
  deliver(rows, 0);
  deliver(rows, 1);
  rows[1].loopback = 0;
  rows[1].missingRemote = 1;
  const result = summarize(rows, 0, 1000);
  assert.equal(result.activeNodes, 2);
  assert.equal(result.verifiedNodes, 1);
  assert.equal(result.missingRemote, 1);
  assert.equal(result.passed, false);
});

test('undiscovered and unreceived targets, cutoff, slow arrivals and per-node probes', () => {
  const rows = pair(300);
  for (const r of rows) {
    r.probes = [[-1, 5000, 20, 20], [100, 5, 9, 7], [1000, 5000, 20, 20]];
    r.rtc = { rttMs: [1, 20] };
    r.channelModes = { '[true,0,null]': 2 };
  }
  deliver(rows, 0);
  rows[0].received[0][0] = 500;
  rows[0].received[1][0] = 2000;
  rows[0].received[2][0] = 2001;
  for (const m of rows[0].sent) m.push([]);
  const r = summarize(rows, 0, 1000);
  assert.equal(r.expected, 8);
  assert.equal(r.diagnostics.notTargeted, 4);
  assert.equal(r.diagnostics.missing, 5);
  assert.equal(r.diagnostics.late, 1);
  assert.equal(r.diagnostics.lagMaxMs, 5);
  assert.equal(r.diagnostics.maxQueued, 9);
  assert.equal(r.diagnostics.maxChannel, 7);
  assert.equal(r.diagnostics.queuedSamples, 2);
  assert.equal(r.diagnostics.rttP95Ms, 20);
  assert.equal(r.diagnostics.channelModes['[true,0,null]'], 4);
  assert.equal(r.diagnostics.trend[0].ageP95Ms, null);
  assert.equal(r.diagnostics.trend[0].transitP95Ms, 1750);
  assert.equal(r.passed, false);
});

test('time series uses send time for delivery and sample time for freshness', () => {
  const rows = pair(300);
  for (const r of rows) r.sent.push([3000, 5, r.sent[0][2], 0]);
  deliver(rows, 0);
  deliver(rows, 1);
  rows[0].received[3][0] = 3100;
  const r = summarize(rows, 0, 3200);
  assert.deepEqual(r.diagnostics.trend.map(w => w.delivered), [8,2]);
  assert.deepEqual(r.diagnostics.trend.map(w => w.transitP95Ms), [2350,0]);
  assert.equal(r.diagnostics.trend[1].ageP95Ms, 100);
});

test('each continuous stale interval strictly over three seconds counts once per direction', () => {
  const rows = pair(300);
  assert.equal(summarize(rows, 0, 3000).gapsOver3s, 0);
  assert.equal(summarize(rows, 0, 3100).gapsOver3s, 2);
  const long = summarize(rows, 0, 9300);
  assert.equal(long.gapsOver3s, 2);
  assert.equal(long.maxGapMs, 9300);
});
