import test from 'node:test';
import assert from 'node:assert/strict';
import { songbook, lrc } from '../tools/songbook.mjs';
import { stat } from 'node:fs/promises';

test('songbook mirrors all 12 game files, not the 10 shorter crew cues',async()=>{
  const songs=await songbook();
  assert.equal(songs.length,12);
  assert.equal(new Set(songs.map(s=>s.name)).size,12);
  assert.equal(songs.reduce((n,s)=>n+Math.round(s.seconds*1000),0),599920);
  for(const item of songs) {
    assert.ok((await stat(new URL('../assets/songs/'+item.id+'.ogg',import.meta.url))).size>1024);
    const primary=lrc(item,1), secondary=lrc(item,2);
    const marks=s=>s.match(/^\[\d{2}:\d{2}\.\d{2}\]/gm);
    assert.deepEqual(marks(primary),marks(secondary));
    assert.equal(marks(primary).length,item.lyrics.length);
    assert.match(primary,/MiniMax-Music3/);
  }
});
test('movie cues and an instrumental break line up with the theme',async()=>{
  const theme=(await songbook())[3];
  assert.equal(theme.id,'thread');
  assert.deepEqual(theme.lyrics.at(-1),[49940,'','']);
  assert.match(lrc(theme,1),/\[00:12\.46\]名もなき島に/);
  assert.match(lrc(theme,2),/\[00:45\.60\]Bear this fire into your dawn/);
});
