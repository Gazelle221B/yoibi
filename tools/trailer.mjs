// A 3,120-frame voyage. Every shot is the native renderer, including the two
// menu inserts. The score is built by crates/sound/examples/overture.rs.
// Usage: node tools/trailer.mjs <new-output-dir> <path/to/yoibi.exe> <mix.wav>
// Append --proof to render small individual frames without encoding a movie.
import { mkdir, writeFile, stat } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { root, songbook } from './songbook.mjs';
import { spawnSync } from 'node:child_process';
const [folder, bin, track, flag] = process.argv.slice(2);
if (!folder || !bin || !track || (flag && flag !== '--proof')) {
  throw Error('Expected output folder, native program and stereo WAV, optionally --proof');
}
const proof = flag === '--proof';
const dir=resolve(folder), exe=resolve(bin), audio=resolve(track);
const fps=60;
const shots=[
  [0,    'title',  '--hud --zoom 1.14 --zoom-to 1.00'],
  [264,  'book',   '--tick 110 --orbit 1.05 --arc -0.87 --tilt 0.12 --zoom 1.06 --zoom-to 0.49'],
  [546,  'bow',    '--tick 320 --arc 0.18'],
  [748,  'orbit',  '--watch 2 --tick 665 --orbit -0.85 --arc 0.81 --tilt -0.13'],
  [924,  'aerial', '--tick 76 --zoom 0.86 --zoom-to 0.58'],
  [1126, 'tavern', '--hud'],
  [1293, 'lamp',   '--tick 1846 --hud --orbit -0.86 --arc 0.36 --zoom 1.14'],
  [1482, 'port',   '--watch 4 --tick 4665 --arc 0.28'],
  [1665, 'chart',  '--hud --tick 2740 --watch 4'],
  [1836, 'battle', '--tick 206 --orbit -0.23 --arc -1.15 --tilt 0.045'],
  [2035, 'prize',  '--hud --tick 652'],
  [2190, 'fleet',  '--shot 1 --festival-age 2.3 --warmup 80'],
  [2369, 'fleet',  '--shot 2 --festival-age 3.6 --ripple 0 --warmup 80'],
  [2552, 'fleet',  '--shot 3 --festival-age 4.4 --ripple 3.05 --warmup 80 --hud'],
  [2736, 'home',   '--tick 4786 --watch 5 --orbit 2.91 --arc -0.49 --tilt 0.02 --zoom 1.45 --zoom-to 0.96'],
  [2997, 'title',  '--tick 5090 --watch 6 --dawn-age 1200 --hud --zoom 1.24 --zoom-to 1.08'],
];
function run(program,args,cwd=root){
  const result=spawnSync(program,args.map(String),{cwd,stdio:'inherit',windowsHide:true});
  if (result.error) throw result.error;
  if (result.status!==0) throw Error(program+' exited with '+result.status);
}
// Keep subtitles optional. Reuse the exact Japanese and English timed text
// presented in the songbook, so edits cannot leave two sets of lyrics behind.
async function subtitles(dir) {
  const theme=(await songbook()).find(song=>song.id==='thread');
  const rows=theme?.lyrics??[];
  if (rows.length!==9 || rows[0][0]!==12460 || rows.at(-1)[0]!==49940) {
    throw Error('Please align the edit with the current theme vocal markers.');
  }
  const time=ms=>new Date(+ms).toISOString().slice(11,23).replace('.',',');
  for (const [column,language] of [[1,'jpn'],[2,'eng']]) {
    const text=rows.slice(0,-1).map((line,i)=>[
      i+1, time(line[0])+' --> '+time(rows[i+1][0]),line[column],'',
    ].join('\n')).join('\n');
    await writeFile(join(dir, language+'.srt'),text,{flag:'wx'});
  }
}
await stat(exe);
if(!proof)await stat(audio);
await mkdir(dir);
await subtitles(dir);
const list=[];
for (const [i,[frame, scene, options]] of shots.entries()) {
  const frames=(shots[i+1]?.[0]??3120)-frame;
  const name=String(i+1).padStart(2,'0')+'-'+scene;
  const target=join(dir,name+(proof?'.png':'.mp4'));
  const args=['--scene',scene,'--seed',2026,'--width',proof?768:1920,'--height',proof?432:1080,
    '--fps',fps,'--song',4,'--song-seconds',frame/fps,'--frames',proof?1:frames,
    ...options.split(' '), ...(proof?['--capture',target]:['--film',target,'--crf',13])];
  run(exe,args);
  list.push("file '"+name+".mp4'");
}
if(!proof){
  await writeFile(join(dir,'shots.txt'),list.join('\n')+'\n',{flag:'wx'});
  run('ffmpeg',['-nostdin','-hide_banner','-loglevel','warning','-n','-f','concat','-safe','1','-i','shots.txt',
    '-i',audio,'-i','jpn.srt','-i','eng.srt','-map','0:v:0','-map','1:a:0','-map','2:0','-map','3:0',
    '-map_metadata','-1','-metadata','title=宵火航路 | YOIBI','-c:s','mov_text',
    '-metadata','artist=YOIBI / AI music by ACE Music / crew calls by Fish Audio Drama 3 (Built with Fish Audio)',
    '-metadata','comment=Original game footage. AI vocals and accompaniment by ACE Music v1 Flash. Crew calls by Fish Audio Drama 3 (Built with Fish Audio). Illustrations by Ming-Image-0.2-Design.',
    '-metadata:s:s:0','language=jpn','-metadata:s:s:1','language=eng',
    '-disposition:s:0','0','-disposition:s:1','0',
    '-vf','fade=t=in:st=0:d=0.4,fade=t=out:st=51.36:d=0.64',
    '-c:v','libx264','-preset','slow','-threads','10','-crf','18','-maxrate','14M','-bufsize','21M',
    '-colorspace','bt709','-color_primaries','bt709','-color_trc','bt709','-c:a','aac','-b:a','256k','-ar','48000','-af','volume=-0.8dB',
    '-t','52','-movflags','+faststart','yoibi.mp4'],dir);
  run('ffprobe',['-v','error','-show_entries','stream=codec_name,width,height,nb_frames,avg_frame_rate,duration,sample_rate,channels','yoibi.mp4'],dir);
}
