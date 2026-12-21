import { didKeyFromEd25519PublicKey, didSignerFromCryptoKey } from '@tik-choco/mistseed/identity/core';
import { embark } from './crew.js';
import { HARBOUR_URL } from './harbour-socket.js';
import { joinFleet } from './fleet.js';
import { position, u32, validTide } from './fleet-protocol.js';

const ticket = () => btoa(String.fromCharCode(...crypto.getRandomValues(new Uint8Array(24))))
  .replaceAll('+', '-').replaceAll('/', '_');

function localRelay(raw) {
  if (import.meta.yoibiPages) {
    if (raw !== HARBOUR_URL) throw new TypeError('僚船にはこのページの中継が必要です');
    return HARBOUR_URL;
  }
  const url = new URL(raw);
  if (url.protocol !== 'ws:' || !['127.0.0.1', 'localhost'].includes(url.hostname) ||
      !url.port || url.pathname !== '/relay' || url.search || url.hash || url.username || url.password) {
    throw new TypeError('僚船にはこのPCの中継が必要です');
  }
  return url.href;
}

// Call once per isolated page. The SDK callback belongs to that page's engine.
// Keys exist only for this vessel's lifetime and never enter browser storage.
export async function openVessel({ sea, seed, relay, onStatus, onSignal, onCallDrop }) {
  relay = localRelay(relay);
  if (!u32(seed)) throw new TypeError('海図番号が不正です');
  const pair = await crypto.subtle.generateKey('Ed25519', false, ['sign', 'verify']);
  const raw = new Uint8Array(await crypto.subtle.exportKey('raw', pair.publicKey));
  const did = didKeyFromEd25519PublicKey(raw);
  const book = { did, signer: didSignerFromCryptoKey(did, pair.privateKey) };
  const link = await embark({ role: 'captain', code: ticket(), sea, relay, book, iceServers: [], onStatus });
  let fleet;
  let closed = false;
  const close = () => {
    if (closed) return;
    closed = true;
    fleet?.close();
    link.close();
  };
  try {
    fleet = await joinFleet({ link, sea, book, seed, onStatus, onSignal, onCallDrop });
    return { link, fleet, close };
  } catch (error) {
    close();
    throw error;
  }
}

// Place the nearest escort within singing distance. Near the world's rim the
// formation faces inward, preserving distinct positions without clipping it.
const distances = [135,185,220];
const bearings = [-.46,.47,Math.PI];
const distance = (a,b) => Math.hypot(a.x-b.x,a.z-b.z);
function course(p, bearing, metres) {
  return { x:p.x + Math.sin(bearing)*metres, z:p.z - Math.cos(bearing)*metres };
}
function clear(p, shoals, margin) {
  return Math.hypot(p.x,p.z)<=1078 && shoals.every(i=>distance(p,i)>i.radius+margin);
}
export function formationTarget(leader, index, shoals = []) {
  if (!Number.isInteger(index) || index < 0 || index > 2 || !position(leader) ||
      !Number.isFinite(leader.yaw)) throw new TypeError('僚船の位置が不正です');
  const rim = distances.some((d,i)=>!clear(course(leader,leader.yaw+bearings[i],d),[],0));
  const bearing = rim ? Math.atan2(-leader.x,leader.z) + [-.7,0,.7][index] : leader.yaw+bearings[index];
  // Sweep either side of the intended station but keep the same ring.
  for (const radius of [distances[index],120,245]) {
    for(let slot=0;slot<64;slot++){
      const angle = bearing + (slot%2?1:-1)*Math.ceil(slot/2)*Math.PI/32;
      const candidate = course(leader,angle,radius);
      if(clear(candidate,shoals,22))return candidate;
    }
  }
  throw Error('安全に並走できる海域がありません');
}

