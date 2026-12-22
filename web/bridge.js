import * as wasm from './pkg/yoibi.js';
import { enableAudio } from './audio.js';
import { voyageSlot } from './checkpoint.js';
import { wharf } from './wharf.js';
const $ = id => document.getElementById(id);
const canvas = $('sea'), progress = $('progress'), loadScreen = $('loading');
const prefs = new URLSearchParams(location.search);
const testing=prefs.has('instrument');
const turn = () => new Promise(resolve=>requestAnimationFrame(resolve));
const SAVE='yoibi.voyage.4';
const buffer = bytes => btoa(String.fromCharCode(...bytes));
const unpack = data => Uint8Array.from(atob(data),v=>v.charCodeAt(0));
// The optional pak of bought ships. Only a build that carries one names it in the page, so a
// build without it never asks for it, and a pak that cannot be fetched leaves the procedural ships.
function extraShips(){
  const file=document.querySelector('meta[name="yoibi-extra"]')?.content;
  if(!file)return Promise.resolve(undefined);
  return fetch('./assets/'+file).then(r=>r.ok?r.arrayBuffer():Promise.reject(Error('HTTP '+r.status)))
    .then(b=>new Uint8Array(b)).catch(e=>{console.warn('Extra ships unavailable',e);return undefined;});
}
let lost=false;
function failure(error){
  if(lost)return;
  lost=true;loadScreen.hidden=false;
  progress.textContent='航海の準備ができませんでした。\n'+String(error?.message??error).slice(0,310);
  $('retry').hidden=false;
  console.error(error);
}
$('retry').onclick=()=>location.reload();
function size(){
  const ratio=Math.min(devicePixelRatio,Math.sqrt(3840*2160/(innerWidth*innerHeight)));
  const cap=Number(prefs.get('height'));
  const k=cap>0?Math.min(ratio,Math.max(270,cap)/innerHeight):ratio;
  const w=Math.max(1,Math.round(innerWidth*k)), h=Math.max(1,Math.round(innerHeight*k));
  if (canvas.width!==w||canvas.height!==h){canvas.width=w;canvas.height=h;}
  return [w,h];
}
function art(game){
  const surface=document.createElement('canvas');
  surface.width=surface.height=1024;
  const ctx=surface.getContext('2d',{willReadFrequently:true,alpha:false});
  function send(n,src){
    ctx.drawImage(src,0,0,1024,1024);
    const data=ctx.getImageData(0,0,1024,1024).data;
    game.paint(n,new Uint8Array(data.buffer));
  }
  const backup=[];
  async function paintings(){
    for(const [id,name]of ['inn','stamp','flight'].entries()){
      const img=new Image();
      img.src='./assets/plates/'+name+'.png';
      try{await img.decode();backup[id]=img;send(id,img);if(id===1)send(3,img);}
      catch{console.warn('Painting unavailable',name);}
      await turn();
    }
  }
  const reel=document.createElement('video');
  reel.preload='none';reel.muted=true;reel.playsInline=true;reel.disablePictureInPicture=true;
  let last=-1,prev=-1,song=-1,opened=false;
  let painted=0;
  // Decode at film cadence only while this painting is in the viewport.
  function frame(flags){
    if((flags&32)===0 || (flags&64)===0){
      if(opened){reel.pause();opened=false;last=prev=song=-1;if(backup[1])send(3,backup[1]);}
      return;
    }
    const p=game.position(),time=p[12];
    if(p[11]<0 || time>=5.16){reel.pause();song=-1;return;}
    if(!opened||song!==p[11]||time+0.1<prev){
      opened=true;song=p[11];
      if(!reel.hasAttribute('src'))reel.src='./assets/plates/book.mp4';
      reel.currentTime=time;last=-1;
      reel.play().catch(()=>{if(backup[1])send(3,backup[1]);});
    }
    prev=time;
    if(reel.readyState>=2){
      const n=Math.floor(reel.currentTime*12);
      if(n!==last){last=n;send(3,reel);painted++;}
    }
  }
  return {paintings,frame,count:()=>painted};
}
async function play(){
  const invitation=location.hash.startsWith('#yoibi=')?location.hash:'';
  if(invitation)history.replaceState(null,'',location.pathname+location.search);
  if(!crossOriginIsolated)throw Error('COOP と COEP が有効な配信先で開いてください。');
  if(!navigator.gpu)throw Error('WebGPU が必要です。ハードウェアアクセラレーションを有効にした Chrome または Edge で開いてください。');
  size();
  const seed=Number.isInteger(Number(prefs.get('seed')))&&prefs.has('seed')?Number(prefs.get('seed'))>>>0:2026;
  progress.textContent='風を読んでいます';
  const ships=extraShips();
  const program=await wasm.default();
  const workers=Math.max(2,Math.min(8,(navigator.hardwareConcurrency??6)-2,Number(prefs.get('workers'))||8));
  await wasm.initThreadPool(Math.floor(workers));
  progress.textContent='島を削り、船を組んでいます';
  const shipyard=new wasm.Shipyard(workers,await ships);
  while(!shipyard.ready())await turn();
  progress.textContent='帆に風を受けています';
  await turn();
  const game=await shipyard.launch(canvas,seed);
  let resumed=false;
  // Invitations can be opened over a long-running solo save. Restore first
  // and park that exact world when the crew handshake starts.
  const slot=await voyageSlot(SAVE+(prefs.has('seed')?'.'+seed:'')+(prefs.has('fresh')?'.fresh':''),s=>game.show(s));
  try{
    const save=slot.read();
    if(!prefs.has('fresh')&&save){
      if(save.length<15000)resumed=game.resume(unpack(save));
      if(!resumed)throw Error('Invalid save');
    }
  }catch{slot.protect();game.show('以前の航海を読み込めないため、上書きせずに出航します');}
  let speaker,opening=false;
  const inviteButton=$('startSound').parentElement;
  function audio(){
    if(speaker?.state==='running'||opening)return;
    opening=true;
    enableAudio(wasm,program.memory).then(a=>{speaker=a;inviteButton.hidden=true;})
      .catch(e=>{inviteButton.hidden=false;console.warn('Playback unavailable',e);})
      .finally(()=>{opening=false;});
  }
  $('startSound').onclick=()=>{audio();canvas.focus();};
  const dock=await wharf(game,audio);
  const artbook=art(game);
  const save=()=>{
    const data=game.save();
    if(data.length&&!slot.write(buffer(data)))game.show('保存できません。以前の記録を保持します');
  };
  const resize=()=>game.resize(...size());
  addEventListener('resize',resize);
  let watch, last=performance.now(),n=0,quiet=0,backgroundSteps=0;
  function step(now,background){
    const dt=Math.max(0,Math.min((now-last)*0.001,0.25));
    last=now;
    const flags=background?game.underway(dt):game.frame(dt,dock.isOpen());
    if(flags&1)save();
    if(flags&4){save();dock.open('journal');}
    dock.step(now,flags);
    return {dt,flags};
  }
  function visibility(){
    last=performance.now();
    if(!document.hidden){watch?.postMessage('stop');return;}
    game.loose();save();
    if(dock.audit().role==='solo')return;
    if(!watch){
      watch=new Worker('./watch.js');
      watch.onmessage=()=>{
        try{
          if(!lost&&document.hidden){
            step(performance.now(),true);backgroundSteps++;
          }
        }catch(e){failure(e);}
        finally{watch?.postMessage('ack');}
      };
    }
    watch.postMessage('start');
  }
  addEventListener('pagehide',()=>{save();dock.course.close();speaker?.close();slot.close();watch?.terminate();watch=null;});
  addEventListener('pageshow',e=>{if(e.persisted)location.reload();});
  document.addEventListener('visibilitychange',visibility);
  addEventListener('blur',()=>game.loose());
  for(const name of ['keydown','keyup'])addEventListener(name,event=>{
    if(dock.isOpen()||event.isComposing||event.metaKey||event.ctrlKey||event.altKey)return;
    if(event.target===ace && (event.code==='Enter'||event.code==='Tab'))return;
    const down=event.type==='keydown';
    if(down)audio();
    if(event.repeat){event.preventDefault();return;}
    if(game.key(event.code,down))event.preventDefault();
  });
  canvas.addEventListener('contextmenu',e=>e.preventDefault());
  let touchId=-1,lastXY=[0,0],menu=false;
  function point(e,press=false){
    if(!menu)return false;
    const rect=canvas.getBoundingClientRect();
    if(!rect.width||!rect.height)return true;
    const hit=game.pointer((e.clientX-rect.left)/rect.width,(e.clientY-rect.top)/rect.height,press);
    canvas.style.cursor=hit===3?'pointer':'default';
    return Boolean(hit);
  }
  canvas.addEventListener('pointerdown',e=>{
    if(dock.isOpen())return;
    audio();canvas.focus({preventScroll:true});canvas.setPointerCapture(e.pointerId);
    if(point(e,e.button===0)){e.preventDefault();return;}
    if(e.pointerType==='touch'){touchId=e.pointerId;lastXY=[e.clientX,e.clientY];}
    else game.key('Mouse'+e.button,true);
  });
  for(const type of ['pointerup','pointercancel'])canvas.addEventListener(type,e=>{
    if(e.pointerType==='touch'&&e.pointerId===touchId)touchId=-1;
    else if(type==='pointerup')game.key('Mouse'+e.button,false);
    else game.loose();
  });
  canvas.addEventListener('pointermove',e=>{
    if(dock.isOpen()||point(e))return;
    if(e.pointerType==='touch'){
      if(e.pointerId!==touchId)return;
      game.look(e.clientX-lastXY[0],e.clientY-lastXY[1]);lastXY=[e.clientX,e.clientY];
    }else game.look(e.movementX,e.movementY);
  });
  canvas.addEventListener('wheel',e=>{e.preventDefault();game.scroll(Math.sign(e.deltaY));},{passive:false});
  const touch=matchMedia('(pointer: coarse)').matches;
  if(touch){
    const bar=$('touch');
    bar.hidden=false;
    const safe=()=>{
      if(!bar.hidden)game.controls((innerHeight-bar.getBoundingClientRect().top)/Math.max(1,innerHeight));
    };
    safe();
    new ResizeObserver(safe).observe(bar);
    addEventListener('resize',safe);
    for(const b of $('touch').querySelectorAll('button')){
      b.onpointerdown=e=>{e.preventDefault();audio();b.setPointerCapture(e.pointerId);game.key(b.dataset.key,true);};
      b.onpointerup=b.onpointercancel=()=>game.key(b.dataset.key,false);
    }
  }
  function tap(code){game.key(code,true);game.key(code,false);}
  if(!resumed&&matchMedia('(prefers-reduced-motion: reduce)').matches)tap('F8');
  if(testing){
    // Read-only measurements. Never expose DIDs, invites or raw state packets.
    Object.defineProperty(window,'observeYoibi',{value:()=>({
      frame:n,backgroundSteps,position:[...game.position()],metrics:[...game.readout()],page:game.page(),
      adapter:game.adapter(),sound:game.audio(),output:speaker?.state??'waiting',
      movieFrames:artbook.count(),network:dock.audit(),resumed,isolated:crossOriginIsolated,
      width:canvas.width,height:canvas.height,
    })});
  }
  const credit=$('musicCredit'), ace=$('ace');
  let creditFlags=0;
  function loop(now){
    if(lost)return;
    try {
      if(n>0&&document.hidden){requestAnimationFrame(loop);return;}
      const {dt,flags}=step(now,false);
      if(menu!==Boolean(flags&256)){
        menu=Boolean(flags&256);
        canvas.style.cursor=menu?'default':'crosshair';
        if(touch)$('touch').hidden=menu;
      }
      // Bit 5 marks the songbook; every song is credited to ACE Music.
      if(creditFlags !== (flags & 32)){
        creditFlags=flags & 32;
        credit.hidden=!(flags&32);
      }
      artbook.frame(flags);
      if(n===0){
        loadScreen.hidden=true;canvas.focus({preventScroll:true});
        if(invitation)dock.connect(invitation).then(()=>{if(document.hidden)visibility();});
        else if(resumed&&performance.getEntriesByType('navigation')[0]?.type==='reload')dock.course.reopen().catch(e=>game.show(e.message));
        artbook.paintings().catch(console.warn);
      }
      quiet+=dt;
      if(quiet>0.65&&!speaker&&!opening&&!(flags&128)){
        inviteButton.hidden=quiet>8.0 || dock.isOpen();
      }
      n++;
      requestAnimationFrame(loop);
    }catch(e){failure(e);}
  }
  requestAnimationFrame(loop);
}
play().catch(failure);
