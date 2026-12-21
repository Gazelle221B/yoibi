// A deck and a flotilla use distinct rooms on one MistNode. Each captain
// advances physics. Peers exchange orders, small cues and witnessed receipts.
import { callEscorts, ESCORTS } from './escort.js';
import { createHarbourRelay } from './mist/harbour-relay.js';
import { bindHarbour, HARBOUR_URL } from './mist/harbour-socket.js';
import { embark } from './mist/crew.js';
import { bundledRelay, missingCaptain } from './mist/connection-options.js';
import { checkInvite, validDid, INVITE_VERSION, SONG_COUNT } from './mist/crew-protocol.js';
import { openLogbook } from './mist/logbook.js';
import { manifests } from './mist/manifest.js';
import { joinFleet, soundTag } from './mist/fleet.js';

const STATE = 1, ORDER = 2, SIGNAL = 3, PEERS = 4;
const ticket = () => btoa(String.fromCharCode(...crypto.getRandomValues(new Uint8Array(24))))
  .replaceAll('+', '-').replaceAll('/', '_');
export function invitation(raw) {
  const hash = raw.trim().split('#').pop();
  const q = new URLSearchParams(hash);
  if (hash.length > 620 || !q.has('yoibi')) throw Error('宵火航路の招待リンクを使ってください');
  if (q.get('yoibi') !== INVITE_VERSION) throw Error('招待とゲームの版が異なります。全員が最新版を開き、船長に招待を作り直してもらってください');
  const sea=q.get('sea'), code=q.get('deck'), captainDid=q.get('captain'), n=q.get('chart');
  checkInvite(sea);
  if (sea.length>64 || !/^\d{1,10}$/.test(n) || Number(n)>0xffffffff) throw Error('海図番号を確認してください');
  if (code !== null) {
    checkInvite(code);
    if (code.length>64 || code===sea || !validDid(captainDid)) throw Error('乗船の招待が破損しています');
  }
  return {role:code?'guest':'captain', sea, code:code??ticket(), captainDid:code?captainDid:undefined, seed:Number(n)};
}

function formatTag(id) {return soundTag(id)>>>0;}
function closeVoyage(room) {
  room.escorts?.close();
  room.log?.close();
  room.fleet?.close();
  room.link?.close();
  room.unbind?.();
  room.harbour?.close();
}
function statusOf(error) {return String(error?.message ?? error).slice(0,120);}
const rosterMask = list => list.reduce((n,member)=>n | (1<<member.seat),0);
function toShip(data) {
  const [x,z,yaw,speed,cargo,hp,dim,score,voyages,tick,seed,song,second]=data;
  return {x,z,yaw,speed:Math.max(0,speed),cargo,hp:Math.max(0,Math.min(100,hp)),dim:!!dim,
    score,voyages,tick,seed,song,second,tide:data[20]};
}

function formation({x,z,yaw,speed,tide},game) {
  const raw = game.shoals(), shoals = [];
  for(let i=0;i<raw.length;i+=3)shoals.push({x:raw[i],z:raw[i+1],radius:raw[i+2]});
  return {x,z,yaw,speed,tide,shoals};
}

