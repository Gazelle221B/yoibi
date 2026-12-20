import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';

const load = async file => JSON.parse(await readFile(new URL(file, import.meta.url), 'utf8'));

test('exhibit points to compact runs and matches every reported stage, including failures', async () => {
  const exhibit = await load('exhibit.json');
  const runs = new Map();
  for (const item of exhibit.runs) {
    assert.match(item.source, /^run-\d+\.json$/);
    assert.ok(!runs.has(item.source));
    const log = await load(item.source);
    runs.set(item.source, log);
    assert.deepEqual([log.mode, log.hopCount, log.cap, log.aoiMeters, log.tickMs, log.durationMs],
      ['compact', 1, 12, 450, 250, 12000]);
    assert.equal(item.layout, log.layout ?? 'shared');
    assert.equal(item.peakWorkingSetMiB, log.peakWorkingSetMiB);
    assert.equal(item.failure, log.failure ?? null);
    assert.equal(item.stages.length, log.stages.length);
    for (const [i, stage] of item.stages.entries()) {
      const s = log.stages[i];
      for (const key of ['count', 'activeNodes', 'verifiedNodes', 'connectedPCs', 'loopback',
        'expected', 'delivered', 'recallPct', 'ageP95Ms', 'transitP95Ms', 'meanHz', 'passed']) {
        assert.equal(stage[key], s[key], item.source + ' ' + key);
      }
      // The first compact run predates verifiedNodes. Reconstruct it from
      // every ship's original report, including both endpoint checks.
      const verified = s.nodes.filter(n =>
        n.pcs > 0 && n.pcs === n.loopback && n.channels && n.peers.length && n.delivered).length;
      if ('verifiedNodes' in s) assert.equal(s.verifiedNodes, verified);
      assert.equal(s.passed, verified === s.count && s.invalid === 0 &&
        s.connectedPCs === s.loopback && s.expected > 0 && s.delivered * 100 >= 95 * s.expected &&
        Number.isFinite(s.ageP95Ms) && s.ageP95Ms <= 500);
      if (s.diagnostics) {
        const d = s.diagnostics;
        const sum = key => d.trend.reduce((n, w) => n + w[key], 0);
        assert.equal(sum('expected'), s.expected);
        assert.equal(sum('delivered'), s.delivered);
        assert.equal(sum('attempted') + d.notTargeted, s.expected);
        assert.ok(d.notTargeted <= d.missing && d.late <= s.delivered);
        assert.equal(d.missing, s.expected - s.delivered);
        assert.equal(s.nodes.length, s.count);
      }
    }
  }
  const record = exhibit.record;
  assert.equal(record.sources.length, 2);
  const comparable = [...runs.values()].filter(log => log.layout === record.layout &&
    String(log.stagesRequested) === String(record.stages));
  const pair = record.sources.map(source => runs.get(source));
  assert.ok(comparable.includes(pair[0]));
  assert.equal(comparable.indexOf(pair[1]), comparable.indexOf(pair[0]) + 1);
  for (const log of pair) {
    assert.deepEqual(log.stages.map(s => s.count), record.stages);
    assert.ok(log.stages.every(s => s.passed));
    assert.equal(log.stages.at(-1).count, record.ships);
  }
});
