import { iceServersFromForm, inviteHint } from './mist/connection-options.js';
import { runCourse } from './course.js';
import { nightLabel } from './mist/voyage-night.js';
const select = id => document.getElementById(id);
const show = (id, yes=true) => {select(id).hidden=!yes;};
const text = (id, value) => {select(id).textContent=value;};
const number = n => Math.round(n).toLocaleString('ja-JP');
const role = ['船長','左舷砲手','右舷砲手','灯守'];
const item = (parent,tag,info,css) => {
  const el=document.createElement(tag);el.textContent=info;
  if(css)el.className=css;
  parent.append(el);return el;
};

async function exhibit() {
  const div=select('observed');
  div.replaceChildren();
  try{
    const [rtc,overlay]=await Promise.all(['webrtc','overlay'].map(n=>fetch('./'+n+'.json').then(r=>r.json())));
    if(rtc.voyage?.record){
      item(div,'p','本編の船団通信　'+rtc.voyage.headline,'accent');
      item(div,'p',rtc.voyage.observations);
      item(div,'p',rtc.voyage.conditions,'hint');
    }
    item(div,'p','位置更新のみ（24 B）　'+rtc.headline,'accent');
    item(div,'p',rtc.observations[0]);
    item(div,'p',rtc.limits,'hint');
    const result=Object.values(overlay.motion).flat().find(x=>x.nodes===100000&&x.cap===20);
    const sweep=overlay.joinProximityScale.find(x=>x.nodes===1000000&&x.cap===20);
    if(result){
      item(div,'p','空間シミュレーション　10万ノード','accent');
      item(div,'p','接続上限20で移動中に最大の網に含まれた割合は '+(result.lcc_share*100).toFixed(2)+'%。関心範囲内を直接カバーした割合は '+(result.aoi_recall*100).toFixed(2)+'%。');
    }
    if(sweep)item(div,'p','静止100万ノードへの参加は '+sweep.exactOf100+' / 100 回成功。MistLib の接続選択を使った仮想実験です。','hint');
    const d=item(div,'details','');item(d,'summary','位置更新のみの試験条件');item(d,'p',rtc.conditions,'hint');item(d,'p',rtc.criteria,'hint');
  } catch {item(div,'p','計測記録を読み込めませんでした。');}
}
function shortDid(did){return did.slice(0,13)+'…'+did.slice(-7);}
export async function wharf(game, startSound) {
  const panel=select('wharf');
  let lastNotice='', lastNoticeAt=-Infinity;
  const notice=v=>{
    text('notice',v);
    if(v && !panel.open && (v!==lastNotice || performance.now()-lastNoticeAt>12000)){game.show(v);lastNotice=v;lastNoticeAt=performance.now();}
  };
  const loopback=!import.meta.yoibiPages && ['127.0.0.1','localhost'].includes(location.hostname);
  const relay=select('relay');
  relay.value=loopback?'ws://'+location.host+'/relay':'';
  const error=e=>notice(String(e?.message??e).slice(0,110));
  let selected='crew',course,dirty=true,measured=false,at=0;
  const localDemo=import.meta.yoibiPages||(loopback&&location.protocol==='http:'&&!!location.port);
  let count=0,verified=0,tip=0;
  async function journal(){
    if(!course?.book)return;
    text('identity','あなたの署名　'+shortDid(course.book.did));
    const entries=await course.book.entries();
    count=entries.length;verified=entries.at(-1)?.proofs.length??0;
    const list=select('ledger');list.replaceChildren();
    if(!entries.length)item(list,'li','灯を積んで帰港すると、ここに記録が残ります。');
    for(const {record:r,proofs} of entries.slice(-30).reverse()){
      const li=item(list,'li',r.cargo+' 灯　'+r.points+' 点　　署名 '+proofs.length+' / '+r.crew.length);
      if(nightLabel(r))item(li,'span',nightLabel(r));
      item(li,'span',new Date(r.at).toLocaleString('ja-JP')+'　海図 '+r.seed.toString(16).padStart(8,'0').toUpperCase());
    }
  }
  function changed(){
    dirty=true;
    if (!course)return;
    const info=course.status(),solo=info.role==='solo',captain=info.role==='captain';
    const name=info.escorts?'僚船との航海':info.pending?'船との通信を待っています':solo?'ひとりで航海中':role[info.seat]+'として航海中';
    text('berth',name);
    text('roster',info.seats.map(n=>n===info.seat?role[n]+'（自分）':role[n]).join('　'));
    text('instructions',info.escorts?'僚船はこの PC 上で自動操船します。1 隻ずつ独立した MistLib ノードで、霧笛と帰港の署名を WebRTC で交わします。':solo?'一隻に四人まで乗れます。船団用の招待を渡すと、別の船で同じ海を走れます。':
      info.pending?'船長の画面を開いたままにしてください。海図と署名を確認してから乗船します。':
      captain?'同じ甲板で遊ぶ人には乗船の招待、別の船を操る人には他船用の招待を渡してください。':
        '自分の席を担当します。船長が操舵と選曲を行います。');
    show('escortOffer',solo&&localDemo);
    show('create',solo);show('joinArea',solo);show('radio',solo);
    show('copyCrew',captain&&info.connected&&!info.escorts);show('copyFleet',captain&&info.connected&&!info.escorts);
    show('leave',!solo);
    for(const id of ['escort','create','join','backup','restore'])select(id).disabled=!course.book;
    for(const b of panel.querySelectorAll('[data-action]'))b.disabled=!solo;
    if(info.escorts&&panel.open)notice('乗員は自分だけです。僚船は人数に含みません');
    else if(!solo && info.connected && panel.open)notice('乗船 '+info.seats.length+' / 4　・　'+role[info.seat]);
  }
  function stats(now) {
    if(!panel.open||selected!=='exhibit'||now-at<360)return;
    at=now;
    const [fps,ms,p95,draws,triangles,particles,simulated,visible,threads,bytes,workers]=game.readout();
    const info=course.status();
    text('adapter',game.adapter());text('soundInfo',game.audio());
    const target=select('metrics');target.replaceChildren();
    for(const [a,b] of [
      ['画面更新',number(fps)+' fps　'+ms.toFixed(1)+' ms'],
      ['フレーム時間の p95',p95.toFixed(1)+' ms'],
      ['描画命令 / 三角形',number(draws)+' / '+number(triangles)],
      ['飛沫・火の粉など',number(particles)],
      ['並列ワーカー',number(workers)+'　船団で稼働 '+number(threads)],
      ['ローカル生成 / 視界内',number(simulated)+' / '+number(visible)],
      [info.escorts?'実通信　乗員 / 僚船（自動）':'実通信　乗員 / 近傍船',info.seats.length+' 人 / '+info.neighbors+' 隻'],
      ...info.role==='captain'?[['近くの候補 / 署名確認',number(info.selected)+' 隻 / '+number(info.verifiedShips)+' 隻']]:[],
      ['状態の大きさ / 通信量',number(bytes)+' B / '+number(info.bytesPerSecond)+' B毎秒'],
      ...(info.neighbors?[['同じ曲 / 160 m 以内',info.chorus+' 隻 / '+info.nearbySingers+' 隻']]:[]),
      ['灯路 / 船団点',info.links+' 本 / '+info.bonus+' 点'],
    ]){item(target,'dt',a);item(target,'dd',b);}
  }
  function tab(name){
    selected=name;
    for(const b of panel.querySelectorAll('[data-tab]')){
      const on=b.dataset.tab===name;
      show(b.dataset.tab,on);b.setAttribute('aria-pressed',String(on));
    }
    if(name==='journal')journal().catch(error);
    if(name==='exhibit'&&!measured){measured=true;exhibit();}
    panel.querySelector('.paper').scrollTop=0;at=-Infinity;stats(performance.now());
  }
  function open(name='crew'){
    if(panel.open)return;
    notice('');game.loose();document.exitPointerLock?.();panel.showModal();changed();tab(name);
  }
  function close(){panel.close();game.loose();select('sea').focus({preventScroll:true});}
  async function connect(raw){
    if(raw)select('invite').value=raw;
    try{
      startSound();
      if(!relay.value){select('radio').open=true;throw Error('信頼できる中継先を通信設定で指定してください。');}
      notice('船団を探しています');
      const iceServers=iceServersFromForm(select('ice').value,select('turnUser').value,select('turnSecret').value);
      await course.embarkWith(raw,relay.value,iceServers);
      select('turnSecret').value='';
      // Retain the invite for retries if asynchronous admission fails.
      if(course.status().role==='guest')close();
    }catch(e){open();if(raw)select('invite').value=raw;error(e);}
  }
  async function backup(){
    const code=select('code').value;
    if(code.length<8)throw Error('合言葉は8文字以上にしてください');
    const data=await course.book.exportVault(code);
    const a=document.createElement('a');
    a.href=URL.createObjectURL(new Blob([data],{type:'application/octet-stream'}));
    a.download='yoibi-'+new Date().toISOString().slice(0,10)+'.vault';
    a.click();setTimeout(()=>URL.revokeObjectURL(a.href),4500);select('code').value='';
    notice('台帳を書き出しました');
  }
  async function restore(){
    const input=select('vault'),file=input.files?.[0];input.value='';
    if(!file)return;
    if(file.size>16*1024*1024)throw Error('保管庫を読み込めません');
    const bytes=new Uint8Array(await file.arrayBuffer());
    try{
      const n=await course.book.importVault(select('code').value,bytes);
      notice(n+' 件の署名を確認しました');select('code').value='';await journal();
    }catch{notice('合言葉または台帳の署名を確認してください。現在の記録は保持されています。');}
  }
  course=await runCourse(game,{changed,notice,signed:entry=>{
    verified=entry.proofs.length;dirty=true;
    journal().catch(error);
    if(panel.open)notice('帰港に署名しました　'+entry.proofs.length+' / '+entry.record.crew.length);
  }});
  changed();journal().catch(error);
  for(const b of panel.querySelectorAll('[data-tab]'))b.onclick=()=>tab(b.dataset.tab);
  for(const b of panel.querySelectorAll('[data-action]'))b.onclick=()=>{
    close();game.open_game();game.key(b.dataset.action,true);game.key(b.dataset.action,false);
  };
  select('close').onclick=close;
  panel.addEventListener('cancel',e=>{e.preventDefault();close();});
  select('escort').onclick=async()=>{
    tip=0;startSound();notice('僚船に合図を送っています');
    try{
      await course.escort();
      if(!course.status().escorts)return;
      close();game.open_game();game.show('僚船を呼びました　霧笛に H で応答');
    }catch(e){error(e);}
  };
  select('create').onclick=()=>connect();
  select('join').onclick=()=>{const v=select('invite').value.trim();if(v)connect(v);else notice('招待リンクを貼り付けてください');};
  select('leave').onclick=()=>{course.leave();notice('単独航海に戻りました');};
  for (const onboard of [true,false]){
    select(onboard?'copyCrew':'copyFleet').onclick=async()=>{
      try{
        const value=course.inviteUrl(onboard),local=course.status().localRelay;
        try{await navigator.clipboard.writeText(value);notice(inviteHint(local,true));}
        catch{const field=select('invite');show('joinArea');field.value=value;field.select();notice(inviteHint(local,false));}
      }catch(e){error(e);}
    };
  }
  select('backup').onclick=()=>backup().catch(error);
  select('restore').onclick=()=>select('vault').click();
  select('vault').onchange=()=>restore().catch(error);
  function step(now,flags){
    if(flags&2)open();
    course.progress(now,flags);
    if((flags&8)&&localDemo&&game.position()[8]===1&&course.status().role==='solo')tip=now+5500;
    if(tip&&now>=tip){
      if(!panel.open&&course.status().role==='solo')game.show('N　埠頭で僚船を呼べます');
      tip=0;
    }
    stats(now);
    if(dirty)dirty=false;
  }
  const audit=()=>({...course.status(),count,verified});
  return {step,open,close,audit,connect,course,isOpen:()=>panel.open};
}
