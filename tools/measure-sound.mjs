// Measure the encoded game files. This reads no source takes or microphone.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFile, readdir } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { root, songbook } from './songbook.mjs';

const dir = resolve(process.argv[2] ?? join(root, 'assets/songs'));
const songs = await songbook();
const { calls } = JSON.parse(await readFile(join(root, 'tools/mix.json'), 'utf8'));
const entries = [...songs, ...calls.map(([id]) => ({ id }))];
assert.deepEqual((await readdir(dir)).filter(x => x.endsWith('.ogg')).sort(),
  entries.map(e => e.id + '.ogg').sort(), 'Game audio inventory differs from the songbook and mix plan');

function run(command, args) {
  const result = spawnSync(command, args, { windowsHide:true, encoding:'utf8' });
  if (result.error) throw result.error;
  if (result.status) throw Error(command + ' failed: ' + result.stderr.slice(-500));
  return result;
}

const files = [];
for (const { id, seconds, lyrics } of entries) {
  const name = id + '.ogg', path = join(dir, name);
  const bytes = await readFile(path);
  const { streams } = JSON.parse(run('ffprobe', ['-v','error','-of','json','-show_entries',
    'stream=codec_name,channels,sample_rate,time_base,duration_ts',path]).stdout);
  assert.equal(streams.length, 1, name);
  const [{ codec_name:codec, channels, sample_rate:hz, time_base:unit, duration_ts:frames }] = streams;
  const song = seconds !== undefined;
  assert.deepEqual([codec,channels,+hz,unit], ['vorbis',song ? 2 : 1,48000,'1/48000'], name);
  assert.ok(Number.isSafeInteger(frames) && frames > 0, name);
  if (song) {
    assert.equal(frames, Math.round(seconds * hz), name);
    assert.ok(lyrics.every(([ms]) => ms >= 0 && ms * hz < frames * 1000), name);
  }
  // loudnorm reports the input and its hypothetical output. Only the input
  // fields describe the Ogg as played. The filtered audio is discarded.
  const log = run('ffmpeg', ['-nostdin','-hide_banner','-nostats','-i',path,'-af',
    'loudnorm=I=-16:TP=-2.5:LRA=11:print_format=json','-f','null','-']).stderr;
  const stats = JSON.parse(log.slice(log.lastIndexOf('{'), log.lastIndexOf('}') + 1));
  const lufs = +stats.input_i, truePeakDbtp = +stats.input_tp;
  assert.ok(Number.isFinite(lufs) && Number.isFinite(truePeakDbtp), name);
  files.push({name, group:song?'song':'call', channels, frames, bytes:bytes.length,
    lufs, truePeakDbtp, lyricMarkers:lyrics?.length,
    sha256:createHash('sha256').update(bytes).digest('hex')});
}
const version = run('ffmpeg',['-version']).stdout.split(/\s+/)[2];
console.log(JSON.stringify({ffmpeg:version, sampleRate:48000, codec:'Vorbis', files}, null, 2));
