// Rebuild the signed-voyage panel and the complete trial index from anonymous
// logs. Use "node lab/webrtc/signed-results.mjs" after adding a batch.
import { readdir, readFile, writeFile } from 'node:fs/promises';
import { pathToFileURL } from 'node:url';
import { stageLoad } from './monitor.mjs';
const here=new URL('./',import.meta.url);
const logs=new URL('voyage/',here);
const panel=new URL('exhibit.json',here);
export const gate='mutual95-age500-signals100-ice100-noqueue-host';

export async function loadReports() {
  const source=(await readdir(logs)).filter(n=>/^voyage-\d+\.json$/.test(n)).sort();
  return Promise.all(source.map(async file=>{
    const report=JSON.parse(await readFile(new URL(file,logs),'utf8'));
    return {file,...report};
  }));
}

// Recalculate the record criteria even for old trials whose own "passed"
// flag predates the checks for signed calls or host saturation.
export function qualifies(report,stage) {
  const {count,mutual:m,signals:h,ice,hello}=stage;
  const load=stageLoad(report.resources,stage.start,stage.end);
  return stage.passed===true && report.gate===gate && report.mode==='voyage' &&
    report.layout==='split8x4' && report.framesPerPage===4 && report.keep===16 && report.selection===12 &&
    report.cap===16 && report.hopCount===1 && report.connectionMode==='node_list_aoi_guard' &&
    Number.isFinite(report.baseline?.at(-1)) && report.baseline.at(-1)<=10 &&
    report.signalsPerNode===1 && (report.signalDelivery??0)===0 &&
    report.aoiMeters===480 && report.gapMeters===190 && report.orbitMeters===20 &&
    report.tickMs===250 && report.sampleMs===100 && report.bytes===32 && report.helloDelivery===2 &&
    report.warmupMs===12000 && report.durationMs===12000 && report.errors.length===0 &&
    stage.durationMs===report.durationMs && stage.end-stage.start===report.durationMs &&
    load.samples>0 && !load.saturated && stage.activeNodes===count && stage.minSamples>=100 &&
    stage.invalid===0 && stage.missingSampleNodes===0 && stage.overflow===0 && stage.forcedFlushTotal===0 && stage.workerDropsTotal===0 &&
    stage.crewPeers===0 && stage.crewMessages===0 && stage.malformed===0 && stage.meanHz>=3.6 &&
    hello.observed===count && hello.missing===0 &&
    count===stage.calls && h.expected>0 && h.delivered===h.expected &&
    ((report.signalCopies??1)===1 || (report.signalCopies===2 && stage.copyDelivery?.duplicateAcceptance===0 &&
      stage.copyDelivery.unknown===0 && stage.copyDelivery.beforeRetry+stage.copyDelivery.afterRetryOnly===h.delivered)) &&
    m.expected>0 && m.delivered<=m.expected && 100*m.delivered>=95*m.expected &&
    m.recallPct===+(100*m.delivered/m.expected).toFixed(3) &&
    Number.isFinite(m.ageP95Ms) && m.ageP95Ms<=500 &&
    ice.passed===true && ice.missing===0 && ice.other===0 && ice.active>0 && ice.direct+ice.paired===ice.active;
}

export function bestPair(reports) {
  const previous=new Map();
  let best;
  for(const log of reports) {
    // A preflight which never opened a browser is recorded separately. Any
    // interrupted or failed ramp in the same series breaks the streak.
    if(log.mode!=='voyage'||log.gate!==gate||log.failure==='Busy machine before launch')continue;
    const levels=log.stagesRequested, ships=levels.at(-1);
    const key=JSON.stringify([levels,log.layout,log.cap,log.hopCount,log.keep,log.helloDelivery,log.signalCopies??1,log.signalDelivery??0,log.mistlib,log.chrome]);
    const complete=!log.failure && log.stages.length===levels.length && levels.length>0 &&
      log.stages.every((s,i)=>s.count===levels[i]&&levels[i]===8*(i+1)&&qualifies(log,s));
    if(!complete){previous.delete(key);continue;}
    const previousRun=previous.get(key);
    if(previousRun && previousRun.file!==log.file && (!best||best.ships<ships)){
      const runs=[previousRun,log];
      best={ships,stages:levels,cap:log.cap,hopCount:log.hopCount,signalCopies:log.signalCopies??1,signalDelivery:log.signalDelivery??0,
        sources:runs.map(r=>r.file),results:runs.map(r=>{
          const s=r.stages.at(-1);
          return {coverage:s.mutual.recallPct,ageP95Ms:s.mutual.ageP95Ms,signals:s.signals.delivered,
            endpoints:s.ice.active,paired:s.ice.paired};
        })};
    }
    previous.set(key,log);
  }
  return best??null;
}

