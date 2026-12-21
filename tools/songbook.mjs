// Read only the data section used by the compiled songbook. The music ZIP
// and the optional movie subtitles share those exact timed lines.
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { join } from 'node:path';

export const root = fileURLToPath(new URL('../',import.meta.url));

export async function songbook() {
  const source=await readFile(join(root,'src/songs.rs'),'utf8');
  const plan=JSON.parse(await readFile(join(root,'tools/mix.json'),'utf8')).songs;
  const names=source.split('pub const FILES:')[1].split('];')[0];
  const files=[...names.matchAll(/"([a-z]+)\.ogg"/g)].map(match=>match[1]);
  const parts=source.split('pub static LIST:')[1].split('pub const LENGTH:')[0].split(/^\s*Song \{/m).slice(1);
  if(parts.length!==14||plan.length!==14)throw Error('Unexpected song count');
  return parts.map((section,index)=>{
    const name=section.match(/name:\s*"([^"]+)"/)?.[1];
    const maker=section.match(/maker:\s*"([^"]+)"/)?.[1];
    const category=section.match(/category:\s*"([^"]+)"/)?.[1];
    const [id,,,seconds]=plan[index];
    if(!name || /[\\/:*?"<>|\r\n]/.test(name) || !category || !['MiniMax-Music3','ACE Music'].includes(maker) || files[index]!==id ||
      !Number.isFinite(seconds) || seconds<=0 || seconds>=60)throw Error('Inconsistent music data at '+index);
    const text=section.split('words: &[')[1].split(']')[0];
    const pattern=/\(\s*(\d+),\s*("(?:[^"\\]|\\.)*"),\s*("(?:[^"\\]|\\.)*"),?\s*\),?/g;
    const lyrics=[...text.matchAll(pattern)].map(m=>[+m[1],JSON.parse(m[2]),JSON.parse(m[3])]);
    if(text.replace(pattern,'').trim() || !lyrics.length || lyrics.some(([ms,a,b],i)=>
      ms<0 || ms>Math.round(seconds*1000) || (i>0&&ms<=lyrics[i-1][0]) || !!a!==!!b)) {
      throw Error('Check timed lyrics for '+name);
    }
    return {id,name,category,maker,seconds,index,lyrics};
  });
}

export function lrc(song,column) {
  const lines=['[al:宵火航路　YOIBI]','[ar:AI music generated with '+song.maker+']','[ti:'+song.name+']'];
  for(const row of song.lyrics) {
    const cs=Math.round(row[0]/10);
    const two=n=>String(n).padStart(2,'0');
    const stamp=two(Math.floor(cs/6000))+':'+two(Math.floor(cs/100)%60)+'.'+two(cs%100);
    lines.push('['+stamp+']'+row[column]);
  }
  return lines.join('\n')+'\n';
}
