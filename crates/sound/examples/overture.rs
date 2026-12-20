//! Renders the 52 second trailer mix of 宵火航路 to a 48 kHz stereo WAV, offline and the same on
//! every run: `cargo run -p sound --release --example overture -- <out.wav>`.
//!
//! The theme song plays whole from the first frame. Sea, ship, bells, horns and guns come from the
//! game's own mixer, cut to the picture and kept under the song; nobody speaks once it is sung.
//! Nothing is played back, and a file that already exists is never replaced.
use sound::{CLIP_RATE, Clip, Cue, Mixer};
use std::f32::consts::PI;
use std::io::{BufWriter, Write};
use std::path::Path;

const RATE: u32 = CLIP_RATE;
/// 52.0 seconds.
const FRAMES: usize = 2_496_000;
const SECONDS: f32 = FRAMES as f32 / RATE as f32;
/// The mixer works in blocks of 64 frames. Scene, volume and events change on their boundaries.
const STEP: usize = 64;
/// Sea and ship settle before the first frame, so the trailer opens on a living sea.
const PREROLL: usize = 3 * RATE as usize;
/// The last moments fade into the flow of the sea.
const FADE: f32 = 0.8;
/// The singing starts and ends here; no word may be spoken in between.
const FIRST_WORD: f32 = 12.46;
const LAST_WORD: f32 = 49.94;

/// The picture: where each cut starts.
const CUTS: [(f32, &str); 16] = [
    (0.0, "灯台と出航ロゴ"),
    (4.4, "赤い帆と甲板のクルー"),
    (9.1, "船首からの波"),
    (12.47, "夕陽"),
    (15.4, "島と灯台"),
    (18.76, "酒場の歌本"),
    (21.55, "漂灯の回収"),
    (24.7, "灯台の鐘"),
    (27.75, "海図から船団へ"),
    (30.6, "嵐に突入"),
    (33.92, "右舷砲撃"),
    (36.5, "嵐を抜けて10万灯へ"),
    (39.48, "灯の波紋"),
    (42.53, "大船団"),
    (45.6, "帰港と夜明け"),
    (49.95, "静かな余韻とロゴ"),
];

/// Seconds, then speed, storm, danger, cargo. Values between rows are interpolated, cargo is held.
/// The mixer glides after them at its own pace, so changes are asked for a little early.
const VOYAGE: [(f32, f32, f32, f32, u8); 24] = [
    // Before dawn, still in the lee of the lighthouse.
    (0.0, 0.08, 0.04, 0.0, 0),
    (4.4, 0.12, 0.04, 0.0, 0),
    // The sails fill and she gathers way.
    (5.4, 0.45, 0.05, 0.0, 0),
    (8.6, 0.6, 0.06, 0.0, 0),
    (9.1, 0.9, 0.08, 0.0, 0),
    (12.2, 0.85, 0.06, 0.0, 0),
    // Evening calm while the first line is sung.
    (13.2, 0.5, 0.04, 0.0, 0),
    (18.4, 0.4, 0.03, 0.0, 0),
    // Indoors the sea falls away.
    (18.76, 0.12, 0.02, 0.0, 0),
    (21.3, 0.12, 0.02, 0.0, 0),
    (21.55, 0.35, 0.05, 0.0, 0),
    // The light is aboard just after it is heard being taken.
    (24.0, 0.35, 0.05, 0.0, 1),
    (27.75, 0.6, 0.12, 0.0, 1),
    (28.5, 0.7, 0.18, 0.0, 2),
    // The storm is called for before the cut, so it is there when the picture is.
    (29.8, 0.8, 0.35, 0.05, 2),
    (30.6, 0.95, 0.9, 0.15, 2),
    (33.9, 1.0, 0.9, 0.25, 2),
    (35.2, 1.0, 0.85, 0.25, 2),
    // Out of the weather, slowly.
    (36.5, 0.9, 0.0, 0.0, 3),
    (39.48, 0.6, 0.02, 0.0, 3),
    (42.53, 0.85, 0.04, 0.0, 3),
    (45.6, 0.6, 0.03, 0.0, 4),
    // Home at dawn, all but becalmed.
    (49.9, 0.2, 0.02, 0.0, 4),
    (52.0, 0.05, 0.02, 0.0, 4),
];

#[derive(Clone, Copy, Debug)]
enum Act {
    Cue(Cue),
    /// The short call on deck before the song.
    Shout,
    /// The fog horn of the ship with this tag.
    Horn(u32),
}

