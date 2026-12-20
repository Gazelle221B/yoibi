//! Decodes real Ogg Vorbis files. They are made by `ffmpeg` in the build folder when the tests
//! run, so none is kept in the repository. Without `ffmpeg` these tests say so and pass; the page
//! and length checks that need no encoder are unit tests of the crate.
use sound::{CLIP_RATE, Clip};
use std::f64::consts::TAU;
use std::path::Path;
use std::process::Command;
use std::time::Instant;

/// Encodes a formula of `t`, one per channel divided by `|`.
fn encode(name: &str, formula: &str, rate: u32, seconds: f32, more: &[&str]) -> Option<Vec<u8>> {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("sound-{name}.ogg"));
    let made = Command::new("ffmpeg")
        .args(["-v", "error", "-nostdin", "-y", "-f", "lavfi", "-i"])
        .arg(format!("aevalsrc={formula}:s={rate}:d={seconds}"))
        .args(["-c:a", "libvorbis", "-q:a", "5"])
        .args(more)
        .arg(&path)
        .status();
    match made {
        Ok(status) => {
            assert!(status.success(), "ffmpeg refused to encode {name}");
            Some(std::fs::read(&path).unwrap())
        }
        Err(e) => {
            eprintln!("SKIPPED {name}: ffmpeg is not available ({e})");
            None
        }
    }
}

/// Amplitude of a sine in one channel, and how far in dB everything else lies below it. The phase
/// is free, because the mixer's own rumble filter turns it a little.
fn clarity(stereo: &[f32], channel: usize, hz: f64) -> (f64, f64) {
    // Whole seconds away from both ends hold whole periods.
    let second = CLIP_RATE as usize * 2;
    let x = &stereo[4 * second..28 * second];
    let wave = |i: usize| (TAU * ((i as f64 * hz / CLIP_RATE as f64) % 1.0)).sin_cos();
    let n = (x.len() / 2) as f64;
    let (mut s, mut c) = (0.0, 0.0);
    for (i, frame) in x.chunks(2).enumerate() {
        let (a, b) = wave(i);
        s += frame[channel] as f64 * a * 2.0 / n;
        c += frame[channel] as f64 * b * 2.0 / n;
    }
    let rest: f64 = x
        .chunks(2)
        .enumerate()
        .map(|(i, frame)| {
            let (a, b) = wave(i);
            (frame[channel] as f64 - s * a - c * b).powi(2)
        })
        .sum();
    let level = s.hypot(c);
    (level, 10.0 * (level * level / 2.0 / (rest / n)).log10())
}

/// The mixer is the only public way to the samples: a song alone in a silent game.
fn samples(clip: &Clip) -> Vec<f32> {
    let mut m = sound::Mixer::new(CLIP_RATE);
    m.sing(clip.clone(), 0.0, 1.0, 0.0);
    let mut song = vec![0.0; clip.frames() * 2];
    m.render(&mut song);
    let mut m = sound::Mixer::new(CLIP_RATE);
    let silent = Clip::from_pcm(&vec![0; clip.frames()], false).unwrap();
    m.sing(silent, 0.0, 1.0, 0.0);
    let mut sea = vec![0.0; clip.frames() * 2];
    m.render(&mut sea);
    song.iter().zip(&sea).map(|(a, b)| a - b).collect()
}

#[test]
fn a_short_mono_voice_keeps_its_exact_length() {
    // Short enough for a single page of sound, where the padding is easy to miss.
    let formula = "0.3*sin(2*PI*440*t)";
    let Some(ogg) = encode("voice", formula, 48_000, 0.35, &[]) else {
        return;
    };
    let clip = Clip::decode(&ogg).unwrap();
    assert_eq!(clip.frames(), 16_800);
    assert!((clip.duration() - 0.35).abs() < 1.0e-6);
    println!("{} bytes, {clip:?}", ogg.len());
}

#[test]
fn a_whole_song_is_faithful_and_keeps_left_and_right() {
    let formula = "0.4*sin(2*PI*441*t)|0.2*sin(2*PI*1000*t)";
    let Some(ogg) = encode("song", formula, 48_000, 31.0, &[]) else {
        return;
    };
    let clip = std::thread::scope(|s| s.spawn(|| Clip::decode(&ogg)).join().unwrap()).unwrap();
    assert_eq!(clip.frames(), 31 * CLIP_RATE as usize);
    let heard = samples(&clip);
    for (channel, hz, amplitude) in [(0, 441.0, 0.4), (1, 1000.0, 0.2)] {
        let (level, clear) = clarity(&heard, channel, hz);
        println!("{hz} Hz: amplitude {level:.4}, the rest {clear:.1} dB below");
        assert!((level / amplitude - 1.0).abs() < 0.01, "{level}");
        assert!(clear > 40.0, "{clear}");
    }
}

#[test]
fn cost_of_decoding_a_song() {
    // Noise and chords at once need far more codewords than a plain sine.
    let formula = "0.2*(random(0)-0.5)+0.2*sin(2*PI*220*t)|0.2*(random(1)-0.5)+0.2*sin(2*PI*330*t)";
    let Some(ogg) = encode("dense", formula, 48_000, 31.0, &[]) else {
        return;
    };
    let mut times: Vec<f64> = (0..5)
        .map(|_| {
            let begin = Instant::now();
            assert!(Clip::decode(&ogg).is_ok());
            begin.elapsed().as_secs_f64() * 1.0e3
        })
        .collect();
    times.sort_by(f64::total_cmp);
    println!(
        "31 s of stereo from {} kB: {:.0} ms",
        ogg.len() / 1000,
        times[2]
    );
    assert!(times[2] < 5_000.0);
}

#[test]
fn unfit_files_are_refused() {
    let tone = "0.1*sin(2*PI*440*t)";
    let cases: [(&str, &str, u32, f32, &str); 3] = [
        ("slow", tone, 44_100, 0.5, "44100 Hz"),
        ("crowd", "0.1*sin(440*t)|0|0", 48_000, 0.5, "3 channels"),
        ("endless", tone, 48_000, 60.1, "too long"),
    ];
    for (name, formula, rate, seconds, why) in cases {
        let Some(ogg) = encode(name, formula, rate, seconds, &[]) else {
            return;
        };
        let found = Clip::decode(&ogg).unwrap_err();
        assert!(found.contains(why), "{name}: {found}");
    }
    let Some(flac) = encode("flac", tone, 48_000, 0.5, &["-c:a", "flac", "-f", "ogg"]) else {
        return;
    };
    assert!(Clip::decode(&flac).unwrap_err().contains("not Vorbis"));
}

#[test]
fn damage_anywhere_is_an_error_never_a_crash() {
    let Some(ogg) = encode("fragile", "0.3*sin(2*PI*330*t)", 48_000, 0.5, &[]) else {
        return;
    };
    assert!(Clip::decode(&ogg).is_ok());
    for at in (0..ogg.len()).step_by(7) {
        let mut hurt = ogg.clone();
        hurt[at] ^= 1 << (at % 8);
        assert!(Clip::decode(&hurt).is_err(), "byte {at} changed unnoticed");
        assert!(Clip::decode(&ogg[..at]).is_err(), "cut at {at} unnoticed");
    }
}
