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
    assert.equal(item.maker,'ACE Music');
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
    "e5beab0ee15cf75c33f15437b2f8af683fa621ee5f6cd5fd5540094265ae3eb2",
    "cd39e77a9fc61639740ee3c236ea8263bea02d8403a1b9657855481613a995b9"
  ],
  [
    "home",
    "e1208a4a3eb1f559facb566851e5236cb3ee49d8993fafd9b692fe897ff1bd60",
    "7947c6ebb3b9b5b138b0d65eba91275e74366b941bd7352be1b656c5308a621d"
  ],
  [
    "tavern",
    "5ac1a99fd8892c2e1bebe3decc99b2ca8e806fdf7e23c17b6b5397252d75a7b5",
    "c5e5497dd0d823aadd735c52cfeb809eeb7df5c93b30fcb95553e0f79d96ad6b"
  ],
  [
    "thread",
    "6d94954468ab5d618a36d058c44a892654bcc4b193ed1a0b7bf60f8770ca9c76",
    "5e1a7ae25ff5a0c234d626bb1cfc923e5d197c3ba12cf2b8c761026d5f333639"
  ],
  [
    "gulls",
    "5c1a84783b8663d12786d2b86120eadf290148e2029eb1adfa98fcb77a34fc36",
    "d3bb7a412bafab658223f4e7b6d89f9c1f546e6e93d6831ac553e287f7cc4864"
  ],
  [
    "hammer",
    "2de3382168cb15e80ab17bd5df5a39c6ad06eb8008b3e19362a77419b9ff36c0",
    "a29f6a148c1c7792c9e06a2bb8770306d921c462ddaa6ca4b3365e25671352cc"
  ],
  [
    "embers",
    "604242874d527baabc611b66b37fbaaaddb129f550355f3be55bbe37af65054f",
    "d9aeb272c5c48c899030254b64c4b93c93bac8312ceb1d6a52344e0f50ec7545"
  ],
  [
    "glass",
    "17a6363cb451153c36098cdac992586e344dcee3f9cd65f40cb6b8ff4f1154da",
    "ad35f370626d9307e99ef1de5b07859feb5704dbeff758b3c81c0d82e69e1e70"
  ],
  [
    "hush",
    "4927952e5607a08dfc28646db8354ae624f98e8d80e6736cf702f9115825aa6a",
    "5b7a6378459fae023aa683fd6462e005c1982b61de8aae5933f6216241600e8c"
  ],
  [
    "whale",
    "9ddd103a72e00d3d35c94da807715d4e302ee47e2cd80a2fa33f4eb1797ffc88",
    "0e1020b89f19f7df3728649561551663f36af0a473210c0161659f002512df69"
  ],
  [
    "return",
    "a9153d97c47f690629cf40be97c4024e4791c10a784cf2381f8a30eb2e08d1bc",
    "9ca0eb5c465dc62d329f0ba5cd3f1f2d5924ec1f1d5ccf4817f680a1d918d8e1"
  ],
  [
    "red",
    "de508d08337ea655ae364c163cf7c289c437c88e706a0c49183c37c3ff397099",
    "aee5bb6549886ad4ce0c36f91fe67052f50ff9d79ff120b42ab953932d4baaf6"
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
    'pub static LIST: [Song; 14] = [\n'+ids.map((id,i)=>'Song { name: "'+id+'", category: "folk", maker: "ACE Music", words: &[(0, "", "")], },').join('\n')+'\n];\npub const LENGTH: [f32;14] = [5.;14];';
  await writeFile(join(dir,'src/songs.rs'),source);
  await writeFile(join(dir,'tools/mix.json'),JSON.stringify({songs:ids.map(id=>[id,id+'.flac',0,5])}));
  const songs=await read();
  assert.equal(songs.length,14);
  assert.equal(songs[12].maker,'ACE Music');
  assert.equal(lrc(songs[13],1),'[al:宵火航路　YOIBI]\n[ar:AI music generated with ACE Music]\n[ti:dawn]\n[00:00.00]\n');
  await writeFile(join(dir,'src/songs.rs'),source.replace('maker: "ACE Music"','maker: "unknown"'));
  await assert.rejects(read(),/Inconsistent music data at 0/);
});
