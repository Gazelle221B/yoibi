import { WebSocketServer, WebSocket } from 'ws';
import { createHash } from 'node:crypto';

const loopback = new Set(['127.0.0.1', '::1', '::ffff:127.0.0.1']);
const kinds = [25049, 25050];
const hex = value => typeof value === 'string' && /^[a-f0-9]{64}$/.test(value);
const list = values => Array.isArray(values) && values.length > 0 && values.length <= 16 &&
  values.every(v => typeof v === 'string' && v.length > 0 && v.length <= 256);

function allowed(req, path) {
  const { socket, headers: { host, origin } } = req;
  if (req.url !== path || !loopback.has(socket.remoteAddress) || !loopback.has(socket.localAddress)) return false;
  const scheme = socket.encrypted ? 'https' : 'http';
  const port = socket.localPort === (socket.encrypted ? 443 : 80) ? '' : ':' + socket.localPort;
  return ['127.0.0.1', 'localhost', '[::1]'].some(name => host === name + port) &&
    origin === scheme + '://' + host;
}

// MistLib probes liveness with a room-scoped REQ and limit: 0, then closes
// that subscription after EOSE. The history limit does not restrict live events.
function validFilter(f) {
  return f && Array.isArray(f.kinds) && f.kinds.length > 0 && f.kinds.length <= 2 &&
    f.kinds.every(k => kinds.includes(k)) && list(f['#d']) &&
    (!f.kinds.includes(25050) || list(f['#p'])) &&
    Object.keys(f).every(key => ['kinds', '#d', '#p', 'since', 'until', 'authors', 'ids', 'limit'].includes(key)) &&
    (f.limit === undefined || (Number.isSafeInteger(f.limit) && f.limit >= 0)) &&
    [f.since, f.until].every(v => v === undefined || Number.isSafeInteger(v)) &&
    [f.authors, f.ids, f['#p']].every(v => v === undefined || list(v));
}

function validEvent(e) {
  return e && kinds.includes(e.kind) && hex(e.id) && hex(e.pubkey) &&
    typeof e.sig === 'string' && /^[a-f0-9]{128}$/.test(e.sig) &&
    Number.isSafeInteger(e.created_at) && typeof e.content === 'string' &&
    Array.isArray(e.tags) && e.tags.length <= 32 &&
    e.tags.every(t => Array.isArray(t) && t.length <= 16 && t.every(v => typeof v === 'string')) &&
    e.tags.some(t => t[0] === 'd' && t[1]) &&
    (e.kind !== 25050 || e.tags.some(t => t[0] === 'p' && t[1]));
}

function matches(f, e) {
  return f.kinds.includes(e.kind) && !(e.created_at < f.since || e.created_at > f.until) &&
    (!f.authors || f.authors.includes(e.pubkey)) && (!f.ids || f.ids.includes(e.id)) &&
    ['p', 'd'].every(key => !f['#' + key] || e.tags.some(t => t[0] === key && f['#' + key].includes(t[1])));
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
  const subscriptions = new Map();
  function upgrade(req, socket, head) {
    if (!allowed(req, path) || wss.clients.size >= 128) {
      if (meter) meter.denied++;
      return socket.destroy();
    }
    wss.handleUpgrade(req, socket, head, ws => {
      if (meter) meter.accepted++;
      const subs = new Map();
      subscriptions.set(ws, subs);
      let messages = 0, bytes = 0, start = Date.now();
      ws.on('error', () => force(ws));
      ws.once('close', () => subscriptions.delete(ws));
      ws.on('message', (data, binary) => {
        if (Date.now() - start >= 1000) {
          messages = bytes = 0;
          start = Date.now();
        }
        bytes += data.length;
        if (binary || ++messages > 512 || bytes > 2 ** 20) return force(ws);
        let msg;
        try { msg = JSON.parse(data.toString()); } catch { return force(ws, 1007); }
        if (!Array.isArray(msg)) return force(ws, 1008);
        const [op, arg, ...filters] = msg;
        if (op === 'EVENT' && msg.length === 2 && validEvent(arg)) {
          const scope = meter ? observe(arg) : null;
          send(ws, ['OK', arg.id, true, '']);
          for (const [client, active] of subscriptions) {
            for (const [key, rules] of active) {
              if (rules.some(f => matches(f, arg))) {
                const sent = send(client, ['EVENT', key, arg]);
                if (meter && sent) { meter.deliveries++; scope.deliveries++; }
              }
            }
          }
          return;
        }
        if (typeof arg !== 'string' || !arg.length || arg.length > 128) return force(ws, 1008);
        if (op === 'CLOSE' && msg.length === 2) return subs.delete(arg);
        if (op !== 'REQ' || !filters.length || filters.length > 4 || !filters.every(validFilter) ||
            (subs.size >= 16 && !subs.has(arg))) return force(ws, 1008);
        subs.set(arg, filters);
        send(ws, ['EOSE', arg]);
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
    subscriptions.clear();
    wss.close();
  }
  httpServer.once('close', close);
  return { close, metrics };
}
