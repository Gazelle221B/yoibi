import { MistNode, DEFAULT_NOSTR_RELAY_URL, EVENT_RAW } from '@tik-choco/mistlib-web';
import { checkedIceServers } from './connection-options.js';
import { checkInvite } from './crew-protocol.js';

// The SDK has a single callback slot per page. Keep the ship and fleet on
// the same engine, with independent subscriptions and explicit room IDs.
class ShipNode extends MistNode {
  #listeners = new Set();

  constructor(id, config) {
    super(id, config);
    super.onEvent((...args) => {
      for (const handle of this.#listeners) handle(...args);
    });
  }

  onEvent(handle) {
    this.#listeners.add(handle);
    return () => this.#listeners.delete(handle);
  }

  onRawMessage(handle) {
    return this.onEvent((type, from, bytes, room) => {
      if (type === EVENT_RAW) handle(from, bytes, room);
    });
  }
}

export function subscribe(node, room, handle) {
  return node.onEvent((type, from, bytes, eventRoom) => {
    if (room === eventRoom) handle(type, from, bytes, eventRoom);
  });
}

export function createShipNode(id, sea, relay = DEFAULT_NOSTR_RELAY_URL, iceServers = []) {
  checkInvite(sea);
  const url = new URL(relay);
  if (!['ws:', 'wss:'].includes(url.protocol) || url.username || url.password || url.hash) {
    throw new TypeError('中継先にはWebSocket URLが必要です');
  }

  return new ShipNode(id, {
    maxConnectionCount: 16, hopCount: 1,
    signalingUrl: url.href,
    signaling: {
      mode: 'nostr',
      nostr: { relays: [url.href], inviteSalt: 'yoibi-sea-v2', inviteCode: sea },
    },
    iceServers: checkedIceServers(iceServers),
  });
}