export function followStep(state, leader, index, seconds, shoals = []) {
  const target = formationTarget(leader,index,shoals);
  const dx = target.x-state.x, dz = target.z-state.z, length = Math.hypot(dx,dz);
  const dt = Math.max(0,Math.min(.5,seconds));
  const ux = dx/(length||1), uz = dz/(length||1);
  let yaw = length>.01 ? Math.atan2(ux,-uz) : state.yaw, nearest = length;
  // Match the pilot's near-side tangent. A maximum 5 m substep keeps the
  // ship outside the collision proxy, even on a stalled browser timer.
  for (const i of shoals) {
    const x=i.x-state.x,z=i.z-state.z;
    const ahead=x*ux+z*uz, cross=ux*z-uz*x, radius=i.radius+16;
    if (ahead>0 && ahead<nearest && Math.abs(cross)<radius) {
      nearest=ahead;
      yaw=Math.atan2(x,-z)-(cross<0?-1:1)*(Math.asin(Math.min(1,radius/Math.hypot(x,z)))+.1);
    }
  }
  // The wire accepts 64 m/s. Interpolate short approaches so that a ship
  // does not jump to each 4 Hz sample, then stop until the next datagram.
  const step = Math.min(length,Math.min(42,Math.max(leader.speed||0,length*2.7))*dt);
  let p=state;
  const steps=Math.ceil(step/5);
  for(let i=0;i<steps;i++) {
    const q=course(p,yaw,step/steps);
    if(!clear(q,shoals,11))break;
    p=q;
  }
  const travelled = distance(state,p);
  return { ...state, x:p.x,z:p.z, yaw:travelled>.01?yaw:state.yaw, speed:dt?travelled/dt:0,
    tide: validTide(leader.tide) ? leader.tide : state.tide,
    song:leader.song, second:leader.second };
}

export async function launchCompanion({ index, sea, seed, relay, leader, at, onStatus = () => {} }) {
  if (typeof leader !== 'string' || !leader) throw new TypeError('先導船が必要です');
  let shoals = at.shoals ?? [];
  const initial = formationTarget(at, index, shoals);
  if (!validTide(at.tide)) throw new TypeError('航海番号が不正です');
  let state = { ...initial, yaw: at.yaw, speed: 0, hp: 100, cargo: 0,
    dim: false, score: 0, voyages: 0, tide: at.tide, seed };
  let closed = false, vessel, timer, last = performance.now();
  let lastSignal = -Infinity, nextCall = Infinity, response;
  const respond = other => {
    if (closed || other.id !== leader || !vessel) return;
    // An earlier call might have arrived before the captain had a position
    // for us. Always answer a new verified call, even if only our end is lit.
    const now = Date.now();
    response = { kind:other.kind, due:Math.max(lastSignal+350,now+170+index*330) };
  };
  vessel = await openVessel({ sea, seed, relay, onStatus, onSignal: respond });
  function tick() {
    if (closed) return;
    const now = performance.now(), dt = (now - last) / 1000;
    last = now;
    const ship = vessel.fleet.ships().find(s => s.id === leader);
    if (ship) state = followStep(state, ship, index, dt, shoals);
    else state = { ...state, speed: 0, song: undefined, second: undefined };
    vessel.fleet.update(state);
    if (!ship) { nextCall=Infinity; response=undefined; return; }
    const clock=Date.now();
    if (!Number.isFinite(nextCall)) nextCall=clock+1300+index*1500;
    if (response ? clock>=response.due : !ship.linked && clock>=nextCall) {
      vessel.fleet.signal(response?.kind??1);
      response=undefined;
      lastSignal=clock;
      nextCall=clock+12000;
    }
  }
  try { tick(); timer = setInterval(() => { try { tick(); } catch (e) { onStatus(String(e.message)); } }, 100); }
  catch (error) { vessel.close(); throw error; }
  return {
    id: vessel.link.id,
    close() { if (closed) return; closed = true; clearInterval(timer); vessel.close(); },
    nextNight(newSeed, at) {
      const next = formationTarget(at, index, at.shoals);
      if (!validTide(at.tide)) throw new TypeError('航海番号が不正です');
      if (closed || !vessel.fleet.nextNight(newSeed)) return false;
      // A chart transition relocates every ship before any new-night sample.
      shoals = at.shoals ?? [];
      state = { ...state, ...next, yaw: at.yaw, speed: 0,
        song: undefined, second: undefined, seed: newSeed, tide: at.tide };
      last = performance.now(); nextCall = Infinity; response=undefined;
      lastSignal = -Infinity;
      tick();
      return true;
    },
    stats() {
      const ship = vessel.fleet.ships().find(s => s.id === leader);
      return { ...vessel.fleet.stats(), closed, leaderSeen: !!ship, linked: !!ship?.linked,
        distance: ship ? Math.hypot(state.x - ship.x, state.z - ship.z) : null };
    },
  };
}
