import { createShipNode, subscribe } from './crew-node.js';
import {
  DELIVERY_RELIABLE, DELIVERY_UNRELIABLE_ORDERED,
  EVENT_RAW, EVENT_PEER_CONNECTED, EVENT_PEER_DISCONNECTED, EVENT_ALL_CONNECTIONS_LOST,
  EVENT_ROOM_LEFT, EVENT_ROOM_JOIN_FAILED,
} from '@tik-choco/mistlib-web';
import { CONTROL, Roll, frame, shipRoom, signedControl, validDid } from './crew-protocol.js';

export async function embark({
  role, code, sea = code, captainDid, relay, book, iceServers = [],
  onPacket = () => {}, onCrew = () => {}, onStatus = () => {},
}) {
  if (role !== 'captain' && role !== 'guest') throw new TypeError('乗船役が不正です');
  if (!validDid(book?.did) || book.signer?.did !== book.did || typeof book.signer.sign !== 'function') {
    throw new TypeError('航海日誌の署名鍵が必要です');
  }
  if (captainDid !== undefined && !validDid(captainDid)) throw new TypeError('船長のDIDが不正です');
  const room = await shipRoom(code);
  const id = crypto.randomUUID();
  const node = createShipNode(id, sea, relay, iceServers);
  const identity = { role, code, room, id, signer: book.signer };
  const roll = new Roll({ role, code, room, id, did: book.did, captainDid });
  const counts = { sent: 0, received: 0, sentBytes: 0, receivedBytes: 0 };
  let closed = false;
  let ready = false;
  let timer;
  let timestamp = 0;
  let announced;
  let lastStatus;
  const snapshot = () => roll.crew.map(m => ({ ...m }));

  function report(error) {
    const message = String(error?.message ?? error);
    if (!closed && message !== lastStatus) onStatus(message);
    lastStatus = message;
  }

  async function control(action, to) {
    timestamp = Math.max(Date.now(), timestamp + 1);
    const crew = action === 'roster' ? roll.crew : undefined;
    const packet = await signedControl(identity, action, to, timestamp, crew);
    if (closed || (crew && crew !== roll.crew)) return;
    node.sendMessage(to, packet, DELIVERY_RELIABLE, room);
  }

  function publish() {
    if (closed || announced === roll.crew) return;
    announced = roll.crew;
    if (roll.captain) {
      for (const peer of roll.targets()) control('roster', peer).catch(report);
    }
    onCrew(snapshot());
  }

  async function receive(from, bytes) {
    if (bytes[0] === CONTROL) {
      const action = await roll.accept(from, bytes);
      if (closed) return;
      if (action === 'join' || action === 'roster') return control(action, from);
      if (action === 'full' || action === 'duplicate') {
        if (roll.captain) return control(action, from);
        report(action === 'full' ? 'この船は満員です' : '同じDIDが乗船中です');
      }
      if (action === 'mismatch') report('招待の船長DIDと一致しません');
      if (action === 'confirmed') lastStatus = undefined;
      publish();
    } else if (bytes[0] >= 1 && bytes[0] <= 127 && roll.active.has(from)) {
      counts.received++;
      counts.receivedBytes += bytes.length - 1;
      // Copy to offset zero for the game's binary reader.
      onPacket(from, bytes[0], bytes.slice(1));
    }
  }

  function heartbeat() {
    if (closed || !ready) return;
    roll.expire(Date.now());
    publish();
    node.updatePosition(0, 0, 0, room);
    // Broadcast only a signed discovery beacon. All other traffic is unicast.
    if (roll.captain) control('beacon', '').catch(report);
  }

  const unsubscribe = subscribe(node, room, (type, from, payload) => {
    if (closed || !ready) return;
    if (type === EVENT_RAW) {
      const bytes = payload instanceof Uint8Array ? payload : new Uint8Array(payload);
      receive(from, bytes).catch(report);
    } else if (type === EVENT_PEER_CONNECTED && roll.captain) {
      control('beacon', '').catch(report);
    } else if (type === EVENT_PEER_DISCONNECTED) {
      if (roll.drop(from)) publish();
    } else if ([EVENT_ALL_CONNECTIONS_LOST, EVENT_ROOM_LEFT, EVENT_ROOM_JOIN_FAILED].includes(type)) {
      roll.pending.clear();
      for (const peer of roll.targets()) roll.drop(peer);
      publish();
      report('船の通信が途切れました');
    }
  });

  function send(kind, bytes, reliable, to) {
    if (closed) return;
    if (!Number.isInteger(kind) || kind < 1 || kind > 127 || !(bytes instanceof Uint8Array)) {
      throw new TypeError('ゲーム通信には種類1〜127とUint8Arrayが必要です');
    }
    if (bytes.length > 65535) throw new RangeError('ゲーム通信の上限は65535バイトです');
    const targets = roll.targets(to);
    if (!targets.length) return;
    const packet = frame(kind, bytes);
    for (const peer of targets) {
      try {
        node.sendMessage(peer, packet, reliable ? DELIVERY_RELIABLE : DELIVERY_UNRELIABLE_ORDERED, room);
        counts.sent++;
        counts.sentBytes += bytes.length;
      } catch (error) {
        report(error);
      }
    }
  }

  function close() {
    if (closed) return;
    closed = true;
    clearInterval(timer);
    unsubscribe();
    roll.pending.clear();
    roll.active.clear();
    roll.crew = [];
    // The link owns this page's node. Release it so a subsequent embark
    // can use a fresh transport identity, even after a failed join.
    node.leaveAllRooms();
    if (ready) onCrew([]);
  }

  await node.init();
  try {
    await node.joinRoomAsync(room);
    ready = true;
    heartbeat();
    timer = setInterval(() => {
      try { heartbeat(); } catch (error) { report(error); }
    }, 2000);
  } catch (error) {
    close();
    throw error;
  }
  return {
    id, room, node, send, close,
    get crew() { return snapshot(); },
    stats: () => ({ ...counts, peers: roll.active.size, engine: closed ? {} : node.getStats() }),
    subscribeRoom: (roomId, handle) => subscribe(node, roomId, handle),
  };
}
