// Shared ephemeral Nostr subscription rules. Envelope authentication remains at the endpoints.
const kinds = [25049, 25050];
const hex = value => typeof value === 'string' && /^[a-f0-9]{64}$/.test(value);
const list = values => Array.isArray(values) && values.length > 0 && values.length <= 16 &&
  values.every(v => typeof v === 'string' && v.length > 0 && v.length <= 256);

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

export function createRelayCore({ send, force, observe, delivered }) {
  const subscriptions = new Map();
  return {
    add(client) { subscriptions.set(client, new Map()); },
    remove(client) { subscriptions.delete(client); },
    clear() { subscriptions.clear(); },
    receive(client, text) {
      const subs = subscriptions.get(client);
      if (!subs) return;
      let msg;
      try { msg = JSON.parse(text); } catch { return force(client, 1007); }
      if (!Array.isArray(msg)) return force(client, 1008);
      const [op, arg, ...filters] = msg;
      if (op === 'EVENT' && msg.length === 2 && validEvent(arg)) {
        const scope = observe?.(arg);
        send(client, ['OK', arg.id, true, '']);
        for (const [peer, active] of subscriptions) {
          for (const [key, rules] of active) {
            if (rules.some(f => matches(f, arg)) && send(peer, ['EVENT', key, arg])) delivered?.(scope);
          }
        }
        return;
      }
      if (typeof arg !== 'string' || !arg.length || arg.length > 128) return force(client, 1008);
      if (op === 'CLOSE' && msg.length === 2) return subs.delete(arg);
      if (op !== 'REQ' || !filters.length || filters.length > 4 || !filters.every(validFilter) ||
          (subs.size >= 16 && !subs.has(arg))) return force(client, 1008);
      subs.set(arg, filters);
      send(client, ['EOSE', arg]);
    },
  };
}
