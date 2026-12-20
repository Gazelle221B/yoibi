import { MistNode, EVENT_PEER_CONNECTED, EVENT_PEER_DISCONNECTED, EVENT_RAW, EVENT_AOI_NODES,
  DELIVERY_UNRELIABLE, DELIVERY_UNRELIABLE_ORDERED, getVersion, setLogLevel } from '@tik-choco/mistlib-web';

import { loopbackCandidate, loopbackSdp } from './loopback.mjs';

const ice = { inlineCandidates: 0 };
const pcs = new Set();
const channels = new Set();
let probes = [], probeTimer, lastProbe;
function sample() {
  const now = performance.now();
  let bytes = 0, max = 0;
  for (const channel of channels) {
    if (channel.readyState !== 'open') continue;
    const b = channel.bufferedAmount;
    bytes += b;
    max = Math.max(max, b);
  }
  probes.push([Date.now(), Math.max(0, Math.round(now - lastProbe - 100)), bytes, max]);
  lastProbe = now;
}
const observe = channel => {
  channels.add(channel);
  channel.addEventListener('close', () => channels.delete(channel));
};

// Chrome's default_public_interface_only sockets accept packets on loopback.
// Keep the original UDP port, ICE credentials, DTLS and SCTP. Never pass a
// non-loopback destination (including mDNS) to native ICE.
window.RTCPeerConnection = class extends RTCPeerConnection {
  constructor(options) {
    if (options?.iceServers?.length) throw Error('ICE servers forbidden');
    super(options);
    pcs.add(this);
    this.addEventListener('datachannel', e => observe(e.channel));
    this.addEventListener('connectionstatechange', () => {
      if (this.connectionState === 'closed') pcs.delete(this);
    });
  }
  close() {
    pcs.delete(this);
    super.close();
  }
  createDataChannel(...args) {
    const channel = super.createDataChannel(...args);
    observe(channel);
    return channel;
  }
  setRemoteDescription({ type, sdp }) {
    return super.setRemoteDescription({ type, sdp: loopbackSdp(sdp, ice) });
  }
  addIceCandidate(c) {
    if (!c?.candidate) return super.addIceCandidate(c);
    const candidate = loopbackCandidate(c.candidate);
    if (!candidate) return Promise.resolve();
    return super.addIceCandidate({ candidate, sdpMid: c.sdpMid, sdpMLineIndex: c.sdpMLineIndex,
      usernameFragment: c.usernameFragment });
  }
};

const relay = 'ws://' + location.host + '/relay';
window.WebSocket = class extends WebSocket {
  constructor(url, ...rest) {
    if (url !== relay) throw Error('Unexpected signaling endpoint');
    super(url, ...rest);
  }
};

const connected = new Set();
const sent = [], received = [], changes = [];
const room = 'yoibi-lab';
let node, timer, sequence = 0, invalid = 0;
const name = i => 'captain-' + i;

window.start = async ({ index, invite, epoch, cap, mode }) => {
  let nearby = [];
  const decoder = new TextDecoder();
  await setLogLevel('error');
  node = new MistNode(name(index), { iceServers: [], maxConnectionCount: cap, aoiRange: 450,
    ...(mode === 'compact' ? { hopCount: 1 } : {}),
    signaling: { mode: 'nostr', nostr: { relays: [relay], inviteSalt: 'yoibi-bench', inviteCode: invite } } });
  await node.init();
  const config = node.getConfig();
  if (config.hopCount !== (mode === 'compact' ? 1 : 2) || config.iceServers?.length !== 0 || config.maxConnectionCount !== cap || config.aoiRange !== 450)
    throw Error('Config mismatch ' + Object.keys(config));
  node.onEvent((kind, from, payload, roomId) => {
    if (roomId !== room) return;
    if (kind === EVENT_AOI_NODES) {
      nearby = JSON.parse(decoder.decode(payload));
      return;
    }
    const id = Number(from.slice(8));
    if (kind === EVENT_PEER_CONNECTED || kind === EVENT_PEER_DISCONNECTED) {
      if (kind === EVENT_PEER_CONNECTED) connected.add(id);
      else connected.delete(id);
      changes.push([Date.now(), id, kind === EVENT_PEER_CONNECTED]);
    }
    if (kind !== EVENT_RAW) return;
    const data = new Uint8Array(payload);
    const view = new DataView(data.buffer);
    if (data.length !== 24 || from !== name(view.getUint32(0)) || id === index) { invalid++; return; }
    received.push([Date.now(), id, view.getUint32(4), view.getFloat64(8), view.getFloat32(16), view.getFloat32(20)]);
  });
  await node.joinRoomAsync(room);
  lastProbe = performance.now();
  probeTimer = setInterval(sample, 100);
  function tick() {
    const now = Date.now();
    const phase = index * 2.4 + (now - epoch) / 4000;
    const x = Math.fround(index % 8 * 215 + 20 * Math.cos(phase));
    const z = Math.fround(Math.floor(index / 8) * 215 + 20 * Math.sin(phase));
    node.updatePosition(x, 0, z, room);
    const view = new DataView(new ArrayBuffer(24));
    view.setUint32(0, index);
    view.setUint32(4, ++sequence);
    view.setFloat64(8, now);
    view.setFloat32(16, x);
    view.setFloat32(20, z);
    let attempted;
    if (mode === 'broadcast') {
      node.sendMessage(null, view.buffer, DELIVERY_UNRELIABLE, room);
    } else {
      const distance = p => Math.hypot(p.x - x, p.z - z);
      const targets = nearby.filter(p => p.id !== name(index) && distance(p) <= 450)
        .sort((a, b) => distance(a) - distance(b)).slice(0, 12);
      for (const p of targets) node.sendMessage(p.id, view.buffer, DELIVERY_UNRELIABLE_ORDERED, room);
      attempted = targets.map(p => Number(p.id.slice(8)));
    }
    sent.push([now, sequence, x, z, attempted]);
  }
  tick();
  timer = setInterval(tick, 250);
  return getVersion();
};

