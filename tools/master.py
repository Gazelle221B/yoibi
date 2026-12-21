"""Master the project's original local takes with FFmpeg. No network needed.

Usage: python tools/master.py PATH_TO_TAKES [song_or_call ...]
The game ships the final Ogg files. Building it never requires the raw takes.
"""
import json
import math
import pathlib
import subprocess
import sys

root = pathlib.Path(__file__).resolve().parents[1]
masters = pathlib.Path(sys.argv[1])
dest = root / "assets/songs"
dest.mkdir(exist_ok=True, parents=True)
cuts = json.loads((root / "tools/mix.json").read_text(encoding="utf-8"))

for i, take in enumerate(cuts["songs"] + cuts["calls"]):
    key, origin, start, duration = take
    if len(sys.argv) > 2 and key not in sys.argv[2:]:
        continue
    voice = i >= len(cuts["songs"])
    cmd = ["ffmpeg", "-nostdin", "-hide_banner", "-y", "-ss", str(start),
           "-i", str(masters / origin), "-map", "0:a:0", "-vn"]
    chain = ["highpass=f=82" if voice else "highpass=f=45"]
    # Tighten the two long pauses in the lookout's calls without changing pitch.
    # Times are relative to the selected take, after the initial seek.
    quiet = {"mend": (1.11, 1.51), "full": (1.06, 1.77)}.get(key)
    if quiet:
        chain += [f"aselect='not(between(t,{quiet[0]},{quiet[1]}))'", "asetpts=N/SR/TB"]
    if duration:
        assert 0 < duration < 60
        fade = 0.42 if key in ("red", "embers", "thread", "heave", "glass") else 1.05
        chain += [f"atrim=duration={duration}", "asetpts=PTS-STARTPTS",
                  "afade=t=in:st=0:d=0.035", f"afade=t=out:st={duration-fade:.3f}:d={fade:.3f}"]
    # Meter only the part we keep. One fixed gain preserves the ensemble's
    # dynamics and the gaps in the call and response. Catch transients at 4x.
    scan = chain + ["loudnorm=I=-16:TP=-2.5:LRA=11:print_format=json"]
    report = subprocess.run(cmd + ["-af", ",".join(scan), "-f", "null", "-"],
                            stderr=subprocess.PIPE, check=True).stderr
    levels = json.loads(report[report.rindex(b"{"):report.rindex(b"}")+1])
    gain = (-17.8 if voice else -16.0) - float(levels["input_i"])
    if not math.isfinite(gain) or abs(gain) > 24:
        raise ValueError(f"Check the input level of {key} ({gain} dB)")
    chain += [f"volume={gain:.3f}dB", "aresample=192000",
              "alimiter=limit=0.735:attack=5:release=95:level=false:latency=1", "aresample=48000"]
    credit = []
    if key in ("count", "dawn"):
        credit = ["-metadata", "artist=AI music generated with ACE Music",
                  "-metadata", "comment=ACE Music v1 Flash https://acemusic.ai"]
    elif key in ("sunk", "mend", "full", "morn"):
        credit = ["-metadata", "artist=Built with Fish Audio",
                  "-metadata", "comment=AI voice generated with Fish Audio Drama 3"]
    target = dest / (key + ".ogg")
    subprocess.run(cmd + ["-loglevel", "error", "-map_metadata", "-1", "-af", ",".join(chain),
                          "-ar", "48000", "-ac", "1" if voice else "2",
                          "-c:a", "libvorbis", "-q:a", "4", "-metadata", "album=YOIBI",
                          "-metadata", "title=" + key, *credit, str(target)], check=True)
    print(key, target.stat().st_size, flush=True)
