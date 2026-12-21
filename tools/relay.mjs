import { WebSocketServer, WebSocket } from 'ws';
import { createHash } from 'node:crypto';
import { createRelayCore } from './relay-core.mjs';

const loopback = new Set(['127.0.0.1', '::1', '::ffff:127.0.0.1']);
function allowed(req, path) {
  const { socket, headers: { host, origin } } = req;
  if (req.url !== path || !loopback.has(socket.remoteAddress) || !loopback.has(socket.localAddress)) return false;
  const scheme = socket.encrypted ? 'https' : 'http';
  const port = socket.localPort === (socket.encrypted ? 443 : 80) ? '' : ':' + socket.localPort;
  return ['127.0.0.1', 'localhost', '[::1]'].some(name => host === name + port) &&
    origin === scheme + '://' + host;
}

// Loopback MistLib signaling only. Both kinds are ephemeral. MistLib authenticates
// the envelopes at the endpoints. The relay never stores or decrypts them.
export function attachRelay(httpServer, { path = '/relay', measure = false } = {}) {
  // A bounded, in-memory table of digests. Never expose tags or identities.
  // Scopes rotate in MistLib, so a dominant scope is a traffic observation,
  // not proof that all remaining scopes belong to crew rooms.
  const meter = measure ? { accepted:0, denied:0, forced:0, events:0, deliveries:0 } : null;
  const scopes = measure ? new Map() : null;
  const unknown = measure ? { events:0, deliveries:0 } : null;
  const forced = measure ? new WeakSet() : null;
  function force(ws, code) {
    if (meter && !forced.has(ws)) { forced.add(ws); meter.forced++; }
    return code ? ws.close(code) : ws.terminate();
  }
  function observe(event) {
    meter.events++;
    const tags = event.tags.filter(t => t[0] === 'd');
    if (tags.length !== 1 || !tags[0][1] || tags[0][1].length > 256) {
      unknown.events++; return unknown;
    }
    const key = createHash('sha256').update(tags[0][1]).digest('hex');
    let scope = scopes.get(key);
    if (!scope && scopes.size < 256) {
      scope = { events:0, deliveries:0, discovery:0, signaling:0 };
      scopes.set(key, scope);
    }
    if (!scope) { unknown.events++; return unknown; }
    scope.events++;
    scope[event.kind === 25049 ? 'discovery' : 'signaling']++;
    return scope;
  }
  function metrics() {
    if (!meter) return;
    const rows = [...scopes.values()];
    const ranked = rows.toSorted((a,b) => b.events-a.events || b.deliveries-a.deliveries);
    const dominant = { ...(ranked[0] ?? {events:0,deliveries:0,discovery:0,signaling:0}) };
    const other = rows.slice().reduce((a,b) => ({ events:a.events+b.events, deliveries:a.deliveries+b.deliveries }), {events:0,deliveries:0});
    other.events -= dominant.events; other.deliveries -= dominant.deliveries;
    const share = (n,d) => d ? +(100*n/d).toFixed(3) : null;
    return { ...meter, scopes:scopes.size, scopeLimit:256, dominant, other,
      unclassified:{...unknown}, dominantSharePct:share(dominant.events,meter.events),
      otherSharePct:share(other.events,meter.events),
      unclassifiedSharePct:share(unknown.events,meter.events),
      dominantDeliverySharePct:share(dominant.deliveries,meter.deliveries),
      otherDeliverySharePct:share(other.deliveries,meter.deliveries) };
  }
  const wss = new WebSocketServer({ noServer: true, maxPayload: 64 * 1024, perMessageDeflate: false });
  const core = createRelayCore({send, force, observe: meter ? observe : undefined,
    delivered: meter ? scope => { meter.deliveries++; scope.deliveries++; } : undefined});
  function upgrade(req, socket, head) {
    if (!allowed(req, path) || wss.clients.size >= 128) {
      if (meter) meter.denied++;
      return socket.destroy();
    }
    wss.handleUpgrade(req, socket, head, ws => {
      if (meter) meter.accepted++;
      core.add(ws);
      let messages = 0, bytes = 0, start = Date.now();
      ws.on('error', () => force(ws));
      ws.once('close', () => core.remove(ws));
      ws.on('message', (data, binary) => {
        if (Date.now() - start >= 1000) {
          messages = bytes = 0;
          start = Date.now();
        }
        bytes += data.length;
        if (binary || ++messages > 512 || bytes > 2 ** 20) return force(ws);
        core.receive(ws, data.toString());
      });
    });
  }
  function send(ws, message) {
    if (ws.readyState !== WebSocket.OPEN) return;
    if (ws.bufferedAmount > 1024 * 1024) return force(ws);
    ws.send(JSON.stringify(message));
    return true;
  }
  httpServer.on('upgrade', upgrade);
  let closed = false;
  function close() {
    if (closed) return;
    closed = true;
    httpServer.off('upgrade', upgrade);
    httpServer.off('close', close);
    for (const ws of wss.clients) ws.terminate();
    core.clear();
    wss.close();
  }
  httpServer.once('close', close);
  return { close, metrics };
}
