//! Songs, spoken calls and horns in the finished mix, with recordings made up on the spot.
//! `cargo test -p sound --release --test company -- --nocapture` prints the levels.
use sound::{CLIP_RATE, Clip, Cue, HORN_SECONDS, Mixer};
use std::f32::consts::TAU;
use std::time::Instant;

const RATE: u32 = CLIP_RATE;
const CEILING: f32 = 0.8901;

fn listen(m: &mut Mixer, seconds: f32) -> Vec<f32> {
    let mut out = vec![0.0; (seconds * RATE as f32) as usize * 2];
    for part in out.chunks_mut(512) {
        m.render(part);
    }
    out
}
fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}
fn db(x: f32) -> f32 {
    20.0 * x.max(1.0e-9).log10()
}
fn peak(x: &[f32]) -> f32 {
    x.iter().fold(0.0, |a, v| a.max(v.abs()))
}
fn less(a: &[f32], b: &[f32]) -> Vec<f32> {
    a.iter().zip(b).map(|(a, b)| a - b).collect()
}

/// Integrated loudness of 48 kHz sound after ITU-R BS.1770-4, in LUFS.
fn loudness(x: &[f32], channels: usize) -> f32 {
    let mut weighed = vec![0.0f64; x.len()];
    for channel in 0..channels {
        let mut s = [0.0f64; 4];
        for i in (channel..x.len()).step_by(channels) {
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
    let window = 19_200 * channels;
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

/// A stand-in for a finished song: swaying chords with a beat, brought to `lufs`.
fn song(seconds: f32, root: f32, lufs: f32) -> Clip {
    let frames = (seconds * RATE as f32) as usize;
    let mut x = vec![0.0f32; frames * 2];
    let mut seed = 0x1234_5678u32;
    for i in 0..frames {
        let t = i as f32 / RATE as f32;
        let sway = 0.75 + 0.25 * (TAU * t * 0.4).sin();
        let beat = (-(t % 0.5) * 14.0).exp();
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise = seed as i32 as f32 / 2_147_483_648.0;
        for side in 0..2 {
            let mut v = 0.5 * beat * (TAU * 62.0 * t).sin() + 0.12 * beat * noise;
            for (n, ratio) in [1.0, 1.5, 2.0, 2.5, 4.0].into_iter().enumerate() {
                let turn = (root * ratio * t).fract() + 0.21 * (n * (side + 1)) as f32;
                v += sway * (TAU * turn).sin() * 0.3 / (n + 1) as f32;
            }
            x[i * 2 + side] = v;
        }
    }
    clip(&x, true, lufs)
}
/// A stand-in for speech: voiced syllables with pauses, mono.
fn words(seconds: f32, lufs: f32) -> Clip {
    let x: Vec<f32> = (0..(seconds * RATE as f32) as usize)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let syllable = (TAU * t * 2.3).sin().max(0.0).sqrt();
            let voice: f32 = (1..18)
                .map(|n| {
                    let hz = 135.0 * n as f32;
                    let mouth = 1.0 / (1.0 + ((hz - 560.0) / 260.0).powi(2))
                        + 0.5 / (1.0 + ((hz - 1500.0) / 300.0).powi(2));
                    // Spread phases, as a throat does. In step they would be all peak.
                    mouth * (TAU * ((hz * t).fract() + 0.031 * (n * n) as f32)).sin()
                })
                .sum();
            syllable * voice
        })
        .collect();
    clip(&x, false, lufs)
}
fn clip(x: &[f32], stereo: bool, lufs: f32) -> Clip {
    let gain = 10.0f32.powf((lufs - loudness(x, 1 + stereo as usize)) / 20.0);
    assert!(peak(x) * gain < 1.0, "this cannot be that loud");
    let pcm: Vec<i16> = x.iter().map(|v| (v * gain * 32_767.0) as i16).collect();
    Clip::from_pcm(&pcm, stereo).unwrap()
}
fn silence(seconds: f32) -> Clip {
    Clip::from_pcm(&vec![0; (seconds * RATE as f32) as usize], false).unwrap()
}

/// What `act` adds to an otherwise equal voyage without a score.
fn added(seconds: f32, act: impl Fn(&mut Mixer)) -> Vec<f32> {
    let hear = |act: &dyn Fn(&mut Mixer)| {
        let mut m = Mixer::new(RATE);
        m.set_volume(1.0, 0.0);
        listen(&mut m, 1.0);
        act(&mut m);
        listen(&mut m, seconds)
    };
    less(&hear(&act), &hear(&|_| {}))
}

#[test]
fn the_meter_reads_the_reference() {
    // 0 dBFS at 997 Hz in one channel is -3.01 LUFS by definition.
    let x: Vec<f32> = (0..RATE as usize * 4)
        .map(|i| (TAU * (i as f32 * 997.0 / RATE as f32).fract()).sin())
        .collect();
    assert!((loudness(&x, 1) + 3.01).abs() < 0.05, "{}", loudness(&x, 1));
}

#[test]
fn songs_words_and_horns_sit_where_they_should() {
    let mut m = Mixer::new(RATE);
    m.set_scene(0.5, 0.1, 0.0, 1);
    listen(&mut m, 10.0);
    let score = loudness(&listen(&mut m, 30.0), 2);
    m.sing(song(30.0, 196.0, -16.0), 0.0, 1.0, 1.0);
    listen(&mut m, 2.0);
    let sung = loudness(&listen(&mut m, 20.0), 2);
    let spoken = loudness(&added(4.0, |m| m.call(words(4.0, -16.0), 0.0, 1.0)), 2);
    let aside = loudness(&added(4.0, |m| m.call(words(4.0, -16.0), 1.0, 1.0)), 2);
    println!("score {score:.1}, song {sung:.1}, words {spoken:.1}, words abeam {aside:.1} LUFS");
    assert!((-17.0..=-15.0).contains(&sung), "{sung}");
    assert!((-18.0..=-15.0).contains(&spoken), "{spoken}");
    assert!((aside - spoken).abs() < 2.0, "{aside} {spoken}");
    for tag in [1, 5, 99, 123_456_789] {
        let x = added(HORN_SECONDS, |m| m.horn(tag, 0.3, 1.0));
        let horn = loudness(&x, 2);
        println!("horn {tag}: {horn:.1} LUFS, peak {:.1} dB", db(peak(&x)));
        assert!((-18.5..=-14.5).contains(&horn), "{horn}");
    }
}

#[test]
fn the_score_steps_aside_for_a_song_and_comes_back() {
    let hear = |music: f32, sing: bool| {
        let mut m = Mixer::new(RATE);
        m.set_scene(0.3, 0.1, 1.0, 2);
        m.set_volume(1.0, music);
        listen(&mut m, 4.0);
        if sing {
            // A silent song leaves only what it does to everything else.
            m.sing(silence(12.0), 0.0, 1.0, 1.5);
        }
        listen(&mut m, 24.0)
    };
    let (sea, score, sung) = (hear(0.0, false), hear(1.0, false), hear(1.0, true));
    let second = RATE as usize * 2;
    let part = |x: &[f32], from: usize, to: usize| rms(&x[from * second..to * second]);
    let (left, right) = (less(&sung, &sea), less(&score, &sea));
    // The echo needs a few seconds to die away after the last note.
    let under = db(part(&left, 8, 10) / part(&right, 8, 10));
    println!("score under a song: {under:.1} dB");
    assert!(under < -55.0, "{under}");
    let back = db(part(&left, 14, 24) / part(&right, 14, 24));
    assert!(back.abs() < 0.5, "{back}");
    // Neither way is there a seam.
    for x in [&sung[..4 * second], &sung[9 * second..14 * second]] {
        let level = rms(x);
        let jump = x
            .chunks(2)
            .zip(x[2..].chunks(2))
            .map(|(a, b)| (a[0] - b[0]).abs())
            .fold(0.0, f32::max);
        assert!(jump < level * 4.5, "{jump} {level}");
    }
}

#[test]
fn hush_brings_the_score_back_at_once() {
    let mut m = Mixer::new(RATE);
    m.set_scene(0.3, 0.0, 1.0, 0);
    listen(&mut m, 3.0);
    let mut twin = Mixer::new(RATE);
    twin.set_scene(0.3, 0.0, 1.0, 0);
    listen(&mut twin, 3.0);
    m.sing(silence(50.0), 0.0, 1.0, 0.5);
    listen(&mut m, 5.0);
    listen(&mut twin, 5.0);
    m.hush(0.5);
    // Asking every frame must not hold it up.
    for _ in 0..60 {
        m.hush(0.5);
        listen(&mut m, 1.0 / 60.0);
        listen(&mut twin, 1.0 / 60.0);
    }
    listen(&mut m, 5.0);
    listen(&mut twin, 5.0);
    let (a, b) = (listen(&mut m, 4.0), listen(&mut twin, 4.0));
    assert!(rms(&less(&a, &b)) < rms(&b) * 0.02);
}

#[test]
fn volumes_reach_everything() {
    let music = song(8.0, 220.0, -16.0);
    // With music off neither kind of song leaves a trace.
    let x = added(6.0, |m| {
        m.sing(music.clone(), 0.0, 1.0, 0.1);
        m.distant(music.clone(), 3.0, 0.5, 1.0);
    });
    assert_eq!(peak(&x), 0.0);
    let hear = |level: f32| {
        let mut m = Mixer::new(RATE);
        m.set_volume(1.0, level);
        m.sing(music.clone(), 0.0, 1.0, 0.0);
        listen(&mut m, 3.0);
        rms(&listen(&mut m, 3.0))
    };
    let half = db(hear(0.5) / hear(1.0));
    assert!((half + 6.0).abs() < 1.0, "{half}");
    // Words and horns belong to the game, not to its music.
    assert!(peak(&added(1.0, |m| m.call(words(1.0, -16.0), 0.0, 1.0))) > 0.05);
    assert!(peak(&added(2.0, |m| m.horn(7, 0.0, 1.0))) > 0.05);
    // Muted means silent, whatever is going on.
    let mut m = Mixer::new(RATE);
    m.set_volume(0.0, 1.0);
    listen(&mut m, 1.0);
    m.sing(music.clone(), 0.0, 1.0, 0.0);
    m.distant(music, 0.0, 0.0, 1.0);
    m.call(words(2.0, -16.0), 0.0, 1.0);
    m.horn(1, 0.0, 1.0);
    assert_eq!(peak(&listen(&mut m, 3.0)), 0.0);
}

/// Level of one frequency in the left channel.
fn tone(x: &[f32], hz: f32) -> f32 {
    let n = (x.len() / 2) as f32;
    let (mut s, mut c) = (0.0f32, 0.0f32);
    for (i, frame) in x.chunks(2).enumerate() {
        let (a, b) = (TAU * (i as f32 * hz / RATE as f32).fract()).sin_cos();
        s += frame[0] * a;
        c += frame[0] * b;
    }
    2.0 * s.hypot(c) / n
}

#[test]
fn music_makes_room_for_words_and_returns() {
    const HZ: f32 = 3000.0;
    let pcm: Vec<i16> = (0..20 * RATE as usize)
        .map(|i| ((TAU * (i as f32 * HZ / RATE as f32).fract()).sin() * 5000.0) as i16)
        .collect();
    let mut m = Mixer::new(RATE);
    m.sing(Clip::from_pcm(&pcm, false).unwrap(), 0.0, 1.0, 0.0);
    listen(&mut m, 2.0);
    let before = tone(&listen(&mut m, 0.5), HZ);
    // 135 Hz harmonics never fall on 3 kHz.
    m.call(words(2.0, -16.0), -0.4, 1.0);
    let soon = tone(&listen(&mut m, 0.25), HZ);
    let during = tone(&listen(&mut m, 1.25), HZ);
    listen(&mut m, 3.0);
    let after = tone(&listen(&mut m, 0.5), HZ);
    let [soon, during, after] = [soon, during, after].map(|x| db(x / before));
    println!("under words: {soon:.1} dB at first, then {during:.1} dB, afterwards {after:.1} dB");
    assert!(soon < -4.0 && (-10.0..-7.0).contains(&during), "{during}");
    assert!(after.abs() < 0.3, "{after}");

    m.horn(3, 0.0, 1.0);
    listen(&mut m, 0.5);
    let horn = db(tone(&listen(&mut m, 0.25), HZ) / before);
    println!("under a horn: {horn:.1} dB");
    assert!((-5.0..-0.5).contains(&horn), "{horn}");
}

#[test]
fn far_songs_are_faint_and_near_ones_cover_them() {
    let theirs = song(20.0, 146.8, -16.0);
    let hear = |gain: f32, own: bool| {
        let run = |far: bool| {
            let mut m = Mixer::new(RATE);
            if own {
                m.sing(silence(20.0), 0.0, 1.0, 0.0);
            }
            if far {
                m.distant(theirs.clone(), 0.0, 0.6, gain);
            }
            listen(&mut m, 2.0);
            // The score must not differ between the two, so it is silenced by the song.
            listen(&mut m, 6.0)
        };
        loudness(&less(&run(true), &run(false)), 2)
    };
    let (near, far) = (hear(1.0, true), hear(0.3, true));
    println!("another ship's song under one's own: {near:.1} LUFS close by, {far:.1} LUFS far off");
    assert!(
        (-37.0..-30.0).contains(&near) && far < near - 8.0,
        "{near} {far}"
    );
}

/// Everything at once, driven by a block counter.
fn rehearse(m: &mut Mixer, i: usize, clips: &[Clip; 3], cues: bool) {
    if i.is_multiple_of(70) {
        let offset = (i / 70 % 5) as f32;
        m.sing(clips[i / 70 % 2].clone(), offset, 1.0, 0.8);
    }
    if i.is_multiple_of(45) {
        m.call(clips[2].clone(), (i % 7) as f32 / 3.0 - 1.0, 1.0);
    }
    if i.is_multiple_of(20) {
        m.distant(clips[i / 20 % 2].clone(), (i / 20) as f32, 0.7, 0.8);
        m.horn((i / 20 % 6) as u32, -0.5, 1.0);
    }
    if cues && i.is_multiple_of(9) {
        m.play(
            [Cue::Cannon, Cue::Thunder, Cue::HullHit][i / 9 % 3],
            0.1,
            1.0,
        );
    }
    if i % 400 == 399 {
        m.hush(0.2);
    }
}
fn cast() -> [Clip; 3] {
    [
        song(6.0, 196.0, -15.0),
        song(6.0, 246.9, -15.0),
        words(1.5, -15.0),
    ]
}

#[test]
fn everyone_at_once_stays_clean_at_any_rate() {
    let clips = cast();
    for rate in [0, 22_050, 44_100, 48_000, 96_000, 192_000, u32::MAX] {
        let mut m = Mixer::new(rate);
        m.set_scene(1.0, 1.0, 1.0, 255);
        let mut out = [0.0f32; 938];
        let (mut pinned, mut total) = (0, 0);
        for i in 0..500 {
            rehearse(&mut m, i, &clips, true);
            m.render(&mut out);
            for x in out {
                assert!(x.is_finite() && x.abs() <= CEILING, "{rate}: {x}");
                total += 1;
                pinned += (x.abs() > CEILING - 2.0e-4) as usize;
            }
        }
        assert!(pinned * 200 < total, "{rate}: {pinned} of {total} pinned");
    }
}

#[test]
fn output_does_not_depend_on_buffer_size() {
    let clips = cast();
    let render = |size: usize| {
        let mut m = Mixer::new(44_100);
        m.sing(clips[0].clone(), 1.3, 0.9, 0.7);
        m.distant(clips[1].clone(), 0.4, -0.6, 0.7);
        m.call(clips[2].clone(), 0.5, 1.0);
        m.horn(42, -0.2, 0.8);
        let mut out = vec![0.0; 44_100 * 2 * 7];
        out.chunks_mut(size).for_each(|c| m.render(c));
        out
    };
    let whole = render(usize::MAX);
    for size in [2, 256, 882] {
        assert!(render(size) == whole, "{size}");
    }
}

#[test]
fn hostile_numbers_are_harmless() {
    let bad = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        -7.0,
        1.0e30,
        0.5,
    ];
    let tiny = Clip::from_pcm(&[i16::MIN, i16::MAX, 3], false).unwrap();
    let clips = [tiny, words(0.6, -16.0)];
    let mut m = Mixer::new(44_100);
    let mut out = [0.0f32; 333];
    for (i, a) in bad.into_iter().cycle().take(432).enumerate() {
        let (b, c) = (bad[(i / 6) % 6], bad[(i / 36) % 6]);
        let clip = &clips[i % 2];
        m.sing(clip.clone(), a, b, c);
        m.distant(clip.clone(), c, a, b);
        m.call(clip.clone(), b, a);
        m.horn(i as u32, a, b);
        if i % 5 == 0 {
            m.hush(a);
        }
        m.render(&mut out[..i % 333]);
        assert!(out.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
    }
    m.hush(0.0);
    listen(&mut m, 6.0);
    assert!(rms(&listen(&mut m, 2.0)) > 1.0e-3, "and the voyage goes on");
}

/// `cargo test -p sound --release --test company -- --ignored` writes a WAV to listen to. Set
/// `YOIBI_SONG` and `YOIBI_VOICE` to Ogg files to hear real recordings in the mix.
#[test]
#[ignore = "writes a file"]
fn demonstration() {
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("sound-company.wav");
    let real = |name: &str| {
        let ogg = std::fs::read(std::env::var_os(name)?).unwrap();
        Some(Clip::decode(&ogg).unwrap())
    };
    let sung = real("YOIBI_SONG").unwrap_or_else(|| song(22.0, 196.0, -16.0));
    let spoken = real("YOIBI_VOICE").unwrap_or_else(|| words(3.0, -16.0));
    println!("{sung:?} {spoken:?}");
    let mut m = Mixer::new(RATE);
    m.set_scene(0.4, 0.1, 0.0, 2);
    let mut x = listen(&mut m, 9.0);
    // Eight ships, each calling on its own.
    for tag in 1..=8u32 {
        m.horn(tag, (tag as f32 - 4.5) / 4.5, 1.0);
        x.extend(listen(&mut m, 4.0));
    }
    m.distant(song(20.0, 174.6, -16.0), 0.0, -0.7, 0.8);
    x.extend(listen(&mut m, 8.0));
    m.sing(sung, 0.0, 1.0, 2.0);
    x.extend(listen(&mut m, 7.0));
    m.call(spoken, 0.5, 1.0);
    x.extend(listen(&mut m, 6.0));
    m.play(Cue::Cannon, -0.3, 1.0);
    x.extend(listen(&mut m, 3.0));
    m.hush(2.0);
    x.extend(listen(&mut m, 8.0));
    println!(
        "{}: {:.1} LUFS, peak {:.1} dB",
        path.display(),
        loudness(&x, 2),
        db(peak(&x))
    );
    let bytes = x.len() as u32 * 2;
    let mut file = b"RIFF".to_vec();
    file.extend((36 + bytes).to_le_bytes());
    file.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
    file.extend(RATE.to_le_bytes());
    file.extend((RATE * 4).to_le_bytes());
    file.extend(b"\x04\0\x10\0data");
    file.extend(bytes.to_le_bytes());
    for v in &x {
        file.extend(((v * 32_767.0).round() as i16).to_le_bytes());
    }
    std::fs::write(path, file).unwrap();
}

#[test]
fn cost_of_a_full_stage() {
    let clips = cast();
    for rate in [44_100u32, 48_000, 96_000] {
        let count = 12 * rate as usize / 128;
        // The same work three times over. The least time of each callback is what it costs; the
        // rest belongs to whatever else the computer was doing.
        let mut times = vec![f64::MAX; count];
        for _ in 0..3 {
            let mut m = Mixer::new(rate);
            m.set_scene(1.0, 1.0, 1.0, 4);
            let mut out = [0.0f32; 256];
            for (i, time) in times.iter_mut().enumerate() {
                if i % 8 == 0 {
                    rehearse(&mut m, i / 8, &clips, true);
                }
                let t = Instant::now();
                m.render(&mut out);
                *time = time.min(t.elapsed().as_secs_f64() * 1.0e6);
            }
        }
        let budget = 128.0e6 / rate as f64;
        let share = times.iter().sum::<f64>() / (budget * count as f64);
        times.sort_by(f64::total_cmp);
        println!(
            "full stage at {rate}: {:.2} % of one core, median {:.0} us, 99.9th percentile {:.0} us, worst {:.0} us of {budget:.0} us",
            share * 100.0,
            times[count / 2],
            times[count * 999 / 1000],
            times[count - 1],
        );
        assert!(share < 0.5, "{share}");
    }
}
