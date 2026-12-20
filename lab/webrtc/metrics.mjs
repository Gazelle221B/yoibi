const inRange = (a, b) => Math.hypot(a[2] - b[2], a[3] - b[3]) <= 450;
const pct = (n, total) => total ? +(100 * n / total).toFixed(3) : null;
const lastAt = (values, time) => values.findLast(v => v[0] <= time);
function p95(values) {
  values.sort((a, b) => a - b);
  return values[Math.ceil(values.length * .95) - 1] ?? null;
}
function age95(values) {
  const age = p95(values);
  return Number.isFinite(age) ? age : null;
}

// Evaluate against the send ledgers, never the overlay's discovered-neighbor list.
// A missing sample has infinite age. JSON represents an unbounded percentile as null.
export function summarize(rows, start, end) {
  const times = [], latencies = [];
  const windows = Array.from({ length: Math.ceil((end - start) / 3000) }, (_, i) => ({
    offsetMs: i * 3000, expected: 0, attempted: 0, transit: [], age: [], lag: [], queue: []
  }));
  const atTime = t => windows[Math.floor((t - start) / 3000)];
  const channelModes = {};
  const rtt = [], lag = [];
  const ledgers = rows.map(r => new Map(r.sent.map(v => [v[1], v])));
  const nodes = rows.map((r, index) => {
    const inbox = rows.map(() => new Map());
    let invalid = r.invalid, duplicates = 0, expected = 0, delivered = 0, stale = 0, samples = 0;
    let gaps = 0, gapsOver3s = 0, maxGapMs = 0, unseen = 0, pairs = 0, heard = 0;
    let attempted = 0, late = 0, maxQueued = 0, maxChannel = 0, queuedSamples = 0;
    const delays = [];
    for (const [t, slip, queued, peak] of r.probes ?? []) {
      if (t < start || t >= end) continue;
      delays.push(slip);
      lag.push(slip);
      atTime(t).lag.push(slip);
      atTime(t).queue.push(queued);
      if (queued) queuedSamples++;
      maxQueued = Math.max(maxQueued, queued);
      maxChannel = Math.max(maxChannel, peak);
    }
    for (const [k, count] of Object.entries(r.channelModes ?? {})) channelModes[k] = (channelModes[k] ?? 0) + count;
    rtt.push(...(r.rtc?.rttMs ?? []));
    for (const [at, sender, seq, ts, x, z] of r.received) {
      if (at < start - 3000 || at > end + 1000) continue;
      const msg = ledgers[sender]?.get(seq);
      if (!msg || at < ts || ts !== msg[0] || x !== msg[2] || z !== msg[3]) { invalid++; continue; }
      if (inbox[sender].has(seq)) duplicates++;
      else inbox[sender].set(seq, [at, ts]);
    }
    for (let j = 0; j < rows.length; j++) {
      if (j === index) continue;
      const other = rows[j].sent;
      let wanted = 0, got = 0;
      for (const msg of other) {
        if (msg[0] < start || msg[0] >= end) continue;
        const local = lastAt(r.sent, msg[0]);
        if (!local || !inRange(local, msg)) continue;
        wanted++;
        const window = atTime(msg[0]);
        window.expected++;
        if (!msg[4] || msg[4].includes(index)) { attempted++; window.attempted++; }
        const arrival = inbox[j].get(msg[1]);
        if (arrival && arrival[0] <= end + 1000) {
          got++;
          latencies.push(arrival[0] - msg[0]);
          window.transit.push(arrival[0] - msg[0]);
          if (arrival[0] - msg[0] > 500) late++;
        }
      }
      if (wanted) pairs++;
      if (got) heard++;
      expected += wanted;
      delivered += got;
      const arrivals = [...inbox[j].values()].sort((a, b) => a[0] - b[0]);
      let cursor = 0, latest = -Infinity, gap = 0;
      for (let t = start; t < end; t += 100) {
        while (cursor < arrivals.length && arrivals[cursor][0] <= t) latest = Math.max(latest, arrivals[cursor++][1]);
        const here = lastAt(r.sent, t), there = lastAt(other, t);
        if (!here || !there || !inRange(here, there)) { gap = 0; continue; }
        samples++;
        const age = t - latest;
        times.push(age);
        atTime(t).age.push(age);
        if (!Number.isFinite(age)) unseen++;
        if (age > 500) {
          stale++;
          if (!gap) gaps++;
          gap += 100;
          if (gap === 3100) gapsOver3s++;
          maxGapMs = Math.max(maxGapMs, gap);
        } else gap = 0;
      }
    }
    return { index, sent: r.sent.filter(m => m[0] >= start && m[0] < end).length,
      peers: r.connected, retriedLocal: r.retriedLocal ?? 0, unverifiedLocal: r.unverifiedLocal ?? 0,
      retriedRemote: r.retriedRemote ?? 0, missingRemote: r.missingRemote ?? 0, otherRemote: r.otherRemote ?? 0,
      pcs: r.pcs, loopback: r.loopback, channels: r.channels, bytesReceived: r.bytesReceived,
      disconnects: r.changes.filter(([at, , up]) => !up && at >= start && at < end).length,
      expected, delivered, recallPct: pct(delivered, expected), pairs, heard, samples, stale,
      attempted, late, probes: delays.length, lagP95Ms: p95(delays), lagMaxMs: Math.max(0, ...delays),
      maxQueued, maxChannel, queuedSamples, rtc: r.rtc, channelModes: r.channelModes,
      gaps, gapsOver3s, maxGapMs, unseen, invalid, duplicates };
  });
  const sum = key => nodes.reduce((total, row) => total + row[key], 0);
  const recallPct = pct(sum('delivered'), sum('expected'));
  const age = age95(times);
  const activeNodes = nodes.filter(n => n.pcs && n.channels && n.peers.length && n.delivered).length;
  const reciprocalLinks = nodes.reduce((count, n) => count +
    n.peers.filter(j => j > n.index && nodes[j].peers.includes(n.index)).length, 0);
  return { activeNodes, reciprocalLinks, retriedLocal: sum('retriedLocal'), unverifiedLocal: sum('unverifiedLocal'),
    retriedRemote: sum('retriedRemote'), missingRemote: sum('missingRemote'), otherRemote: sum('otherRemote'),
    verifiedNodes: nodes.filter(n => n.pcs > 0 && n.pcs === n.loopback && n.channels && n.peers.length && n.delivered).length,
    connectedPCs: sum('pcs'), loopback: sum('loopback'),
    minPCs: Math.min(...nodes.map(n => n.pcs)), maxPCs: Math.max(...nodes.map(n => n.pcs)),
    disconnects: sum('disconnects'), meanHz: +(sum('sent') * 1000 / (end - start) / rows.length).toFixed(3),
    expected: sum('expected'), delivered: sum('delivered'), recallPct, directedPairs: sum('pairs'),
    heardPairs: sum('heard'), samples: sum('samples'), stale: sum('stale'), unseen: sum('unseen'),
    freshPct: pct(sum('samples') - sum('stale'), sum('samples')), ageP95Ms: age,
    transitP95Ms: p95(latencies), gaps: sum('gaps'), gapsOver3s: sum('gapsOver3s'), maxGapMs: Math.max(...nodes.map(n => n.maxGapMs)),
    invalid: sum('invalid'), duplicates: sum('duplicates'),
    diagnostics: {
      notTargeted: sum('expected') - sum('attempted'), missing: sum('expected') - sum('delivered'),
      late: sum('late'), lagP95Ms: p95(lag), lagMaxMs: Math.max(...nodes.map(n => n.lagMaxMs)),
      maxQueued: Math.max(...nodes.map(n => n.maxQueued)), maxChannel: Math.max(...nodes.map(n => n.maxChannel)),
      probes: sum('probes'), queuedSamples: sum('queuedSamples'), channelModes, rttP95Ms: p95(rtt),
      trend: windows.map(({offsetMs, expected, attempted, transit, age, lag, queue}) => ({
        offsetMs, expected, attempted, delivered: transit.length, transitP95Ms: p95(transit),
        ageP95Ms: age95(age),
        lagP95Ms: p95(lag), maxQueued: Math.max(0, ...queue)
      }))
    },
    passed: activeNodes === rows.length && sum('expected') > 0 && sum('delivered') * 100 >= 95 * sum('expected') &&
      Number.isFinite(age) && age <= 500 && !sum('invalid') && nodes.every(n => n.pcs === n.loopback), nodes };
}
