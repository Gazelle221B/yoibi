import { loopbackCandidate, loopbackSdp } from './loopback.mjs';

const percentile = (a, p) => a.length ? [...a].sort((x,y)=>x-y)[Math.ceil(a.length*p)-1] : null;
const endpoint = c => ({ loopback:c?.address==='127.0.0.1', hidden:!c?.address,
  type:c?.candidateType ?? null, port:Number.isInteger(c?.port)&&c.port>0?c.port:null });
async function identity(sdp) {
  const fields=(sdp??'').split(/\r?\n/).filter(s=>/^a=(fingerprint:|ice-ufrag:)/.test(s));
  if(!fields.some(s=>s.startsWith('a=fingerprint:'))||!fields.some(s=>s.startsWith('a=ice-ufrag:')))return null;
  const data=new TextEncoder().encode([...new Set(fields)].sort().join('\n'));
  return Array.from(new Uint8Array(await globalThis.crypto.subtle.digest('SHA-256',data)),n=>n.toString(16).padStart(2,'0')).join('');
}

// The wrapper only observes native ICE and confines accepted destinations.
// No candidate gathering waits, SDP injection or signaling state changes.
export function installIceAudit(onChannel=()=>{}) {
  const Native=globalThis.RTCPeerConnection;
  const records=[];
  const ingress={inlineCandidates:0,trickleCandidates:0,rejected:0,other:0};
  class Audited extends Native {
    constructor(options,...rest) {
      if(options?.iceServers?.length){ingress.other++;throw Error('ICE servers forbidden');}
      super(options,...rest);
      const record={pc:this, candidates:[],inlineCandidates:0,connectedAt:null};
      records.push(record);
      this.addEventListener('datachannel',e=>onChannel(e.channel));
      this.addEventListener('connectionstatechange',()=>{
        if(this.connectionState==='connected'&&record.connectedAt===null)record.connectedAt=Date.now();
      });
      this.auditRecord=record;
    }
    createDataChannel(...args){const c=super.createDataChannel(...args);onChannel(c);return c;}
    setRemoteDescription(description){
      if(!description?.sdp)return super.setRemoteDescription(description);
      const count={inlineCandidates:0};
      const sdp=loopbackSdp(description.sdp,count);
      ingress.inlineCandidates+=count.inlineCandidates;
      this.auditRecord.inlineCandidates+=count.inlineCandidates;
      for(const line of sdp.split(/\r?\n/).filter(x=>/^a=candidate:/i.test(x))){
        if(line.trim().split(/\s+/)[4]!=='127.0.0.1'){ingress.other++;return Promise.reject(Error('Non-loopback ICE'));}
      }
      return super.setRemoteDescription({...description,sdp});
    }
    addIceCandidate(c){
      const log={at:Date.now(),state:this.signalingState,result:'pending'};
      this.auditRecord.candidates.push(log);
      let input=c;
      if(c?.candidate){
        const candidate=loopbackCandidate(c.candidate);
        if(!candidate){ingress.rejected++;log.result='filtered';return Promise.resolve();}
        if(candidate.split(/\s+/)[4]!=='127.0.0.1'){ingress.other++;log.result='blocked';return Promise.reject(Error('Non-loopback ICE'));}
        ingress.trickleCandidates++;
        input={candidate,sdpMid:c.sdpMid,sdpMLineIndex:c.sdpMLineIndex,usernameFragment:c.usernameFragment};
      }
      try{return Promise.resolve(super.addIceCandidate(input)).then(v=>{log.result='ok';return v;},e=>{log.result=e?.name||'Error';throw e;});}
      catch(e){log.result=e?.name||'Error';throw e;}
    }
  }
  globalThis.RTCPeerConnection=Audited;
  return {
    async report(){
      const active=records.filter(r=>r.pc.connectionState==='connected');
      const connections=await Promise.all(active.map(async r=>{
        const started=Date.now();
        let local=endpoint(),remote=endpoint(),pair,stats,retries=0;
        for(;;){
          stats=await r.pc.getStats();pair=undefined;
          for(const t of stats.values())if(t.type==='transport'&&t.selectedCandidatePairId){pair=stats.get(t.selectedCandidatePairId);break;}
          local=endpoint(stats.get(pair?.localCandidateId));remote=endpoint(stats.get(pair?.remoteCandidateId));
          if((!local.hidden&&!local.loopback)||(!remote.hidden&&!remote.loopback)){r.pc.close();break;}
          if(r.pc.connectionState!=='connected')break;
          if(local.loopback&&remote.loopback)break;
          // A connected PC may have no selected pair yet. Retry all missing
          // observations, never an address known to be outside loopback.
          if(Date.now()-started>=5000)break;
          await new Promise(resolve=>setTimeout(resolve,Math.min(250,5000-(Date.now()-started))));retries++;
        }
        return {connected:r.pc.connectionState==='connected',local,remote,
          localKey:await identity(r.pc.currentLocalDescription?.sdp),remoteKey:await identity(r.pc.currentRemoteDescription?.sdp),
          retryMs:retries?Date.now()-started:0,retries,rttMs:Number.isFinite(pair?.currentRoundTripTime)?pair.currentRoundTripTime*1000:null,
          bytesSent:pair?.bytesSent??0,bytesReceived:pair?.bytesReceived??0};
      }));
      return {connections,ingress:{...ingress},ledger:records.map(r=>({inlineCandidates:r.inlineCandidates,connectedAt:r.connectedAt,candidates:r.candidates.map(c=>({...c}))}))};
    },
    close(){for(const {pc} of records)pc.close();if(globalThis.RTCPeerConnection===Audited)globalThis.RTCPeerConnection=Native;}
  };
}