window.report = async () => {
  const active = [...pcs].filter(pc => pc.connectionState === 'connected');
  const rtc = { ...ice, missingRemoteTypes: {}, rttMs: [], bytesSent: 0, discarded: 0, messagesSent: 0, messagesReceived: 0, dataChannels: 0 };
  let loopback = 0, bytesReceived = 0, retriedLocal = 0, unverifiedLocal = 0;
  let retriedRemote = 0, missingRemote = 0, otherRemote = 0;
  async function inspect(pc, retry) {
    const stats = await pc.getStats();
    for (const s of stats.values()) {
      if (s.type !== 'transport' || !s.selectedCandidatePairId) continue;
      const pair = stats.get(s.selectedCandidatePairId);
      const local = stats.get(pair.localCandidateId), remote = stats.get(pair.remoteCandidateId);
      if (remote.address !== '127.0.0.1') {
        // Chrome may redact peer-reflexive candidate addresses in getStats.
        // Do not count an unverified endpoint even if its channel is open.
        if (remote.address) {
          otherRemote++;
          pc.close();
          return;
        }
        if (!retry) {
          missingRemote++;
          const type = remote.candidateType ?? 'unknown';
          rtc.missingRemoteTypes[type] = (rtc.missingRemoteTypes[type] ?? 0) + 1;
          return;
        }
        retriedRemote++;
        await new Promise(resolve => setTimeout(resolve, 300));
        return inspect(pc, false);
      }
      if (local.address !== '127.0.0.1') {
        if (!retry) { unverifiedLocal++; return; }
        retriedLocal++;
        await new Promise(resolve => setTimeout(resolve, 300));
        return inspect(pc, false);
      }
      loopback++;
      bytesReceived += pair.bytesReceived;
      if (Number.isFinite(pair.currentRoundTripTime)) rtc.rttMs.push(pair.currentRoundTripTime * 1000);
      rtc.bytesSent += pair.bytesSent;
      rtc.discarded += pair.packetsDiscardedOnSend ?? 0;
      for (const dc of stats.values()) if (dc.type === 'data-channel') {
        rtc.dataChannels++;
        rtc.messagesSent += dc.messagesSent;
        rtc.messagesReceived += dc.messagesReceived;
      }
      return;
    }
  }
  await Promise.all(active.map(pc => inspect(pc, true)));
  const open = [...channels].filter(c => c.readyState === 'open');
  const channelModes = {};
  for (const c of open) {
    const key = JSON.stringify([c.ordered, c.maxRetransmits, c.maxPacketLifeTime]);
    channelModes[key] = (channelModes[key] ?? 0) + 1;
  }
  return { rtc, channelModes, probes: probes.splice(0),
    retriedLocal, unverifiedLocal, retriedRemote, missingRemote, otherRemote, sent, received: received.splice(0), changes: changes.splice(0), invalid,
    connected: [...connected], pcs: active.length, loopback, bytesReceived,
    channels: open.length };
};
window.stop = () => {
  clearInterval(timer);
  clearInterval(probeTimer);
  node?.leaveAllRooms();
  for (const pc of pcs) pc.close();
};