function label(run) {
  if(run.failure==='Busy machine before launch')return 'CPU 待ちで未起動';
  if(!run.stages.length)return '計測前に停止';
  const s=run.stages.at(-1);
  if(stageLoad(run.resources,s.start,s.end).saturated)return 'CPU 飽和・参考';
  if(s.overflow)return '検証待ち超過 '+s.overflow+' 件';
  if(s.workerDropsTotal||s.forcedFlushTotal)return '書込失敗または強制解放';
  if(!s.ice.passed)return '経路未確認';
  if(s.signals.expected!==s.signals.delivered)return '霧笛欠落';
  if(s.lanes?.ordered)return '送信元で順序付き配送';
  if(s.lanes?.unmatched)return '経路の対応が不明';
  if(s.lanes?.rawMaxMs>=1000)return '霧笛の期限超過';
  if(run.failure)return '途中停止';
  return qualifies(run,s)?'通過':'比較用';
}

export function table(reports) {
  const lines=[
    '| 記録 | 試験 | 接続上限 / hop | 保持 | 最終段 | 相互近傍 | 古さ p95 | 署名霧笛 | 確認端点 | 判定 |',
    '| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |',
  ];
  for(const run of reports) {
    const s=run.stages.at(-1);
    lines.push('| '+[
      '['+run.file.slice(7,-5)+']('+run.file+')',
      run.mode==='voyage-unordered'?'順不同':run.mode==='voyage-trace'?'診断':run.mode!=='voyage'||run.gate!==gate?'比較':run.signalCopies===2?'再送あり':'再送なし',
      run.cap?run.cap+' / '+run.hopCount:'—',run.keep??(s?12:'—'),
      s?.count??'—',s?s.mutual.recallPct+'%':'—',
      s?(s.mutual.ageP95Ms===null?'∞':s.mutual.ageP95Ms+' ms'):'—',
      s?s.signals.delivered+'/'+s.signals.expected:'—',
      s?(s.ice.direct+s.ice.paired)+'/'+s.ice.active:'—',label(run),
    ].join(' | ')+' |');
  }
  return lines.join('\n');
}

// An earlier pair remains reproducible even if a later run fails. Publish
// the whole distribution alongside it and name the highest level at which
// every measured stage in the same configuration met the gate.
export function trackRecord(reports,record) {
  const source=reports.find(r=>r.file===record.sources[0]);
  const counts=new Map();
  for(const run of reports){
    if(run.mode!=='voyage'||run.gate!==gate||run.cap!==record.cap||run.hopCount!==record.hopCount||
      run.keep!==source.keep||run.mistlib!==source.mistlib||run.helloDelivery!==source.helloDelivery||
      run.chrome!==source.chrome||run.layout!==source.layout||(run.signalCopies??1)!==record.signalCopies||
      (run.signalDelivery??0)!==(record.signalDelivery??0))continue;
    for(const s of run.stages){
      const row=counts.get(s.count)??{ships:s.count,passed:0,tried:0};
      row.tried++;
      if(qualifies(run,s))row.passed++;
      counts.set(s.count,row);
    }
  }
  const levels=[...counts.values()].sort((a,b)=>a.ships-b.ships);
  let steady=0;
  for(const row of levels){
    if(row.ships!==steady+8||row.ships>record.ships||row.tried<2||row.passed!==row.tried)break;
    steady=row.ships;
  }
  return {steady,levels};
}

export function display(reports) {
  const record=bestPair(reports);
  const conditions='1 台の PC 上で実際の船長ノードと 2 室を使用。海上の間隔 190 m、関心半径 480 m、各船が最大 16 隻と通信し、近い 12 隻を表示します。描画、乗員、外部回線は含みません。';
  if(!record)return {record,conditions,headline:'署名付き航海の再試験中'};
  const rr=record.results;
  const {steady,levels}=trackRecord(reports,record);
  const text=levels.filter(x=>x.ships>steady).map(x=>x.ships+' 隻で '+x.tried+' 回中 '+x.passed+' 回通過').join('、');
  const headline=steady ? steady+' 隻まで同じ構成の全試行通過' : record.ships+' 隻で 2 回連続通過';
  const observations=(text?text+'。':'')+record.ships+' 隻まで連続通過した 2 回の近傍表示率は '+rr.map(x=>x.coverage+'%').join(' / ')+
    '。状態の古さ p95 は '+rr.map(x=>x.ageP95Ms+' ms').join(' / ')+
    '。署名付き霧笛は '+rr.map(x=>x.signals+' 件').join(' / ')+'、いずれも全件到着。';
  return {record,steady,levels,conditions,observations,headline};
}

if(process.argv[1] && pathToFileURL(process.argv[1]).href===import.meta.url){
  const [reports,exhibit]=await Promise.all([loadReports(),readFile(panel,'utf8').then(JSON.parse)]);
  exhibit.voyage=display(reports);
  await writeFile(panel,JSON.stringify(exhibit,null,2)+'\n');
  await writeFile(new URL('trials.md',logs),'# 署名付き航海の全試行\n\n最終段の数値です。各 JSON には途中の段階とホスト負荷も残しています。[測定条件](README.md)\n\n'+table(reports)+'\n');
  console.log(reports.length+' runs, '+exhibit.voyage.headline);
}
