// Exercise the local launch button with ordinary browser ICE. Only counts,
// types and state names leave a document. No candidate is rewritten here.
import { fixture } from '../../tools/browser-fixture.mjs';
function instrument() {
  const log = { elapsed:0, tick:0, created:0, local:{}, remote:{}, transitions:{}, errors:{} };
  const start=performance.now();
  const count=(object,key)=>{object[key]=(object[key]||0)+1;};
  const address=raw=>{
    const host=raw.trim().split(/\s+/)[4];
    return host?.endsWith('.local') ? 'mdns' : host==='127.0.0.1' ? 'loopback' :
      host?.includes(':')?'v6':host?'v4':'none';
  };
  const pcSet=new Set();
  setInterval(()=>log.tick++,100);
  window.RTCPeerConnection = class extends RTCPeerConnection {
    constructor(...args){
      super(...args);
      pcSet.add(this);log.created++;
      this.addEventListener('iceconnectionstatechange',()=>count(log.transitions,this.iceConnectionState));
      this.addEventListener('icecandidate',e=>{if(e.candidate)count(log.local,address(e.candidate.candidate));});
      this.addEventListener('icecandidateerror',e=>count(log.errors,e.errorCode));
    }
    addIceCandidate(c){
      if(c?.candidate)count(log.remote,address(c.candidate));
      return super.addIceCandidate(c).catch(e=>{count(log.errors,e.name);throw e;});
    }
  };
  window.networkProof=()=>{
    const state={};
    for(const p of pcSet)count(state,p.connectionState);
    return {...log,state,elapsed:Math.round(performance.now()-start)};
  };
}
const lab=await fixture();
try {
  const player=await lab.player('rtc',{w:1280,h:720,instrument});
  const {page,press,state}=player;
  await press('KeyN');
  await page.locator('#escort').click();
  const start=performance.now();
  for(const elapsed of [5000,12000,20000,32000]){
    await page.waitForTimeout(Math.max(0,elapsed-(performance.now()-start)));
    const info=(await state()).network;
    const reports=await Promise.all(page.frames().map(f=>f.evaluate(()=>window.networkProof())));
    console.log(JSON.stringify({elapsed,selected:info.selected,verified:info.verifiedShips,visible:info.neighbors,reports}));
    if(info.neighbors===3)break;
  }
  if((await state()).network.neighbors!==3 || lab.errors.length)process.exitCode=1;
} finally {await lab.close();}
