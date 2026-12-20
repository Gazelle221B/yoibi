// Observe production ships() at roughly 100 ms intervals. Expectations come
// only from the send ledgers, never from discovered or received peers.
const RANGE = 480, LIMIT = 12;
const pct = (n,d) => d ? +(100*n/d).toFixed(3) : null;
function p95(values) {
  const sorted=values.toSorted((a,b)=>a-b);
  const value=sorted[Math.ceil(sorted.length*.95)-1];
  return Number.isFinite(value)?value:null;
}
function latest(ledger,time) {
  let lo=0,hi=ledger.length;
  while(lo<hi){const m=(lo+hi)>>>1;if(ledger[m][0]<=time)lo=m+1;else hi=m;}
  return ledger[lo-1];
}
function result() {return {expected:0,delivered:0,ages:[]};}
function finish({expected,delivered,ages}) {
  return {expected,delivered,recallPct:pct(delivered,expected),ageP95Ms:p95(ages)};
}

export function summarizeVoyage(rows,start,end) {
  if(!Array.isArray(rows)||!Number.isFinite(start)||!Number.isFinite(end)||end<=start)
    throw new TypeError('Invalid observation interval');
  const durationMs=end-start;
  const ids=new Map();
  const ledgers=rows.map((r,i)=>{
    if(typeof r.id!=='string'||!r.id||ids.has(r.id))throw new TypeError('Invalid vessel identities');
    ids.set(r.id,i);
    const ledger=(r.sent??[]).filter(v=>Array.isArray(v)&&v.length>=3&&
      v.slice(0,3).every(Number.isFinite)).toSorted((a,b)=>a[0]-b[0]);
    return ledger;
  });
  // Build a row only for the observer and its potential senders. Avoid
  // computing a full fleet-by-fleet matrix for every single observation.
  function neighbors(time) {
    const positions=ledgers.map(l=>latest(l,time)), cache=[];
    return i=>{
      if(cache[i])return cache[i];
      const p=positions[i];
      if(!p)return [];
      return cache[i]=positions.flatMap((q,j)=>{
        if(i===j||!q)return [];
        const distance=Math.hypot(p[1]-q[1],p[2]-q[2]);
        return distance<=RANGE?[{j,distance}]:[];
      }).sort((a,b)=>a.distance-b.distance||rows[a.j].id.localeCompare(rows[b.j].id)).map(v=>v.j);
    };
  }
  const mutual=result(),oneWay=result(),all=result();
  const paths={pending:0,disconnected:0,outside:0,rank:0,lease:0,expiredHello:0,position:0,rejected:0,unknown:0};
  let expectedDirect=0;
  // For direct authenticated contacts without a fresh position, distinguish
  // whether the sender had also selected and authenticated the observer.
  const reverse={unobserved:0,notSelected:0,unverified:0,verified:0};
  const snapshots=rows.map(row=>(row.samples??[]).filter(s=>Number.isFinite(s[0])).toSorted((a,b)=>a[0]-b[0]));
  const absent={notSelected:0,unverified:0,noPosition:0,unclassified:0};
  let activeNodes=0,sampleCount=0,minSamples=Infinity,missingSampleNodes=0,invalid=0;
  const hellos=[];
  for(const [i,row]of rows.entries()){
    let received=0,count=0;
    if(Number.isFinite(row.firstSeenMs)&&row.firstSeenMs>=0)hellos.push(row.firstSeenMs);
    for(const [time,peers,contacts,trace] of row.samples??[]){
      if(!Number.isFinite(time)||time<start||time>=end)continue;
      count++;sampleCount++;
      const near=neighbors(time),own=near(i).slice(0,LIMIT);
      const known=new Map();
      const selected=contacts && new Map(contacts);
      for(const [id,age]of peers??[]){
        const index=ids.get(id);
        if(index===undefined||index===i||!Number.isFinite(age)||age<0){invalid++;continue;}
        // Duplicate observations cannot improve recall or state age.
        if(known.has(index)){invalid++;continue;}
        known.set(index,age);
      }
      for(const j of near(i)){
        const sender=near(j).slice(0,LIMIT);
        const expectedSender=sender.includes(i),expectedMutual=expectedSender&&own.includes(j);
        const age=known.get(j)??Infinity;
        for(const [bucket,wanted]of [[all,true],[oneWay,expectedSender],[mutual,expectedMutual]]){
          if(!wanted)continue;
          bucket.expected++;
          if(known.has(j))bucket.delivered++;
          bucket.ages.push(age);
        }
        if(expectedMutual){
          const key=rows[j].id;
          const direct=trace?.links.includes(key);
          if(direct)expectedDirect++;
          if(!known.has(j)){
            if(!trace||!selected)paths.unknown++;
            else if(!direct){
              if(trace.previous.includes(key))paths.disconnected++;
              else paths.pending++;
            }else if(!selected.has(key)){
              if(trace.nearby.includes(key))paths.rank++;
              else paths.outside++;
            }else if(!selected.get(key)){
              if(trace.late.includes(key))paths.expiredHello++;
              else paths.lease++;
            }else if(trace.raw.includes(key))paths.rejected++;
            else {
              paths.position++;
              const sample=latest(snapshots[j],time);
              if(!sample?.[2]||time-sample[0]>200)reverse.unobserved++;
              else {
                const contact=sample[2].find(([id])=>id===row.id);
                if(!contact)reverse.notSelected++;
                else if(!contact[1])reverse.unverified++;
                else reverse.verified++;
              }
            }
          }
          if(known.has(j))received++;
          else if(!selected) absent.unclassified++;
          else if(!selected.has(rows[j].id)) absent.notSelected++;
          else if(!selected.get(rows[j].id)) absent.unverified++;
          else absent.noPosition++;
        }
      }
    }
    minSamples=Math.min(minSamples,count);
    if(!count)missingSampleNodes++;
    if(count&&received)activeNodes++;
  }
  const buckets=()=>({unobserved:0,outside:0,unverified:0,noPosition:0,ready:0});
  const missedHorns={sender:buckets(),receiver:buckets()};
  const missingCalls={unobserved:0,notSubmitted:0,noRawDirect:0,noRawIndirect:0,late:0,unconfirmed:0};
  const refused={absent:0,replaced:0,laterLease:0,verification:0,expired:0,replay:0,rank:0,
    identity:0,position:0,overflow:0,unknown:0};
  let maxCallAgeMs=null,maxRawAgeMs=null;
  const copyDelivery={beforeRetry:0,afterRetryOnly:0,unknown:0,retried:0,bothMissing:0,duplicateAcceptance:0};
  function whereMissed(from,to,time) {
    if(!from.callsOut||!to.callsIn)return 'unobserved';
    const matches=id=>([at,key,stamp])=>key===id&&Number.isFinite(at)&&at>=time&&Math.abs(stamp-time)<=50;
    const submitted=from.callsOut.filter(matches(to.id));
    if(!submitted.length)return 'notSubmitted';
    const incoming=to.callsIn.filter(matches(from.id));
    if(!incoming.length)return submitted.some(s=>s[3])?'noRawDirect':'noRawIndirect';
    return incoming.some(([at,,stamp])=>at-stamp<=1000&&at<=end+1000)?'unconfirmed':'late';
  }
  function classify(sample,id,time,counts){
    if(!sample?.[2]||time-sample[0]>200){counts.unobserved++;return;}
    const contact=sample[2].find(([key])=>key===id);
    if(!contact)counts.outside++;
    else if(!contact[1])counts.unverified++;
    else if(!sample[1].some(([key])=>key===id))counts.noPosition++;
    else counts.ready++;
  }
  let expected=0,delivered=0;
  for(const [i,row]of rows.entries()){
    const stamps=[...new Set((row.signals??[]).filter(t=>Number.isFinite(t)&&t>=start&&t<end))];
    for(const time of stamps){
      const near=neighbors(time),own=near(i).slice(0,LIMIT);
      for(const j of own){
        if(!near(j).slice(0,LIMIT).includes(i))continue;
        expected++;
        const sends=(row.callsOut??[]).filter(([at,id,stamp])=>id===rows[j].id&&at>=time&&Math.abs(stamp-time)<=50);
        const retry=sends[1]?.[0];
        if(retry!==undefined)copyDelivery.retried++;
        let first=Infinity;
        for(const [at,id,stamp]of rows[j].callsIn??[]){
          if(id===row.id&&at>=time&&Math.abs(stamp-time)<=50&&Number.isFinite(at)){
            first=Math.min(first,at);
            maxRawAgeMs=Math.max(maxRawAgeMs??0,at-stamp);
          }
        }
        const matches=(rows[j].heard??[]).filter(([arrival,id,stamp])=>id===row.id&&
          Number.isFinite(arrival)&&arrival>=time&&arrival<=end+1000&&
          Number.isFinite(stamp)&&Math.abs(stamp-time)<=50);
        const accepted=matches[0];
        if(accepted){
          // The two packets carry identical bytes. An arrival after retry
          // is ambiguous: a delayed original could have arrived first.
          copyDelivery.duplicateAcceptance+=matches.length-1;
          if(!Number.isFinite(first)||!sends.length)copyDelivery.unknown++;
          else if(retry!==undefined&&first>=retry)copyDelivery.afterRetryOnly++;
          else copyDelivery.beforeRetry++;
          delivered++;
          maxCallAgeMs=Math.max(maxCallAgeMs??0,accepted[0]-accepted[2]);
        } else {
          const where=whereMissed(row,rows[j],time);
          missingCalls[where]++;
          if(retry!==undefined&&first===Infinity)copyDelivery.bothMissing++;
          if(where==='unconfirmed'){
            const why=rows[j].rejected?.find(([id,stamp])=>id===row.id&&Math.abs(stamp-time)<=50)?.[2];
            refused[Object.hasOwn(refused,why)?why:'unknown']++;
          }
          classify(row.targets?.find(([t])=>t===time),rows[j].id,time,missedHorns.sender);
          classify(latest(snapshots[j],time),row.id,time,missedHorns.receiver);
        }
      }
    }
  }
  const signals={expected,delivered,recallPct:pct(delivered,expected)};
  const m=finish(mutual);
  const sent=ledgers.reduce((n,l)=>n+l.filter(v=>v[0]>=start&&v[0]<end).length,0);
  return {
    passed:rows.length>0&&activeNodes===rows.length&&!missingSampleNodes&&!invalid&&
      m.expected>0&&m.delivered*100>=m.expected*95&&m.ageP95Ms!==null&&m.ageP95Ms<=500,
    activeNodes,meanHz:rows.length?+(sent*1000/durationMs/rows.length).toFixed(3):null,
    durationMs,sampleCount,minSamples:Number.isFinite(minSamples)?minSamples:0,missingSampleNodes,invalid,
    hello:{observed:hellos.length,missing:rows.length-hellos.length,p95Ms:p95(hellos)},
    mutual:m,oneWay:finish(oneWay),all:finish(all),signals,missedHorns,missingCalls,refused,maxCallAgeMs,maxRawAgeMs,copyDelivery,absent,paths,reverse,expectedDirect,
    missingOnIndirectPct:pct(paths.pending+paths.disconnected+paths.expiredHello,m.expected-m.delivered),
  };
}