// Keys are transient matching material. The returned summary contains no keys,
// addresses, ICE credentials, SDP, peer identities or candidate ledgers.
export function summarizeIce(reports) {
  const entries=reports.flatMap((r,page)=>r.connections.map(c=>({...c,page})));
  const unavailable={closed:0,local:0,remote:0,mirror:0,ports:0};
  const result={passed:false,unavailable,active:entries.length,direct:0,paired:0,missing:0,other:0,portMissing:0,
    inlineCandidates:0,trickleCandidates:0,filtered:0,candidateResults:{},retryP95Ms:null,retryMaxMs:null,rttP95Ms:null,bytesSent:0,bytesReceived:0};
  for(const r of reports){
    result.other+=r.ingress.other;
    result.inlineCandidates+=r.ingress.inlineCandidates;
    result.trickleCandidates+=r.ingress.trickleCandidates;
    result.filtered+=r.ingress.rejected;
    for(const row of r.ledger??[])for(const c of row.candidates??[]){
      // Only fixed/native error names may escape the in-memory ledger.
      const key=['ok','pending','filtered','blocked','OperationError','InvalidStateError','TypeError','SyntaxError','Error'].includes(c.result)?c.result:'Error';
      result.candidateResults[key]=(result.candidateResults[key]??0)+1;
    }
  }
  const hiddenPrflx=c=>c?.hidden&&c.type==='prflx';
  const valid=c=>c.connected&&c.local?.loopback&&(c.remote?.loopback||hiddenPrflx(c.remote));
  for(const c of entries){
    if((!c.local?.hidden&&!c.local?.loopback)||(!c.remote?.hidden&&!c.remote?.loopback)){result.other++;continue;}
    if(!valid(c)){
      result.missing++;
      if(!c.connected)unavailable.closed++;
      else if(!c.local?.loopback)unavailable.local++;
      else unavailable.remote++;
      continue;
    }
    result.bytesSent+=c.bytesSent??0;result.bytesReceived+=c.bytesReceived??0;
    if(c.remote.loopback){result.direct++;continue;}
    const peers=entries.filter(p=>p!==c&&p.page!==c.page&&valid(p)&&c.localKey&&c.remoteKey&&p.localKey===c.remoteKey&&p.remoteKey===c.localKey);
    if(peers.length!==1){result.missing++;unavailable.mirror++;continue;}
    const p=peers[0];
    const reverse=entries.filter(q=>q!==p&&q.page!==p.page&&valid(q)&&p.localKey&&p.remoteKey&&q.localKey===p.remoteKey&&q.remoteKey===p.localKey);
    if(reverse.length!==1||reverse[0]!==c){result.missing++;unavailable.mirror++;continue;}
    if(c.local.port!==null&&p.remote.port!==null&&c.local.port!==p.remote.port||c.remote.port!==null&&p.local.port!==null&&c.remote.port!==p.local.port){result.missing++;unavailable.ports++;continue;}
    if([c.local.port,c.remote.port,p.local.port,p.remote.port].some(x=>x===null))result.portMissing++;
    result.paired++;
  }
  const retry=entries.map(c=>c.retryMs).filter(n=>Number.isFinite(n)&&n>0);
  result.retryP95Ms=percentile(retry,.95);result.retryMaxMs=percentile(retry,1);
  result.rttP95Ms=percentile(entries.map(c=>c.rttMs).filter(Number.isFinite),.95);
  result.passed=result.active>0&&result.other===0&&result.missing===0&&result.direct+result.paired===result.active;
  return result;
}