/// Seconds, what, pan from -1 (port side of the screen) to 1, gain. In order of time.
/// Kept below the song: the heavy ones press it down for a moment by design, so they are few.
const EVENTS: [(f32, Act, f32, f32); 29] = [
    // The lighthouse bell, far off across the harbour.
    (0.50, Act::Cue(Cue::Bell), -0.5, 0.32),
    (4.42, Act::Cue(Cue::Sail), -0.15, 0.8),
    (4.95, Act::Shout, 0.25, 0.7),
    // The bow meets the first sea.
    (9.12, Act::Cue(Cue::Splash), -0.1, 0.3),
    (15.42, Act::Cue(Cue::Sail), 0.45, 0.28),
    // Fingers on the songbook.
    (18.80, Act::Cue(Cue::Ui), 0.1, 0.4),
    (20.30, Act::Cue(Cue::Ui), -0.05, 0.3),
    (23.90, Act::Cue(Cue::Collect), 0.15, 0.75),
    // 遠くの鐘が: the bell answers the line, and its echo on the next beats.
    (24.72, Act::Cue(Cue::Bell), -0.55, 0.42),
    (26.22, Act::Cue(Cue::Bell), -0.65, 0.3),
    (27.80, Act::Cue(Cue::Ui), 0.0, 0.3),
    (28.50, Act::Cue(Cue::Sail), 0.35, 0.5),
    // Thunder a breath before the line, then once more further off.
    (30.56, Act::Cue(Cue::Thunder), -0.35, 0.5),
    (32.95, Act::Cue(Cue::Thunder), 0.5, 0.4),
    // The pursuer fires first and falls short.
    (34.02, Act::Cue(Cue::EnemyCannon), 0.95, 0.3),
    (34.30, Act::Cue(Cue::Splash), 0.6, 0.28),
    // The starboard broadside rolls aft, gun after gun.
    (34.55, Act::Cue(Cue::Cannon), 0.55, 0.62),
    (34.63, Act::Cue(Cue::Cannon), 0.72, 0.6),
    (34.71, Act::Cue(Cue::Cannon), 0.88, 0.55),
    (34.98, Act::Cue(Cue::Splash), 0.95, 0.22),
    // Struck and going down, held back.
    (35.05, Act::Cue(Cue::EnemyHit), 0.85, 0.42),
    (35.09, Act::Cue(Cue::Sink), 0.85, 0.36),
    // A hundred thousand lights, on the beat.
    (38.52, Act::Cue(Cue::Collect), -0.2, 0.42),
    // Our own fog horn over the ripples of light.
    (39.50, Act::Horn(1), -0.2, 0.55),
    // The fleet, and two of its ships answering from either hand, far off.
    (42.60, Act::Cue(Cue::Sail), 0.0, 0.35),
    (42.70, Act::Horn(5), 0.75, 0.3),
    (43.90, Act::Horn(99), -0.8, 0.24),
    // Into port as the last word is sung; the harbour bell rings into the fade.
    (49.96, Act::Cue(Cue::Bank), 0.0, 0.45),
    (50.70, Act::Cue(Cue::Bell), 0.55, 0.25),
];

/// The score comes back by itself as the song ends. It stays a murmur under the logo.
fn music(now: f32) -> f32 {
    1.0 - 0.45 * ((now - 50.4) / 1.2).clamp(0.0, 1.0)
}

fn scene(now: f32) -> (f32, f32, f32, u8) {
    let leg = VOYAGE.iter().rposition(|v| v.0 <= now).unwrap_or(0);
    let (a, b) = (VOYAGE[leg], VOYAGE[(leg + 1).min(VOYAGE.len() - 1)]);
    let t = ((now - a.0) / (b.0 - a.0).max(0.001)).clamp(0.0, 1.0);
    let mix = |a: f32, b: f32| a + (b - a) * t;
    (mix(a.1, b.1), mix(a.2, b.2), mix(a.3, b.3), a.4)
}

fn frame(seconds: f32) -> usize {
    (seconds * RATE as f32).round() as usize
}

fn render(theme: &Clip, shout: &Clip) -> Vec<f32> {
    let mut m = Mixer::new(RATE);
    let mut part = [0.0f32; STEP * 2];
    let (speed, storm, danger, cargo) = scene(0.0);
    m.set_scene(speed, storm, danger, cargo);
    m.set_volume(0.0, 0.0);
    for _ in (0..PREROLL).step_by(STEP) {
        m.render(&mut part);
    }
    // Up from silence within a few milliseconds, well before the song's first beat.
    m.set_volume(1.0, 1.0);
    m.sing(theme.clone(), 0.0, 1.0, 0.02);

    let mut out = vec![0.0f32; FRAMES * 2];
    let mut next = 0;
    for (i, part) in out.chunks_mut(STEP * 2).enumerate() {
        let start = i * STEP;
        let now = start as f32 / RATE as f32;
        let (speed, storm, danger, cargo) = scene(now);
        m.set_scene(speed, storm, danger, cargo);
        m.set_volume(1.0, music(now));
        // Each event goes on the nearest block boundary, at most 0.7 ms from its time.
        while next < EVENTS.len() && frame(EVENTS[next].0) < start + STEP / 2 {
            let (_, act, pan, gain) = EVENTS[next];
            match act {
                Act::Cue(cue) => m.play(cue, pan, gain),
                Act::Shout => m.call(shout.clone(), pan, gain),
                Act::Horn(tag) => m.horn(tag, pan, gain),
            }
            next += 1;
        }
        m.render(part);
    }
    // A raised cosine: no corner where it begins, true silence on the last frame.
    let fade = frame(FADE);
    for (k, x) in out[(FRAMES - fade) * 2..].chunks_mut(2).enumerate() {
        let g = 0.5 + 0.5 * (PI * (k + 1) as f32 / fade as f32).cos();
        x[0] *= g;
        x[1] *= g;
    }
    out
}

