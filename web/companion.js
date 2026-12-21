import { launchCompanion } from './mist/companion.js';
import { bindHarbour, HARBOUR_URL } from './mist/harbour-socket.js';

// Accept a single bootstrap from the parent game, never an invitation in the URL.
const parentOrigin = import.meta.yoibiPages ? location.origin :
  'http://' + (location.hostname === 'localhost' ? '127.0.0.1' : 'localhost') + ':' + location.port;
let vessel, unbind, closed = false;
function close() {
  closed = true;
  vessel?.close();
  unbind?.();
}
addEventListener('pagehide', close);
async function start(e) {
  if (window === parent || e.source !== parent || e.origin !== parentOrigin ||
      e.data?.action !== 'escort' || e.ports.length !== (import.meta.yoibiPages ? 2 : 1)) return;
  if (import.meta.yoibiPages) {
    const root = new URL('./', import.meta.url).pathname;
    if (![root,root+'index.html'].includes(parent.location.pathname)) return;
  }
  removeEventListener('message', start);
  const [port] = e.ports;
  const { index, sea, seed, leader, at } = e.data;
  const fail = () => { close(); port.postMessage('failed'); };
  port.onmessage = ({ data }) => {
    if (data === 'stop') close();
    if (data?.action === 'night' && vessel && !closed) {
      try { vessel.nextNight(data.seed, data.at); } catch { fail(); }
    }
  };
  try {
    if (import.meta.yoibiPages) unbind=bindHarbour(e.ports[1], {companion:true});
    const relay = import.meta.yoibiPages ? HARBOUR_URL : 'ws://'+location.host+'/relay';
    vessel = await launchCompanion({index, sea, seed, leader, at, relay});
    if (closed) vessel.close();
    else port.postMessage('ready');
  } catch { fail(); }
}
addEventListener('message', start);
