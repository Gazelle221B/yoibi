// Only enabled for the isolated ReliableUnordered pilot. Observe the browser's
// actual successful sends before DTLS. Keep the signed bytes inside each
// frame, discard them after matching and return aggregate counts only.
const decoder = new TextDecoder();
const prefix = 'R[["signal",'; // CONTROL = 0x52, followed by the signed JSON
export function auditHornLane() {
  const requested = [], frames = [];
  let reversed = 0, replay = 0, bankCount = 0, ackCount = 0;
  let bankMaxMs = null, ackMaxMs = null, rawMaxMs = null;
  const latest = new Map();
  return {
    request(bytes) { requested.push(decoder.decode(bytes)); },
    sent(channel, data) {
      if (!(data instanceof ArrayBuffer || ArrayBuffer.isView(data))) return;
      const view = data instanceof ArrayBuffer ? new Uint8Array(data) :
        new Uint8Array(data.buffer, data.byteOffset, data.byteLength);
      // Avoid decoding frequent short position datagrams.
      for (let offset = view.indexOf(0x52); offset >= 0; offset = view.indexOf(0x52, offset + 1)) {
        if (view[offset+1] !== 91 || view[offset+2] !== 91) continue;
        const text = decoder.decode(view.subarray(offset));
        if (!text.startsWith(prefix)) continue;
        const reliable = channel.maxRetransmits == null && channel.maxPacketLifeTime == null;
        frames.push({ text, lane: !reliable ? 'other' : channel.ordered ? 'ordered' :
          channel.label === 'reliable-unordered' ? 'unordered' : 'other' });
        break;
      }
    },
    receive(kind, id, stamp, now) {
      const age = now - stamp;
      if (kind === 'signal') {
        rawMaxMs = Math.max(rawMaxMs ?? 0, age);
        latest.set(id, Math.max(latest.get(id) ?? 0, stamp));
      } else if (kind === 'bank') {
        bankCount++;
        bankMaxMs = Math.max(bankMaxMs ?? 0, age);
      } else if (kind === 'ack') {
        ackCount++;
        ackMaxMs = Math.max(ackMaxMs ?? 0, age);
      }
    },
    reject(id, stamp, why) {
      if (why === 'replay') {
        replay++;
        if (stamp < latest.get(id)) reversed++;
      }
    },
    report() {
      const counts = { requested:requested.length, unordered:0, ordered:0, other:0, unmatched:0,
        forwarded:0, forwardedOrdered:0, reversed, replay, rawMaxMs, bankCount, bankMaxMs, ackCount, ackMaxMs };
      const matched = new Set();
      for (const {text,lane} of frames) {
        const index = requested.findIndex((raw, i) => !matched.has(i) && text.startsWith(raw));
        if (index < 0) {
          counts.forwarded++;
          if (lane === 'ordered') counts.forwardedOrdered++;
        } else {
          matched.add(index);
          counts[lane]++;
        }
      }
      counts.unmatched = requested.length - matched.size;
      frames.length = requested.length = 0;
      reversed = replay = bankCount = ackCount = 0;
      bankMaxMs = ackMaxMs = rawMaxMs = null;
      return counts;
    },
  };
}

export function collectHornLanes(rows) {
  const result = {};
  for (const {lanes} of rows) {
    if (!lanes) throw Error('Missing horn lane audit');
    for (const [key,value] of Object.entries(lanes)) {
      result[key] = key.endsWith('MaxMs') ?
        (value === null ? result[key] ?? null : Math.max(result[key] ?? 0, value)) :
        (result[key] ?? 0) + value;
    }
  }
  return result;
}

export function pilotPass(stage) {
  const { lanes:l, mutual:m } = stage;
  return l?.requested > 0 && l.unordered === l.requested && !l.ordered && !l.unmatched && !l.other &&
    !l.reversed && !l.replay && Number.isFinite(l.rawMaxMs) && l.rawMaxMs < 1000 &&
    m.expected > 0 && m.delivered * 10000 >= m.expected * 9997;
}
