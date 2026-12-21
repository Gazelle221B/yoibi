import { createRelayCore } from '../../tools/relay-core.mjs';

// Private, per-voyage signaling. Each engine receives one controller capability.
// Gameplay and signed receipts continue over MistLib's WebRTC data channels.
export function createHarbourRelay() {
  const controllers = new Map(), sockets = new Set();
  const encoder = new TextEncoder();
  let closed = false;
  function end(socket, code = 1000) {
    if (!sockets.delete(socket)) return;
    core.remove(socket);
    socket.owner.delete(socket);
    socket.port.postMessage({op:'close', code});
    socket.port.close();
  }
  function allowance(bucket, bytes, count = false) {
    const now = Date.now();
    if (now - bucket.start >= 1000) {
      bucket.start = now; bucket.bytes = bucket.messages = 0;
    }
    bucket.bytes += bytes;
    if (count) bucket.messages++;
    return bucket.bytes <= 2 ** 20 && bucket.messages <= 512;
  }
  const core = createRelayCore({
    force: (socket, code) => end(socket, code || 1008),
    send(socket, message) {
      if (!sockets.has(socket)) return false;
      const text = JSON.stringify(message);
      if (!allowance(socket.output, encoder.encode(text).length)) {
        end(socket, 1008); return false;
      }
      socket.port.postMessage(text);
      return true;
    },
  });
  const bucket = () => ({start:Date.now(), bytes:0, messages:0});
  function detach(controller) {
    const owned = controllers.get(controller);
    if (!owned) return;
    controllers.delete(controller);
    for (const socket of [...owned]) end(socket);
    controller.close();
  }
  function openPort() {
    if (closed) throw Error('Harbour relay is closed');
    if (controllers.size >= 16) throw Error('Harbour engine limit reached');
    const channel = new MessageChannel(), controller = channel.port1;
    const owned = new Set();
    controllers.set(controller, owned);
    controller.addEventListener('close', () => detach(controller));
    controller.onmessageerror = () => detach(controller);
    controller.onmessage = event => {
      if (event.data?.op === 'close') return detach(controller);
      if (event.data?.op !== 'connect' || event.ports.length !== 1) {
        for (const port of event.ports) port.close();
        return detach(controller);
      }
      const [port] = event.ports;
      if (sockets.size >= 128 || owned.size >= 16) {
        port.postMessage({op:'close', code:1008});port.close();return;
      }
      const socket = {port, owner:owned, input:bucket(), output:bucket()};
      owned.add(socket);sockets.add(socket);core.add(socket);
      port.addEventListener('close', () => end(socket));
      port.onmessageerror = () => end(socket, 1007);
      port.onmessage = ({data}) => {
        if (!sockets.has(socket)) return;
        if (data?.op === 'close') return end(socket);
        if (typeof data !== 'string' || data.length > 65536) return end(socket, 1009);
        const bytes = encoder.encode(data).length;
        if (bytes > 65536) return end(socket, 1009);
        if (!allowance(socket.input, bytes, true)) return end(socket, 1008);
        core.receive(socket, data);
      };
      port.postMessage({op:'open'});
    };
    return channel.port2;
  }
  return {openPort, close() {
    if (closed) return;
    closed = true;
    for (const controller of [...controllers.keys()]) detach(controller);
    core.clear();
  }};
}
