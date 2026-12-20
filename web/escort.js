// Each hidden page owns a MistLib runtime, a one-voyage signer and a different
// deck. Only the sea ticket, initial formation and night changes cross this port.
// Position updates, horns, songs and receipts must go through fleet.js.
export const ESCORTS = 3;
export function callEscorts({sea, seed, leader, at, failed}) {
  if (!['127.0.0.1','localhost'].includes(location.hostname) || location.protocol !== 'http:' || !location.port)
    throw Error('付属の埠頭で僚船を呼べます');
  const origin = 'http://' + (location.hostname === 'localhost' ? '127.0.0.1' : 'localhost') + ':' + location.port;
  const frames = [];
  let closed = false;
  function close() {
    if (closed) return;
    closed = true;
    for (const {frame, channel, timeout} of frames) {
      clearTimeout(timeout);
      channel.port1.postMessage('stop');
      channel.port1.close();
      channel.port2.close();
      frame.remove();
    }
  }
  function fail() {
    if (closed) return;
    close();
    failed();
  }
  const night = (item) => item.channel.port1.postMessage({action:'night',seed,at});
  for (let index=0; index<ESCORTS; index++) {
    const frame = document.createElement('iframe');
    frame.src = origin+'/companion.html';
    frame.hidden = true;
    frame.title = '僚船 '+(index+1);
    frame.referrerPolicy = 'no-referrer';
    frame.setAttribute('sandbox','allow-scripts allow-same-origin');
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
      frame.contentWindow.postMessage({action:'escort',index,sea,seed,leader,at},origin,[channel.port2]);
    };
    document.body.append(frame);
  }
  return { close, nextNight(newSeed, position) {
    seed = newSeed;
    at = position;
    for (const item of frames) if (item.ready) night(item);
  }};
}
