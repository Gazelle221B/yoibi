// Each hidden page owns a MistLib runtime, a one-voyage signer and a different
// deck. The control port only carries setup and night changes. On Pages, a
// separate port routes ephemeral signaling to the same in-tab relay.
// Positions, horns, songs and receipts must go through fleet.js and WebRTC.
export const ESCORTS = 3;
export function callEscorts({sea, seed, leader, at, failed, harbour}) {
  if (import.meta.yoibiPages && !harbour) throw Error('僚船の中継が準備できません');
  if (!import.meta.yoibiPages && (!['127.0.0.1','localhost'].includes(location.hostname) || location.protocol !== 'http:' || !location.port))
    throw Error('付属の埠頭で僚船を呼べます');
  const url = import.meta.yoibiPages ? new URL('./companion.html',import.meta.url) :
    new URL('http://' + (location.hostname === 'localhost' ? '127.0.0.1' : 'localhost') + ':' + location.port + '/companion.html');
  const frames = [];
  let closed = false;
  const policyBlocked = event => {
    if (event.disposition === 'enforce' && event.effectiveDirective === 'frame-src' &&
        event.blockedURI === url.href) fail('policy');
  };
  if (import.meta.yoibiPages) document.addEventListener('securitypolicyviolation', policyBlocked);
  function close() {
    if (closed) return;
    closed = true;
    if (import.meta.yoibiPages) document.removeEventListener('securitypolicyviolation', policyBlocked);
    for (const {frame, channel, timeout} of frames) {
      clearTimeout(timeout);
      channel.port1.postMessage('stop');
      channel.port1.close();
      channel.port2.close();
      frame.remove();
    }
  }
  function fail(reason) {
    if (closed) return;
    close();
    failed(reason);
  }
  const night = (item) => item.channel.port1.postMessage({action:'night',seed,at});
  for (let index=0; index<ESCORTS; index++) {
    const frame = document.createElement('iframe');
    frame.src = url.href;
    frame.hidden = true;
    frame.title = '僚船 '+(index+1);
    frame.referrerPolicy = 'no-referrer';
    // A same-origin sandbox with both permissions would provide no isolation.
    // The static edition uses its own restrictive frame CSP and a ledger-free bundle.
    if (!import.meta.yoibiPages) frame.setAttribute('sandbox','allow-scripts allow-same-origin');
    const channel = new MessageChannel();
    const item = {frame,channel,ready:false,timeout:setTimeout(fail,30000)};
    frames.push(item);
    frame.onerror = fail;
    frame.onload = () => {
      if (closed) return;
      frame.onload = null;
      const initial = seed;
      channel.port1.onmessage = e => {
        if (closed) return;
        if (e.data === 'failed') return fail();
        if (e.data !== 'ready') return;
        clearTimeout(item.timeout);
        item.ready = true;
        if (seed !== initial) night(item);
      };
      try {
        const ports = [channel.port2];
        if (import.meta.yoibiPages) ports.push(harbour.openPort());
        frame.contentWindow.postMessage({action:'escort',index,sea,seed,leader,at},url.origin,ports);
      } catch { fail(); }
    };
    document.body.append(frame);
  }
  return { close, nextNight(newSeed, position) {
    seed = newSeed;
    at = position;
    for (const item of frames) if (item.ready) night(item);
  }};
}