function geometry(me, other) {
  const x=other.x-me.x,z=other.z-me.z;
  const d=Math.hypot(x,z);
  return {d,pan:(Math.cos(me.yaw)*x+Math.sin(me.yaw)*z)/Math.max(1,d)};
}
function packed(ships) {
  return Float64Array.from(ships.flatMap(s =>
    [s.x,s.z,s.yaw,s.speed,s.cargo,s.hp,(0.18+0.205*s.cargo)*(s.dim?0.18:1),Number(s.linked),s.tag]));
}
// Position-only proxy for the other members of our own crew. No identity,
// invitation or decoded audio is copied into the game's state.
function relayFleet(ships, stats) {
  const out=new Uint8Array(6+ships.length*22);
  const d=new DataView(out.buffer);
  d.setUint8(0,ships.length);
  d.setUint8(1,stats.links);
  d.setUint32(2,stats.bonus,true);
  for(const [i,s] of ships.entries()){
    const n=6+22*i;
    d.setInt16(n,Math.round(s.x*20),true);
    d.setInt16(n+2,Math.round(s.z*20),true);
    d.setUint16(n+4,Math.round(s.yaw*65536/(Math.PI*2)),true);
    d.setUint16(n+6,Math.round(s.speed*100),true);
    d.setUint8(n+8,s.cargo); d.setUint8(n+9,Math.round(s.hp*2));
    d.setUint8(n+10,Number(s.dim)+Number(s.linked)*2); d.setUint32(n+11,s.tag,true);
    d.setUint8(n+15,s.song ?? 255);d.setUint16(n+16,Math.round((s.second??0)*1000),true);
    d.setUint32(n+18,Math.floor(s.ageMs),true);
  }
  return out;
}
function decodeFleet(bytes) {
  if (bytes.length<6 || bytes[0]>12 || bytes[1]>bytes[0] || bytes.length!==6+bytes[0]*22) return;
  const d=new DataView(bytes.buffer,bytes.byteOffset,bytes.length);
  const ships=[];
  for(let i=0;i<bytes[0];i++){
    const n=6+22*i;
    const ship={x:d.getInt16(n,true)/20,z:d.getInt16(n+2,true)/20,yaw:d.getUint16(n+4,true)*Math.PI*2/65536,
      speed:d.getUint16(n+6,true)/100,cargo:bytes[n+8],hp:bytes[n+9]/2,dim:!!(bytes[n+10]&1),
      linked:!!(bytes[n+10]&2),tag:d.getUint32(n+11,true),ageMs:d.getUint32(n+18,true),second:d.getUint16(n+16,true)/1000};
    if (ship.speed>64||ship.cargo>4||ship.hp>100||Math.hypot(ship.x,ship.z)>1200||ship.ageMs>3100) return;
    if (bytes[n+15]<SONG_COUNT) ship.song=bytes[n+15];
    ships.push(ship);
  }
  return {ships,links:bytes[1],bonus:d.getUint32(2,true)};
}

