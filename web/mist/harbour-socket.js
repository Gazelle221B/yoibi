// Inject this binding only into the Pages bundle. Native WebSocket stays intact.
export const HARBOUR_URL = 'ws://harbour.invalid/yoibi';
// Keep this module free of side effects in the downloadable edition.
const NativeSocket = import.meta.yoibiPages === false ? undefined : globalThis.WebSocket;
const encoder = /* @__PURE__ */ new TextEncoder();
let active;
let companionRealm = false;

export function bindHarbour(port, { companion = false } = {}) {
  if (!port || typeof port.postMessage !== 'function' || typeof port.close !== 'function') {
    throw new TypeError('A private signalling MessagePort is required');
  }
  active?.dispose();
  const binding = { port, sockets:new Set(), closed:false, dispose };
  active = binding;
  companionRealm ||= companion;
  port.start();
  function dispose() {
    if (binding.closed) return;
    binding.closed = true;
    for (const socket of [...binding.sockets]) socket.close();
    port.close();
    if (active === binding) active = undefined;
  }
  return dispose;
}

function closeEvent(code, reason, wasClean) {
  const event = new Event('close');
  Object.defineProperties(event, {
    code:{value:code}, reason:{value:reason}, wasClean:{value:wasClean},
  });
  return event;
}

export class WebSocket extends EventTarget {
  static CONNECTING = 0;
  static OPEN = 1;
  static CLOSING = 2;
  static CLOSED = 3;
  CONNECTING = 0;
  OPEN = 1;
  CLOSING = 2;
  CLOSED = 3;
  onopen = null;
  onmessage = null;
  onerror = null;
  onclose = null;
  binaryType = 'blob';
  bufferedAmount = 0;
  extensions = '';
  protocol = '';
  #state = 0;
  #port;
  #binding;
  #timer;
  #messages = 0;
  #bytes = 0;
  #since = Date.now();
  get readyState() { return this.#state; }

  constructor(raw, protocols) {
    super();
    const url = new URL(String(raw), globalThis.location?.href);
    if (url.href !== HARBOUR_URL) {
      if (url.hostname === 'harbour.invalid' || companionRealm) {
        throw new TypeError('This vessel only uses its private harbour');
      }
      if (!NativeSocket) throw new TypeError('WebSocket is unavailable');
      return protocols === undefined ? new NativeSocket(raw) : new NativeSocket(raw, protocols);
    }
    if (protocols !== undefined && protocols !== '' && !(Array.isArray(protocols) && !protocols.length)) {
      throw new TypeError('Harbour signalling has no subprotocol');
    }
    const binding = active;
    if (!binding || binding.closed || binding.sockets.size >= 128) {
      throw new TypeError('The private harbour is unavailable');
    }
    Object.defineProperty(this, 'url', {value:HARBOUR_URL, enumerable:true});
    this.#binding = binding;
    const channel = new MessageChannel();
    this.#port = channel.port1;
    binding.sockets.add(this);
    this.#port.onmessage = ({data}) => {
      if (this.#state >= 2) return;
      if (data?.op === 'open' && this.#state === 0) {
        clearTimeout(this.#timer);
        this.#state = 1;
        this.#emit(new Event('open'));
      } else if (typeof data === 'string' && this.#state === 1) {
        if (encoder.encode(data).byteLength > 65536) return this.#fail(1009);
        this.#emit(new MessageEvent('message', {data, origin:'ws://harbour.invalid'}));
      } else if (data?.op === 'close' && Number.isInteger(data.code)) {
        this.#finish(data.code, '', data.code === 1000);
      } else {
        this.#fail(1008);
      }
    };
    this.#port.onmessageerror = () => this.#fail(1007);
    this.#timer = setTimeout(() => this.#fail(1006), 15000);
    this.#timer.unref?.();
    try { binding.port.postMessage({op:'connect'}, [channel.port2]); }
    catch { channel.port2.close(); this.#fail(1006); }
  }

  #emit(event) {
    this.dispatchEvent(event);
    const callback = this['on' + event.type];
    if (typeof callback === 'function') callback.call(this, event);
  }
  #finish(code, reason, clean) {
    if (this.#state >= 2) return;
    this.#state = 2;
    clearTimeout(this.#timer);
    this.#binding.sockets.delete(this);
    this.#port.close();
    queueMicrotask(() => {
      this.#state = 3;
      this.#emit(closeEvent(code, reason, clean));
    });
  }
  #fail(code) {
    if (this.#state >= 2) return;
    try { this.#port.postMessage({op:'close', code}); } catch { /* Closed port. */ }
    queueMicrotask(() => this.#emit(new Event('error')));
    this.#finish(code, '', false);
  }
  send(data) {
    if (this.#state === 0) throw new DOMException('Socket is connecting', 'InvalidStateError');
    if (this.#state !== 1) return;
    if (typeof data !== 'string') return this.#fail(1003);
    const bytes = encoder.encode(data).byteLength;
    if (Date.now() - this.#since >= 1000) {
      this.#messages = this.#bytes = 0;
      this.#since = Date.now();
    }
    this.#bytes += bytes;
    if (bytes > 65536 || ++this.#messages > 512 || this.#bytes > 1048576) return this.#fail(1009);
    try { this.#port.postMessage(data); } catch { this.#fail(1006); }
  }
  close(code = 1000, reason = '') {
    if (code !== 1000 && (!Number.isInteger(code) || code < 3000 || code > 4999)) {
      throw new DOMException('Invalid close code', 'InvalidAccessError');
    }
    reason = String(reason);
    if (encoder.encode(reason).byteLength > 123) throw new DOMException('Close reason too long', 'SyntaxError');
    if (this.#state >= 2) return;
    try { this.#port.postMessage({op:'close', code}); } catch { /* Closed port. */ }
    this.#finish(code, reason, true);
  }
}
