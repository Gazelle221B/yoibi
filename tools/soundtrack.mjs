// Export a listening copy. Only Vorbis comments change. Fail if decoded
// samples, track order or lyrics do not match the files used by the game.
import { mkdir, copyFile, writeFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { spawnSync } from 'node:child_process';
import { lrc, root, songbook } from './songbook.mjs';

const folder=process.argv[2];
if(!folder || process.argv.length!==3)throw Error('Pass a new destination directory');
const output=resolve(folder);
const album='宵火航路　YOIBI';
const credit='AI music generated with MiniMax-Music3 and ACE Music https://acemusic.ai';
const utf8={flag:'wx',encoding:'utf8'};
function run(args) {
  const proc=spawnSync('ffmpeg',['-nostdin','-v','error','-n',...args],
    {encoding:'utf8',windowsHide:true});
  if(proc.error)throw proc.error;
  if(proc.status!==0)throw Error(proc.stderr || 'FFmpeg exited with '+proc.status);
  return proc.stdout.trim();
}
const digest=path=>run(['-i',path,'-map','0:a:0','-c:a','pcm_f32le','-f','hash','-hash','sha256','pipe:1']);
const tracks=await songbook();
await mkdir(output);
await mkdir(join(output,'translations'));
await copyFile(join(root,'docs/media/yoibi.webp'),join(output,'cover.webp'));
const playlist=['#EXTM3U','#PLAYLIST:'+album+' / '+credit];
const guide=[
  album,'',credit,
  '全'+tracks.length+'曲をゲームの歌本と同じ順で収録しました。歌唱と伴奏は本作用に MiniMax-Music3 と ACE Music で AI 生成しました。',
  'ゲームと同じ Ogg Vorbis 音声です。音源には曲名と曲順、生成モデルのクレジットを付けています。',
  '「YOIBI.m3u8」を開くと順に再生できます。歌詞表示に対応するプレーヤーでは同名の LRC が原語の歌詞です。',
  '日本語の曲には英訳、英語の曲には和訳が translations にあります。間奏には歌詞のない時間があります。',
  '',
  'The songs and instrumental were AI-generated for this game with MiniMax-Music3 and ACE Music.',
  'The audio matches the game. Open YOIBI.m3u8 for album order. Timed original lyrics are beside each track.',
  'The translations folder has the second lyric line from the in-game songbook.',
  '',
  'ACE Music https://acemusic.ai',
  'Built with Fish Audio. The in-game lookout cues use Fish Audio Drama 3. Voice cues are not included in this music album.',
  'https://github.com/Gazelle221B/yoibi',
  'https://huggingface.co/ACE-Music/ACE-Music-V1-Flash/blob/main/LICENSE',
  'https://huggingface.co/fishaudio/drama-3/blob/main/LICENSE',
  'https://huggingface.co/MiniMaxAI/MiniMax-Music3/blob/main/LICENSE',
  '',
];
for(const entry of tracks) {
  const {name,id,seconds,index,category,maker}=entry;
  const trackCredit='AI music generated with '+maker+(maker==='ACE Music'?' https://acemusic.ai':'');
  const order=String(index+1).padStart(2,'0');
  const stem=order+' '+name;
  const original=join(root,'assets/songs',id+'.ogg');
  const path=join(output,stem+'.ogg');
  run(['-i',original,'-map','0:a:0','-c:a','copy','-map_metadata','-1',
    '-metadata:s:a:0','title='+name,'-metadata:s:a:0','album='+album,
    '-metadata:s:a:0','artist='+trackCredit,'-metadata:s:a:0','track='+(index+1)+'/'+tracks.length,
    '-metadata:s:a:0','genre=Game Soundtrack','-metadata:s:a:0','comment='+category+' / '+trackCredit,path]);
  const source=digest(original);
  if(!/^SHA256=[a-f0-9]{64}$/.test(source) || source!==digest(path))
    throw Error('Decoded samples changed for '+name);
  await writeFile(join(output,stem+'.lrc'),lrc(entry,1),utf8);
  await writeFile(join(output,'translations',stem+'.lrc'),lrc(entry,2),utf8);
  playlist.push('#EXTINF:'+seconds+','+name,stem+'.ogg');
  guide.push(stem+'　'+category+'　'+seconds.toFixed(2)+' s　'+trackCredit);
  console.log(order,id,source);
}
await writeFile(join(output,'README.txt'),guide.join('\r\n')+'\r\n',utf8);
await writeFile(join(output,'YOIBI.m3u8'),playlist.join('\n')+'\n',utf8);
