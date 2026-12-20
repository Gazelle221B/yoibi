import { launchCompanion } from './mist/companion.js';

// Accept exactly one private channel from the local game on the other site.
// No invitation, DID, position or ship identifier appears in a request URL.
const parentOrigin = 'http://' + (location.hostname === 'localhost' ? '127.0.0.1' : 'localhost') + ':' + location.port;
let vessel, closed = false;
function close() {
  closed = true;
  vessel?.close();
}
addEventListener('pagehide', close);
async function start(e) {
  if (window === parent || e.source !== parent || e.origin !== parentOrigin ||
      e.data?.action !== 'escort' || e.ports.length !== 1) return;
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
    vessel = await launchCompanion({index, sea, seed, leader, at, relay:'ws://'+location.host+'/relay'});
    if (closed) vessel.close();
    else port.postMessage('ready');
  } catch { fail(); }
}
addEventListener('message', start);
