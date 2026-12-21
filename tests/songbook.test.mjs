import test from 'node:test';
import assert from 'node:assert/strict';
import { songbook, lrc } from '../tools/songbook.mjs';
import { createHash } from 'node:crypto';
import { stat, mkdtemp, mkdir, copyFile, writeFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

test('songbook mirrors all 15 game files, excluding the 14 shorter crew cues',async()=>{
  const songs=await songbook();
  assert.equal(songs.length,15);
  assert.equal(new Set(songs.map(s=>s.name)).size,15);
  assert.equal(songs.slice(0,12).reduce((n,s)=>n+Math.round(s.seconds*1000),0),587220);
  for(const item of songs) {
    assert.ok((await stat(new URL('../assets/songs/'+item.id+'.ogg',import.meta.url))).size>1024);
    const primary=lrc(item,1), secondary=lrc(item,2);
    const marks=s=>s.match(/^\[\d{2}:\d{2}\.\d{2}\]/gm);
    assert.deepEqual(marks(primary),marks(secondary));
    assert.equal(marks(primary).length,item.lyrics.length);
    assert.equal(item.maker,'ACE Music');
    assert.ok(primary.includes('[ar:AI music generated with '+item.maker+']'));
  }
});
test('movie cues and an instrumental break line up with the theme',async()=>{
  const theme=(await songbook())[3];
  assert.equal(theme.id,'thread');
  assert.deepEqual(theme.lyrics.at(-1),[42518,'','']);
  assert.match(lrc(theme,1),/\[00:03\.31\]名もなき島に/);
  assert.match(lrc(theme,2),/\[00:38\.81\]Bear this fire into your dawn/);
});

const originalLyrics=[
  [
    "heave",
    "6d6cfdb2470cb4e60c65ae9e9b3f4eadd3cf2fbab5bc77e0f715aac5ae07fc2c",
    "e75cbc128c051801af40b5fe32e33983553f369a254a570554f2053cb62c8f00"
  ],
  [
    "home",
    "724209c2bb71179d6f221dc4aef2e1994c8f15bb37bad2a53a3e98f56b23718e",
    "8ae457b69e040087f33a6dcd21aa8868860157c9a25dbc8324290bad970356dd"
  ],
  [
    "tavern",
    "4564589c3623472d3a532eb961b274ecd2da57677892ad1b66608ea787bd1f7d",
    "f5bde38713d38c199814370e9b2d4d25d7e7f59b95dea1a38cf9f8336db2874a"
  ],
  [
    "thread",
    "ec216224a3f831ab8e72d3cc9347a197faddd4f43cc1d4e137f27cf8f172e54a",
    "dba33bdeead9faefdf6fb2bd7d26c4cede84179bfdac5dd7881ee1505f0dfd1b"
  ],
  [
    "gulls",
    "6ec0217408d7241660fb80c1dd13be1a50cb2899284be3d076f28d21667d2fa9",
    "61e261702dc4631358a31f89acfe88a4ea64748a9db28f8f888d0c9bc3273028"
  ],
  [
    "hammer",
    "00b665eb5cacbff98a997b38ec9bbcc169bc3723da087d87186cc8171fc65cec",
    "bf6d013f11411eec2f0fe757bdbbae22293b6bf07cae37df2c468823f5362615"
  ],
  [
    "embers",
    "278085f6607c5f5a0df3e0aaa1440abc25ab2599d52fce0459b14a9732692526",
    "5d8c86153343aeb320274b72aba599d544a9210144768f1e8972768461e7b0ee"
  ],
  [
    "glass",
    "7a16f86325a1e4eb847a3f7f38984f37671cd331640d65f909f93e24114838d7",
    "0536ba367192ad8133ac909c0615d9988b06b4050ace38067d62631b589950cd"
  ],
  [
    "hush",
    "651d7db53ded49633943964af6d0ccd054fc7893fe1f5df42900ba552e1eb22d",
    "13ceb822fe03c327863d24e9dceacb8fe7d7ca9c28f09e2343994e2bfdc567f1"
  ],
  [
    "whale",
    "9c5c5e2fc571053998adbdd69eb15ddccbee8c520479005e708d5ad50b099637",
    "8c66df2ac1142f3677f5af300afac6ebdc45b51402a0b22ae01af52e420cf362"
  ],
  [
    "return",
    "47b3ad7866640f93beeb75692501fb040218c6a92c8c046aa728b03f2800cf37",
    "686542c1d9c10561c03619813084612ae0419f8f5dbba6ee8789a005a7168e0b"
  ],
  [
    "red",
    "0c3559a33b163113456490b250b794e8c450fc4f485804a1d94f8dcf73a80fa3",
    "50e7a7ddbd5e28e6f01db7961697e230ca4021dc62577b015350b9c8b4bf2152"
  ]
];
test('the first 12 tracks keep their recast original and translated LRC bytes',async()=>{
  const songs=await songbook();
  assert.deepEqual(songs.slice(0,12).map(s=>[s.id,...[1,2].map(c=>createHash('sha256').update(lrc(s,c)).digest('hex'))]),originalLyrics);
});
test('ACE tracks include the vocal and instrumental in appended positions',async()=>{
  const songs=await songbook();
  assert.deepEqual(songs.slice(12).map(s=>s.id),['count','dawn','capstan']);
  assert.deepEqual(songs[13].lyrics,[[0,'','']]);
});

test('songbook reads model credits and instrumental cues and rejects missing attribution',async t=>{
  const dir=await mkdtemp(join(tmpdir(),'yoibi-songbook-'));
  t.after(()=>rm(dir,{recursive:true,force:true}));
  await mkdir(join(dir,'tools'));await mkdir(join(dir,'src'));
  await copyFile(new URL('../tools/songbook.mjs',import.meta.url),join(dir,'tools/songbook.mjs'));
  const {songbook:read}=await import(pathToFileURL(join(dir,'tools/songbook.mjs')));
  const ids=['heave','home','tavern','thread','gulls','hammer','embers','glass','hush','whale','return','red','count','dawn','capstan'];
  const source='pub const FILES: [&str; 15] = ['+ids.map(id=>JSON.stringify(id+'.ogg')).join(',')+'];\n'+
    'pub static LIST: [Song; 15] = [\n'+ids.map((id,i)=>'Song { name: "'+id+'", category: "folk", maker: "ACE Music", words: &[(0, "", "")], },').join('\n')+'\n];\npub const LENGTH: [f32;15] = [5.;15];';
  await writeFile(join(dir,'src/songs.rs'),source);
  await writeFile(join(dir,'tools/mix.json'),JSON.stringify({songs:ids.map(id=>[id,id+'.flac',0,5])}));
  const songs=await read();
  assert.equal(songs.length,15);
  assert.equal(songs[12].maker,'ACE Music');
  assert.equal(lrc(songs[13],1),'[al:宵火航路　YOIBI]\n[ar:AI music generated with ACE Music]\n[ti:dawn]\n[00:00.00]\n');
  await writeFile(join(dir,'src/songs.rs'),source.replace('maker: "ACE Music"','maker: "unknown"'));
  await assert.rejects(read(),/Inconsistent music data at 0/);
});