fn db(x: f32) -> f32 {
    20.0 * x.max(1.0e-9).log10()
}
fn peak(x: &[f32]) -> f32 {
    x.iter().fold(0.0, |a, v| a.max(v.abs()))
}

/// Integrated loudness of 48 kHz stereo after ITU-R BS.1770-4, in LUFS.
fn loudness(x: &[f32]) -> f32 {
    let mut weighed = vec![0.0f64; x.len()];
    for channel in 0..2 {
        let mut s = [0.0f64; 4];
        for i in (channel..x.len()).step_by(2) {
            let x = x[i] as f64;
            let shelf = 1.535_124_859_586_97 * x + s[0];
            s[0] = -2.691_696_189_406_38 * x + 1.690_659_293_182_41 * shelf + s[1];
            s[1] = 1.198_392_810_852_85 * x - 0.732_480_774_215_85 * shelf;
            let high = shelf + s[2];
            s[2] = -2.0 * shelf + 1.990_047_454_833_98 * high + s[3];
            s[3] = shelf - 0.990_072_250_366_21 * high;
            weighed[i] = high;
        }
    }
    let window = 19_200 * 2;
    let powers: Vec<f64> = weighed
        .windows(window)
        .step_by(window / 4)
        .map(|w| w.iter().map(|v| v * v).sum::<f64>() / 19_200.0)
        .collect();
    let level = |p: f64| -0.691 + 10.0 * p.max(1.0e-12).log10();
    let mean = |gate: f64| {
        let kept: Vec<f64> = powers
            .iter()
            .copied()
            .filter(|p| level(*p) > gate)
            .collect();
        kept.iter().sum::<f64>() / kept.len().max(1) as f64
    };
    level(mean(level(mean(-70.0)) - 10.0)) as f32
}

fn refuse(why: String) -> std::io::Error {
    std::io::Error::other(why)
}

fn main() -> std::io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let (Some(path), None) = (args.next(), args.next()) else {
        eprintln!("usage: overture <out.wav>");
        std::process::exit(2);
    };
    assert!(EVENTS.windows(2).all(|w| w[0].0 <= w[1].0));
    assert!(VOYAGE.windows(2).all(|w| w[0].0 < w[1].0));

    let songs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/songs");
    let load = |name: &str| {
        let ogg = std::fs::read(songs.join(name))
            .map_err(|e| refuse(format!("{}: {e}", songs.join(name).display())))?;
        Clip::decode(&ogg).map_err(|e| refuse(format!("{name}: {e}")))
    };
    let theme = load("thread.ogg")?;
    let shout = load("sail.ogg")?;
    println!(
        "宵火航路 {:.2} s, 帆を上げろ {:.2} s",
        theme.duration(),
        shout.duration()
    );
    if theme.duration() > SECONDS - FADE {
        return Err(refuse(format!(
            "the song runs {:.2} s and would be cut by the fade",
            theme.duration()
        )));
    }
    for (at, act, ..) in EVENTS {
        if matches!(act, Act::Shout) && at + shout.duration() > FIRST_WORD - 0.5 {
            return Err(refuse(format!(
                "the call at {at} s would talk over the song"
            )));
        }
    }

    // Refused before any work if the file is already there.
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)?;
    let sound = render(&theme, &shout);
    assert_eq!(sound.len(), FRAMES * 2);

    println!("  from  cut                       LUFS  peak dB");
    for (i, (at, name)) in CUTS.iter().enumerate() {
        let end = CUTS.get(i + 1).map_or(SECONDS, |c| c.0);
        let x = &sound[frame(*at) * 2..frame(end) * 2];
        println!(
            "{at:6.2}  {name:<20} {:6.1}  {:6.1}",
            loudness(x),
            db(peak(x))
        );
    }
    let tail = &sound[frame(SECONDS - 0.01) * 2..];
    println!(
        "all {SECONDS:.1} s: {:.1} LUFS, peak {:.1} dB, words {FIRST_WORD}..{LAST_WORD} s, last 10 ms peak {:.1} dB",
        loudness(&sound),
        db(peak(&sound)),
        db(peak(tail))
    );

    let mut file = BufWriter::new(file);
    let bytes = (FRAMES * 4) as u32;
    file.write_all(b"RIFF")?;
    file.write_all(&(36 + bytes).to_le_bytes())?;
    file.write_all(b"WAVEfmt \x10\0\0\0\x01\0\x02\0")?;
    file.write_all(&RATE.to_le_bytes())?;
    file.write_all(&(RATE * 4).to_le_bytes())?;
    file.write_all(b"\x04\0\x10\0data")?;
    file.write_all(&bytes.to_le_bytes())?;
    for x in &sound {
        let v = (x * 32_767.0).round().clamp(-32_767.0, 32_767.0) as i16;
        file.write_all(&v.to_le_bytes())?;
    }
    file.flush()?;
    println!(
        "{}: {FRAMES} stereo frames at {RATE} Hz",
        Path::new(&path).display()
    );
    Ok(())
}
