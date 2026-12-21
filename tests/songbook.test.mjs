import test from 'node:test';
import assert from 'node:assert/strict';
import { songbook, lrc } from '../tools/songbook.mjs';
import { createHash } from 'node:crypto';
import { stat, mkdtemp, mkdir, copyFile, writeFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

test('songbook mirrors all 14 game files, excluding the 14 shorter crew cues',async()=>{
  const songs=await songbook();
  assert.equal(songs.length,14);
  assert.equal(new Set(songs.map(s=>s.name)).size,14);
  assert.equal(songs.slice(0,12).reduce((n,s)=>n+Math.round(s.seconds*1000),0),599920);
  for(const item of songs) {
    assert.ok((await stat(new URL('../assets/songs/'+item.id+'.ogg',import.meta.url))).size>1024);
    const primary=lrc(item,1), secondary=lrc(item,2);
    const marks=s=>s.match(/^\[\d{2}:\d{2}\.\d{2}\]/gm);
    assert.deepEqual(marks(primary),marks(secondary));
    assert.equal(marks(primary).length,item.lyrics.length);
    assert.equal(item.maker,item.index<12?'MiniMax-Music3':'ACE Music');
    assert.ok(primary.includes('[ar:AI music generated with '+item.maker+']'));
  }
});
test('movie cues and an instrumental break line up with the theme',async()=>{
  const theme=(await songbook())[3];
  assert.equal(theme.id,'thread');
  assert.deepEqual(theme.lyrics.at(-1),[49940,'','']);
  assert.match(lrc(theme,1),/\[00:12\.46\]名もなき島に/);
  assert.match(lrc(theme,2),/\[00:45\.60\]Bear this fire into your dawn/);
});

const originalLyrics=[
  [
    "heave",
    "d7e3e944e2542d5f10a6434c929f965d816f0228924968d65a99a8125339f40b",
    "e7de11dc6ef7ee49f785996db1b2eea0ddfc3a883a8a27b43170b6c641df72e9"
  ],
  [
    "home",
    "9f60a97ae048b342f74195f24b475f1496733724ff02a9f64cb3dc2b35575fd1",
    "ae41d33f3ab1c1a9166842a6108599ca09ab368fd2f42bce7424aad11ab58a6e"
  ],
  [
    "tavern",
    "8fd09359f922d98a57999c855c044b9e123a7cdce628022f55247ba79b7bfc65",
    "96e783ca174bf277852eb9e43d799c8a62ccf0b66a33c576dd2527c99654399d"
  ],
  [
    "thread",
    "6c1034bf5433ccf477f827161a98184cac5e72c46c855981fed1d5a3b4cb423d",
    "e13e0a1d46df406cdabe77d3530f04155c35e6ff34acd02db866082774b48223"
  ],
  [
    "gulls",
    "55c73f5333cef781c22392254ec4c7c473db1fd8ddc92315e4a796b7514a688c",
    "f58fa0f25beb2b8087f15f1be65b18d8a9477a31bc4d8e2cc69fed0619e4ea1a"
  ],
  [
    "hammer",
    "eee067981e8425a1554bb6e021f2718c02dde0c67894177f9eb9744730be37da",
    "db3c29bfe4538feef6188460f2e9689f4794a82057cfa152e4aaf8c752423a5a"
  ],
  [
    "embers",
    "151855e77e0d4ba6820e35d1fdf5ba49f602866888b6973dc196850a15ce38fa",
    "ccbd32e96861cd0aea9e16b967d0b987b8b4caafad0d18a1433a7a5b0eb00104"
  ],
  [
    "glass",
    "4ea7852d051519fa31444ce6b2239688bf4beb04f59dbe9b498f7374c1138319",
    "679c519dbdcf2c4c2a44b81bbf351768b93889a5f93d62d87afa0f3613846ba4"
  ],
  [
    "hush",
    "8f32e916397c80e26bd29c8535bf59cfadcedac65ff50cc6ee74a07abc267dfb",
    "599b0730fe6e52b3a44c8e315dda73a03f0445c978bea935cdd1d5707b090e3b"
  ],
  [
    "whale",
    "8c2860821afbe0f3a1dffcf712e1ded066d7cb6300a08deebd3921bbd181a3a1",
    "d7544ea4fca47a60275768c74dc4270277ad758ebc337bd16d8a7b25e49026e0"
  ],
  [
    "return",
    "4820613009a86bab6b3807dfb3a425c703a37d249daa9367415dbf635099fd51",
    "eb27ca4472bf2fbc6e384104f471c813293fe7dd39444fb4eb82705be10fb601"
  ],
  [
    "red",
    "9d7da4f84095d57b606e301bea333dd7c736638219be381e745fb3730041fc43",
    "a3a4dfbeab3202c59689be7219dc03aab2a44f30ceb25eb5a1c2a27eb5639e5c"
  ]
];
test('the first 12 tracks retain their released original and translated LRC bytes',async()=>{
  const songs=await songbook();
  assert.deepEqual(songs.slice(0,12).map(s=>[s.id,...[1,2].map(c=>createHash('sha256').update(lrc(s,c)).digest('hex'))]),originalLyrics);
});
test('ACE tracks include the vocal and instrumental in appended positions',async()=>{
  const songs=await songbook();
  assert.deepEqual(songs.slice(12).map(s=>s.id),['count','dawn']);
  assert.deepEqual(songs[13].lyrics,[[0,'','']]);
});

test('songbook reads model credits and instrumental cues and rejects missing attribution',async t=>{
  const dir=await mkdtemp(join(tmpdir(),'yoibi-songbook-'));
  t.after(()=>rm(dir,{recursive:true,force:true}));
  await mkdir(join(dir,'tools'));await mkdir(join(dir,'src'));
  await copyFile(new URL('../tools/songbook.mjs',import.meta.url),join(dir,'tools/songbook.mjs'));
  const {songbook:read}=await import(pathToFileURL(join(dir,'tools/songbook.mjs')));
  const ids=['heave','home','tavern','thread','gulls','hammer','embers','glass','hush','whale','return','red','count','dawn'];
  const source='pub const FILES: [&str; 14] = ['+ids.map(id=>JSON.stringify(id+'.ogg')).join(',')+'];\n'+
    'pub static LIST: [Song; 14] = [\n'+ids.map((id,i)=>'Song { name: "'+id+'", category: "folk", maker: "'+(i<12?'MiniMax-Music3':'ACE Music')+'", words: &[(0, "", "")], },').join('\n')+'\n];\npub const LENGTH: [f32;14] = [5.;14];';
  await writeFile(join(dir,'src/songs.rs'),source);
  await writeFile(join(dir,'tools/mix.json'),JSON.stringify({songs:ids.map(id=>[id,id+'.flac',0,5])}));
  const songs=await read();
  assert.equal(songs.length,14);
  assert.equal(songs[12].maker,'ACE Music');
  assert.equal(lrc(songs[13],1),'[al:宵火航路　YOIBI]\n[ar:AI music generated with ACE Music]\n[ti:dawn]\n[00:00.00]\n');
  await writeFile(join(dir,'src/songs.rs'),source.replace('maker: "ACE Music"','maker: "unknown"'));
  await assert.rejects(read(),/Inconsistent music data at 12/);
});