export async function runCourse(game, {changed, notice, signed}) {
  let book, room, log, departing=false;
  const report = e=>notice(statusOf(e));
  const receipts = link => manifests({book,link,onSaved:signed,onError:report});
  try {
    book=await openLogbook();
    log=receipts(null);
  } catch (e) {notice('台帳を開けません。単独航海は続けられます。'+statusOf(e));}
  let lastState=-Infinity, lastCrew=-Infinity, lastProxy=-Infinity, lastTraffic=-Infinity;
  let links=0, chorus=0, nearbySingers=0, bonus=0, total=0, remote=[], heard=[], lastFleet=-Infinity;
  let generation=0;
  const linked = ()=>room?.link && room?.joined;
  const SESSION='yoibi.host.4';
  // Reopen only a built-in loopback room with the same signer. Never retain
  // custom signalling or ICE credentials across a reload.
  function rememberHost(trip) {
    try {
      if(!trip?.restorable){sessionStorage.removeItem(SESSION);return;}
      const {code,sea,seed}=trip;
      sessionStorage.setItem(SESSION,JSON.stringify({code,sea,seed,did:book.did,at:Date.now()}));
    }catch{/* Session storage is optional. */}
  }
  async function reopen(){
    if(import.meta.yoibiPages || !book || room || !['127.0.0.1','localhost'].includes(location.hostname))return;
    let h;
    try {
      h=JSON.parse(sessionStorage.getItem(SESSION));
      sessionStorage.removeItem(SESSION);
      if(!h||!Number.isSafeInteger(h.at)||Math.abs(Date.now()-h.at)>120000||
         h.did!==book.did||h.seed!==game.position()[10]||h.code===h.sea)return;
      checkInvite(h.code);checkInvite(h.sea);
    }catch{return;}
    await embarkWith(null,'ws://'+location.host+'/relay',[],{role:'captain',code:h.code,sea:h.sea,seed:h.seed});
    notice('仲間を同じ船に呼び戻しています');
  }
  function clearFleet(){
    for(const s of heard)game.distant(s.song,0,0,0);
    remote=[];heard=[];links=chorus=nearbySingers=0;
    game.neighbors(new Float64Array());game.fleet_chorus(false);
  }
  function updateRoster(crew) {
    if (!room?.link) return;
    const me=crew.find(m=>m.id===room.link.id);
    room.joined=!!me;
    room.seat=me?.seat ?? 0;
    if (room.guest && !me && room.wasOn) {
      if(!room.missingSince)room.missingSince=performance.now();
      clearFleet();
      notice('霧で船を見失いました。再接続を待っています。');
    }
    if (me) {room.wasOn=true;room.missingSince=0;room.attempt=0;}
    game.link(room.guest?2:1,room.seat,rosterMask(crew),room.seed);
    game.ship_tag(formatTag(room.link.id));
    game.escorted(!!room.escorted);
    changed();
  }
  function sound(from,kind,tag) {
    const peer=remote.find(s=>s.tag===tag);
    const {d,pan}=peer?geometry(toShip(game.position()),peer):{d:0,pan:0};
    if (room?.link?.id!==from) game.horn(tag,kind,pan,Math.max(0.25,0.88-d/670));
  }
  function announce(kind,tag,except) {
    const b=new Uint8Array(5);b[0]=kind;
    new DataView(b.buffer).setUint32(1,tag,true);
    for(const peer of room.link.crew){
      if(peer.seat>0 && peer.id!==except) room.link.send(SIGNAL,b,true,peer.id);
    }
  }
  function packet(from,kind,bytes) {
    if(!linked())return;
    const member=room.link.crew.find(m=>m.id===from);
    if (!member) return;
    if (kind>=10 && kind<=14) {room.log.packet(from,kind,bytes);return;}
    if (room.guest) {
      if (member.seat!==0) return;
      if (kind===STATE && bytes.length<=8192) game.receive(bytes);
      if (kind===SIGNAL&&bytes.length===5&&bytes[0]>=1&&bytes[0]<=4) {
        sound(from,bytes[0],new DataView(bytes.buffer,bytes.byteOffset,bytes.length).getUint32(1,true));
      }
      if (kind===PEERS) {
        const group=decodeFleet(bytes);
        if(group){remote=group.ships;links=group.links;bonus=group.bonus;lastFleet=performance.now();}
      }
    } else if (member.seat>0) {
      if(kind===ORDER&&bytes.length<=128)game.command(member.seat,bytes);
      if(kind===SIGNAL&&bytes.length===1&&bytes[0]>=1&&bytes[0]<=4){
        const now=performance.now();
        if(now-(room.signals.get(from)??-Infinity)<450)return;
        room.signals.set(from,now);
        const tag=formatTag(from);
        sound(from,bytes[0],tag);
        announce(bytes[0],tag,from);
      }
    }
  }
  async function embarkWith(invite,relay,iceServers=[],resume=null,attempt=0) {
    if (!book || departing || room) throw Error('乗船前に台帳と現在の船を確認してください');
    const dest = new URL(relay);
    // The private endpoint is an internal capability, never a form setting.
    const embedded = import.meta.yoibiPages && resume?.escorted && !invite && !iceServers.length && dest.href===HARBOUR_URL;
    const local = !import.meta.yoibiPages && dest.protocol==='ws:' && dest.host===location.host &&
      ['127.0.0.1','localhost'].includes(dest.hostname);
    if (!embedded && !local && (dest.protocol!=='wss:' || dest.hostname==='harbour.invalid')) {
      throw Error('別の機器の中継先には wss を使ってください');
    }
    const options = resume ?? (invite ? invitation(invite) : {role:'captain',seed:game.position()[10],code:ticket(),sea:ticket()});
    const id=++generation;
    const guest=options.role==='guest';
    const trip=room={...options,guest,signals:new Map(),joined:false,wasOn:attempt>0,
      attempt,missingSince:performance.now(),invite,relay,iceServers,localRelay:bundledRelay(dest,location.host),
      restorable:!options.escorted&&!invite&&!guest&&dest.protocol==='ws:'&&dest.pathname==='/relay'&&iceServers.length===0};
    lastState=lastCrew=lastProxy=lastTraffic=lastFleet=-Infinity;
    changed();
    try {
      if (import.meta.yoibiPages && trip.escorted) {
        if (!embedded) throw Error('僚船の中継が正しくありません');
        trip.harbour=createHarbourRelay();
        trip.unbind=bindHarbour(trip.harbour.openPort());
      }
      const link=await embark({...options,relay:dest.href,book,iceServers,
        onPacket:(...args)=>{if(generation===id)packet(...args);},
        onStatus:text=>{if(generation===id)report(text);},
        onCrew:crew=>{if(generation===id)updateRoster(crew);},
      });
      if(generation!==id){link.close();return;}
      trip.link=link;
      trip.log=receipts(link);
      if(invite&&!guest)game.visit(trip.seed,formatTag(link.id));
      updateRoster(link.crew);
      if(!guest){
        const fleet=await joinFleet({link,book,seed:trip.seed,sea:trip.sea,
          onStatus:text=>{if(generation===id) report(text);},
          onSignal:p=>{if(generation===id){sound(p.id,p.kind,p.tag);announce(p.kind,p.tag);}}
        });
        if (generation!==id){fleet.close();return;}
        trip.fleet=fleet;
        if (trip.escorted) {
          const initial = toShip(game.position());
          fleet.update(initial);
          trip.escorts=callEscorts({sea:trip.sea,seed:trip.seed,leader:link.id,at:formation(initial,game),
            harbour:trip.harbour,
            failed(reason){
              if(room!==trip)return;
              leave();
              if(import.meta.yoibiPages && reason==='policy'){
                notice('僚船を呼ぶには、ページを読み込み直してください');
                return;
              }
              notice(import.meta.yoibiPages?'僚船に届きません。WebRTC の設定を確認するか、配布版の埠頭をお試しください':'僚船に届きません。付属の埠頭を開き直してください');
            }});
          trip.until=performance.now()+45000;
        }
        rememberHost(trip);
      }
      if(room===trip)changed();
    } catch(e) {
      if (room!==trip)return;
      leave();
      throw e;
    }
  }
  async function escort(){
    if (import.meta.yoibiPages && typeof RTCPeerConnection !== 'function') throw Error('僚船には WebRTC が必要です。単独航海や技術展示はそのまま楽しめます');
    await embarkWith(null,import.meta.yoibiPages?HARBOUR_URL:'ws://'+location.host+'/relay',[],{
      role:'captain',seed:game.position()[10],code:ticket(),sea:ticket(),escorted:true,
    });
  }
  function retry(trip){
    if(trip!==room||departing)return;
    const {invite,relay,iceServers,attempt}=trip;
    leave();
    notice('霧で仲間を見失いました。もう一度、船を探します');
    embarkWith(invite,relay,iceServers,null,attempt+1).catch(report);
  }
  function leave(){
    const trip=room;
    if(!trip)return;
    generation++;room=undefined;
    closeVoyage(trip);
    rememberHost(departing?trip:null);
    clearFleet();bonus=total=0;
    game.link(0,0,0,trip.seed);
    game.traffic(0,0,0);
    changed();
  }
  function inviteUrl(onBoard){
    if(!room?.link||room.guest||room.escorted)throw Error('招待は船長が発行できます');
    const q=new URLSearchParams({yoibi:INVITE_VERSION,sea:room.sea,chart:room.seed});
    if(onBoard){q.set('deck',room.code);q.set('captain',book.did);}
    const url=new URL(location.href);url.search='';url.hash=q.toString();return url.href;
  }
  function status(){
    const t=room?.link?.stats();
    const contacts=room?.fleet?.contacts();
    return {selected:contacts?.length??0,verifiedShips:contacts?.filter(([,ok])=>ok).length??0,
      localRelay:!!room?.localRelay,connected:!!linked(),escorts:room?.escorted?ESCORTS:0,role:room?.role??'solo',seat:room?.seat??0,pending:!!room&&!linked(),
      seats:room?.link?.crew.map(m=>m.seat)??[],links,chorus,nearbySingers,bonus,neighbors:remote.length,
      tx:t?.sentBytes??0,rx:t?.receivedBytes??0,bytesPerSecond:total,
      sent:t?.sent??0,received:t?.received??0,peers:t?.peers??0};
  }
  function progress(now,flags) {
    if(flags&8) {
      for(;;){
        const data=game.dock();if(!data.length)break;
        const [tick,seed,cargo,points,voyage,nightLamps,nightScore]=data;
        (room?.log??log)?.dock({tick,seed,cargo,points,voyage,nightLamps,nightScore});
      }
    }
    const signal=flags&16 ? game.signal() : 0;
    room?.log?.retry(now);
    if(!linked()){
      if(room?.guest&&room.link&&room.missingSince){
        const elapsed=now-room.missingSince;
        if(room.wasOn&&elapsed>6000&&room.attempt<2){retry(room);return;}
        if(elapsed>22000&&!room.warned){
          room.warned=true;
          notice(missingCaptain(room.localRelay));
        }
      }
      return;
    }
    const {link,fleet,guest}=room;
    if(signal){
      if(guest)link.send(SIGNAL,Uint8Array.of(signal),true);
      else{fleet?.signal(signal);announce(signal,formatTag(link.id));}
    }
    const me=toShip(game.position());
    if(fleet&&me.seed!==room.seed){
      fleet.nextNight(me.seed);room.seed=me.seed;clearFleet();
      room.escorts?.nextNight(me.seed,formation(me,game));
      rememberHost(room);
    }
    fleet?.update(me);
    if(now-lastState>=49 && link.crew.length>1){
      lastState=Math.max(lastState+50,now-16);
      link.send(guest?ORDER:STATE,guest?game.orders():game.snapshot(),false);
    }
    if(now-lastCrew>=49){
      lastCrew=Math.max(lastCrew+50,now-16);
      if(fleet){
        remote=fleet.ships();
        if(room.until){
          if(remote.length===ESCORTS)room.until=0;
          else if(now>=room.until){
            room.until=0;
            if(!remote.length){leave();notice('僚船に届きません。単独航海に戻りました');return;}
            notice('僚船 '+remote.length+' 隻が到着しました。残りの船を探しています');
          }
        }
        const stats=fleet.stats();
        if(stats.links>links)game.show('灯路がつながりました');
        if(stats.bonus>bonus)game.show('仲間と帰港　船団点 +'+(stats.bonus-bonus));
        links=stats.links;bonus=stats.bonus;
        let tide=me.tide;
        for(const p of remote)if(p.linked&&p.tide>tide)tide=p.tide;
        if(!me.cargo&&Math.hypot(me.x,me.z)<=44)game.align_sea(tide,(Date.now()/1000)%(2*Math.PI/0.003));
        if(now-lastProxy>=99 && link.crew.length>1){
          lastProxy=now;
          if(remote.length||room.sentPeers)link.send(PEERS,relayFleet(remote,stats),false);
          room.sentPeers=remote.length;
        }
      } else if(guest&&now-lastFleet>1800){remote=[];links=0;}
      game.neighbors(packed(remote));
      // Every linked ship can follow the song. Only those within earshot
      // power the sailing bonus, even when the whole formation sings.
      chorus=nearbySingers=0;
      if(me.song>=0) for(const p of remote) {
        if(!p.linked||p.song!==me.song||p.ageMs>=1500)continue;
        chorus++;
        if(Math.hypot(p.x-me.x,p.z-me.z)<=160)nearbySingers++;
      }
      game.fleet_chorus(nearbySingers>0);
      const audible=remote.filter(p=>p.song!==undefined&&p.song!==me.song&&p.ageMs<1500)
        .map(p=>({...p,...geometry(me,p)})).filter(p=>p.d<160).sort((a,b)=>a.d-b.d).slice(0,3);
      for(const prev of heard)if(!audible.some(v=>v.tag===prev.tag&&v.song===prev.song))game.distant(prev.song,prev.second,prev.pan,0);
      for(const p of audible)game.distant(p.song,p.second,p.pan,0.26*(1-p.d/160)**1.3);
      heard=audible;
    }
    if(now-lastTraffic>=500){
      const stats=link.stats(),f=fleet?.stats();
      const n=stats.sentBytes+stats.receivedBytes+(f?.txBytes??0)+(f?.rxBytes??0);
      total=Math.max(0,Math.round((n-(room.lastBytes??n))*1000/Math.max(1,now-lastTraffic)));
      room.lastBytes=n;lastTraffic=now;
      game.traffic(total,links,bonus);
    }
  }
  return {book,status,embarkWith,escort,leave,progress,inviteUrl,reopen,
    close(){departing=true;leave();log?.close();}};
}
