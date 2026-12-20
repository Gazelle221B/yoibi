// One frame, one real captain. Only the navigator, clock probes, ICE endpoint
// guard and an origin-locked relay are specific to this measurement.
import { EVENT_AOI_NODES, EVENT_NEIGHBORS, EVENT_PEER_CONNECTED, EVENT_PEER_DISCONNECTED,
  EVENT_RAW, getVersion, setLogLevel } from '@tik-choco/mistlib-web';
import { openVessel } from '../../web/mist/companion.js';
import { HELLO_DELIVERY } from '../../web/mist/fleet.js';
import { installIceAudit } from './voyage-ice.mjs';

import { CONTROL, STATE, WINDOW } from '../../web/mist/fleet-protocol.js';

const relay = 'ws://' + location.host + '/relay';
window.WebSocket = class extends WebSocket {
  constructor(url, ...args) {
    if (url !== relay) throw Error('Unexpected signaling endpoint');
    super(url, ...args);
  }
};

const channels = new Set();
const audit = installIceAudit(c => {
  channels.add(c);
  c.addEventListener('close', () => channels.delete(c));
});
let vessel, joinedAt, sail, observation, signal, maxBuffered = 0, warnings = 0;
const sent = [], samples = [], signals = [], heard = [], timings = [], targets = [];
const decoder = new TextDecoder();
let neighbors = new Set(), nearby = [], ownPeers = 0, ownPackets = 0, malformed = 0;
const history = new Set(), late = new Map(), raw = new Map(), dropped = [];
function trace(type, id, payload, room) {
  if (room === vessel.link.room) {
    if (type === EVENT_PEER_CONNECTED) ownPeers++;
    if (type === EVENT_RAW) ownPackets++;
    return;
  }
  if (type === EVENT_PEER_CONNECTED) {
    neighbors.add(id); history.add(id);
  } else if (type === EVENT_PEER_DISCONNECTED) {
    neighbors.delete(id); dropped.push([Date.now(),id]);
  } else if (type === EVENT_NEIGHBORS || type === EVENT_AOI_NODES) {
    const nodes = JSON.parse(decoder.decode(payload)).map(n => n.id);
    if (type === EVENT_AOI_NODES) nearby = nodes;
    else {
      neighbors = new Set(nodes);
      for (const key of neighbors) history.add(key);
    }
  } else if (type === EVENT_RAW) {
    const bytes = new Uint8Array(payload);
    if (bytes[0] === STATE) raw.set(id,Date.now());
    if (bytes[0] === CONTROL) {
      try {
        const [[kind,,,stamp]] = JSON.parse(decoder.decode(bytes.subarray(1)));
        if (kind === 'hello' && Date.now() - stamp > WINDOW) late.set(id,Date.now());
      } catch { malformed++; }
    }
  }
}

window.start = async ({ index, invite, epoch }) => {
  await setLogLevel('warn');
  joinedAt = Date.now();
  vessel = await openVessel({
    sea: invite, seed: 2026, relay, onStatus: () => { warnings++; },
    onSignal: ({ id, signedAt }) => heard.push([Date.now(), id, signedAt]),
  });
  vessel.link.node.onEvent(trace);
  const { maxConnectionCount, hopCount, iceServers, aoiRange, connectionMode } = vessel.link.node.getConfig();
  if (iceServers.length || aoiRange !== 480) throw Error('Unexpected production config');
  function tick() {
    const phase = index * 2.4 + (Date.now() - epoch) / 4000;
    const x = (index % 8 - 3.5) * 190 + 20 * Math.cos(phase);
    const z = (Math.floor(index / 8) - 3.5) * 190 + 20 * Math.sin(phase);
    const at = vessel.fleet.update({ x, z, yaw: -phase, speed: 5,
      voyages: 0, score: 0, cargo: 1, hp: 100, dim: false, tide: 0 });
    if (Number.isFinite(at)) sent.push([at, x, z]);
    // The real publisher enforces its own >=250 ms interval. A timer firing
    // slightly early should not systematically discard alternate ticks.
    sail = setTimeout(tick, at ? 250 : 4);
  }
  tick();
  let previous = performance.now();
  observation = setInterval(() => {
    const t = performance.now();
    const ships = vessel.fleet.ships(), now = Date.now();
    const recent = (log, window) => [...log].filter(([,at]) => now-at < window).map(([id])=>id);
    samples.push([now, ships.map(s => [s.id, now - s.sentAt]), vessel.fleet.contacts(),
      { links:[...neighbors], previous:[...history], nearby, late:recent(late,WINDOW), raw:recent(raw,500) }]);
    timings.push([now, Math.max(0, Math.round(t - previous - 100))]);
    previous = t;
    for (const c of channels) if (c.readyState === 'open') maxBuffered = Math.max(maxBuffered, c.bufferedAmount);
  }, 100);
  return { version: await getVersion(), maxConnectionCount, hopCount, aoiRange, connectionMode,
    helloDelivery:HELLO_DELIVERY, keep:vessel.fleet.stats().keep };
};

window.horn = time => {
  clearTimeout(signal);
  signal = setTimeout(() => {
    const now = Date.now();
    signals.push(now);
    targets.push([now, vessel.fleet.ships().map(s => [s.id, now - s.sentAt]), vessel.fleet.contacts()]);
    vessel.fleet.signal(1);
  }, Math.max(0, time - Date.now()));
};

window.report = async () => {
  const { firstVerifiedAt, txBytes, rxBytes, overflow, held, expired } = vessel.fleet.stats();
  const ice = await audit.report();
  const row = { id: vessel.link.id, sent: sent.slice(), samples: samples.splice(0),
    signals: signals.splice(0), heard: heard.splice(0), timings: timings.splice(0),
    firstSeenMs: firstVerifiedAt ? firstVerifiedAt - joinedAt : null,
    ownPeers,ownPackets,malformed,dropped:dropped.splice(0),
    overflow,held,expired,targets:targets.splice(0),
    txBytes, rxBytes, warnings, maxBuffered, ice };
  // Retain the last true position until the next update.
  sent.splice(0, Math.max(0, sent.length - 1));
  return row;
};

window.stop = () => {
  clearTimeout(sail);
  clearInterval(observation);
  clearTimeout(signal);
  vessel?.close();
  audit.close();
};
