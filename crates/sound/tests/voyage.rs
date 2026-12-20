//! Listens to the mixer the way a player would, and measures what comes out.
//! `cargo test --locked -p sound -- --nocapture` prints the tables.
use sound::{Cue, Mixer};
use std::time::Instant;

const RATE: u32 = 48_000;
const CEILING: f32 = 0.8901;
const CUES: [Cue; 14] = [
    Cue::Sail,
    Cue::Cannon,
    Cue::EnemyCannon,
    Cue::Splash,
    Cue::HullHit,
    Cue::EnemyHit,
    Cue::Sink,
    Cue::Collect,
    Cue::Bank,
    Cue::Repair,
    Cue::Bell,
    Cue::Signal,
    Cue::Thunder,
    Cue::Ui,
];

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
fn side(x: &[f32], channel: usize) -> Vec<f32> {
    x.iter().skip(channel).step_by(2).copied().collect()
}

/// In-place radix-2 transform, enough to weigh bands.
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let bits = n.trailing_zeros();
    for i in 0..n {
        let j = i.reverse_bits() >> (usize::BITS - bits);
        if j > i {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        for k in 0..len / 2 {
            let a = -std::f32::consts::TAU * k as f32 / len as f32;
            let (s, c) = a.sin_cos();
            for i in (k..n).step_by(len) {
                let j = i + len / 2;
                let (x, y) = (re[j] * c - im[j] * s, re[j] * s + im[j] * c);
                (re[j], im[j]) = (re[i] - x, im[i] - y);
                re[i] += x;
                im[i] += y;
            }
        }
        len *= 2;
    }
}

/// Energy below 80, 200, 500, 1k, 2k, 4k, 8k Hz and above, with the spectral centroid.
fn bands(mono: &[f32]) -> ([f32; 8], f32) {
    const N: usize = 4096;
    let mut sum = [0.0f32; 8];
    let (mut top, mut all) = (0.0f64, 1.0e-12f64);
    for part in mono.chunks(N / 2) {
        let mut re = vec![0.0; N];
        let mut im = vec![0.0; N];
        for (i, x) in part.iter().enumerate() {
            re[i] = *x * (std::f32::consts::PI * (i as f32 + 0.5) / part.len() as f32).sin();
        }
        fft(&mut re, &mut im);
        for i in 1..N / 2 {
            let f = i as f32 * RATE as f32 / N as f32;
            let e = re[i] * re[i] + im[i] * im[i];
            let band = [80.0, 200.0, 500.0, 1e3, 2e3, 4e3, 8e3]
                .iter()
                .position(|edge| f < *edge)
                .unwrap_or(7);
            sum[band] += e;
            top += (f * e) as f64;
            all += e as f64;
        }
    }
    let total = sum.iter().sum::<f32>().max(1.0e-12);
    (sum.map(|s| s / total), (top / all) as f32)
}

/// The sound of one cue alone: two identical voyages, one of which plays it.
fn alone(cue: Cue, pan: f32, gain: f32, seconds: f32) -> Vec<f32> {
    let mut quiet = Mixer::new(RATE);
    let mut loud = Mixer::new(RATE);
    for m in [&mut quiet, &mut loud] {
        m.set_volume(1.0, 0.0);
        listen(m, 1.0);
    }
    loud.play(cue, pan, gain);
    let a = listen(&mut quiet, seconds);
    let b = listen(&mut loud, seconds);
    a.iter().zip(&b).map(|(a, b)| b - a).collect()
}

#[test]
fn every_cue_is_audible_bounded_and_unlike_the_others() {
    let mut seen: Vec<(Cue, [f32; 8], f32, f32)> = Vec::new();
    println!("cue          peak   rms.3s  95%s  centroid  <80 <200 <500  <1k  <2k  <4k  <8k  8k+");
    for cue in CUES {
        let x = alone(cue, 0.0, 1.0, 8.0);
        assert!(x.iter().all(|v| v.is_finite()), "{cue:?}");
        let mono: Vec<f32> = x.chunks(2).map(|f| (f[0] + f[1]) * 0.5).collect();
        let loudest = mono
            .chunks(RATE as usize / 10)
            .map(rms)
            .fold(0.0f32, f32::max);
        let total: f32 = mono.iter().map(|v| v * v).sum();
        let mut run = 0.0;
        let long = mono
            .iter()
            .position(|v| {
                run += v * v;
                run > total * 0.95
            })
            .unwrap() as f32
            / RATE as f32;
        let (shape, centre) = bands(&mono[..((long + 0.3) * RATE as f32) as usize]);
        println!(
            "{:11} {:6.1} {:7.1} {:5.2} {:9.0}  {}",
            format!("{cue:?}"),
            db(peak(&x)),
            db(loudest),
            long,
            centre,
            shape.map(|s| format!("{:4.0}", 100.0 * s)).join(" ")
        );
        assert!(loudest > 0.006, "{cue:?} is too faint: {}", db(loudest));
        assert!(peak(&x) < 1.0, "{cue:?}");
        for (other, shape2, centre2, long2) in &seen {
            let spectrum: f32 = shape.iter().zip(shape2).map(|(a, b)| (a - b).abs()).sum();
            let apart =
                spectrum + (centre / centre2).log2().abs() + 0.5 * (long / long2).log2().abs();
            assert!(apart > 0.45, "{cue:?} resembles {other:?}: {apart}");
        }
        seen.push((cue, shape, centre, long));
    }
    // The player's gun must carry real weight, and outweigh the one far away.
    let gun = &seen[1];
    assert!(
        gun.1[0] + gun.1[1] > 0.5,
        "cannon lacks low end: {:?}",
        gun.1
    );
    let near = rms(&alone(Cue::Cannon, 0.0, 1.0, 1.0));
    let far = rms(&alone(Cue::EnemyCannon, 0.0, 1.0, 1.0));
    assert!(near > far * 1.4, "{near} {far}");
}

#[test]
fn pan_and_gain_place_a_cue() {
    for cue in CUES {
        let x = alone(cue, 0.9, 0.8, 1.5);
        let (l, r) = (rms(&side(&x, 0)), rms(&side(&x, 1)));
        assert!(r > l * 1.5, "{cue:?} {l} {r}");
        let x = alone(cue, -0.9, 0.8, 1.5);
        let (l, r) = (rms(&side(&x, 0)), rms(&side(&x, 1)));
        assert!(l > r * 1.5, "{cue:?} {l} {r}");
        let (soft, full) = (
            rms(&alone(cue, 0.0, 0.2, 1.5)),
            rms(&alone(cue, 0.0, 1.0, 1.5)),
        );
        assert!(soft < full * 0.5 && soft > 0.0, "{cue:?} {soft} {full}");
        assert_eq!(peak(&alone(cue, 0.0, 0.0, 0.2)), 0.0);
    }
}

#[test]
fn calm_is_never_silent_and_never_pushes() {
    let mut m = Mixer::new(RATE);
    m.set_scene(0.4, 0.1, 0.0, 1);
    let x = listen(&mut m, 150.0);
    let levels: Vec<f32> = x[RATE as usize * 4..]
        .chunks(RATE as usize * 2)
        .map(rms)
        .collect();
    let low = levels.iter().copied().fold(f32::MAX, f32::min);
    let high = levels.iter().copied().fold(0.0, f32::max);
    println!(
        "calm: quietest second {:.1} dB, loudest {:.1} dB, peak {:.1} dB",
        db(low),
        db(high),
        db(peak(&x))
    );
    assert!(db(low) > -48.0 && db(low) < -26.0, "{}", db(low));
    assert!(db(high) < -12.0 && db(high) > -28.0, "{}", db(high));
    // Space is written into the score: loud and quiet seconds must really differ.
    assert!(db(high) - db(low) > 8.0);
    for channel in 0..2 {
        let s = side(&x, channel);
        assert!((s.iter().sum::<f32>() / s.len() as f32).abs() < 1.0e-3);
    }
}

#[test]
fn the_voyage_shapes_the_sound() {
    let hear = |speed, storm, danger, cargo, music| {
        let mut m = Mixer::new(RATE);
        m.set_volume(1.0, music);
        m.set_scene(speed, storm, danger, cargo);
        listen(&mut m, 12.0);
        let x = listen(&mut m, 24.0);
        (rms(&x), bands(&side(&x, 0)).0, x)
    };
    let calm = hear(0.1, 0.0, 0.0, 0, 0.0);
    let fast = hear(1.0, 0.0, 0.0, 0, 0.0);
    let gale = hear(0.1, 1.0, 0.0, 0, 0.0);
    println!(
        "sea: still {:.1} dB, full sail {:.1} dB, storm {:.1} dB",
        db(calm.0),
        db(fast.0),
        db(gale.0)
    );
    assert!(fast.0 > calm.0 * 1.25);
    assert!(gale.0 > fast.0 * 1.2);
    assert!(db(gale.0) < -13.0);

    let peace = hear(0.5, 0.1, 0.0, 0, 1.0);
    let hunt = hear(0.5, 0.1, 1.0, 0, 1.0);
    println!(
        "with music: calm {:.1} dB, hunt {:.1} dB, hunt peak {:.1} dB",
        db(peace.0),
        db(hunt.0),
        db(peak(&hunt.2))
    );
    assert!(hunt.0 > peace.0 * 1.4);
    // The hunt is struck, not merely louder: count sharp rises in short-term level.
    let strikes = |x: &[f32]| {
        let e: Vec<f32> = x.chunks(RATE as usize / 50 * 2).map(rms).collect();
        e.windows(3).filter(|w| w[2] > w[0] * 1.7 + 0.004).count()
    };
    assert!(strikes(&hunt.2) > strikes(&peace.2) + 20);

    let empty = hear(0.1, 0.0, 0.0, 0, 1.0);
    let laden = hear(0.1, 0.0, 0.0, 4, 1.0);
    let gap = empty
        .2
        .iter()
        .zip(&laden.2)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f32::max);
    assert!(gap > 0.01, "cargo is inaudible: {gap}");
}

#[test]
fn music_is_wide_and_does_not_come_round_again() {
    let mut m = Mixer::new(RATE);
    m.set_scene(0.3, 0.0, 0.0, 2);
    let x = listen(&mut m, 260.0);
    let (l, r) = (side(&x, 0), side(&x, 1));
    let dot: f32 = l.iter().zip(&r).map(|(a, b)| a * b).sum();
    let match_lr = dot / (rms(&l) * rms(&r) * l.len() as f32);
    println!("left/right correlation {match_lr:.2}");
    assert!(match_lr < 0.85 && match_lr > -0.2, "{match_lr}");

    // A loop would show as one strong lag in the loudness contour.
    let mut e: Vec<f32> = l.chunks(RATE as usize / 20).map(|c| db(rms(c))).collect();
    let mean = e.iter().sum::<f32>() / e.len() as f32;
    e.iter_mut().for_each(|v| *v -= mean);
    let own = e.iter().map(|v| v * v).sum::<f32>() / e.len() as f32;
    let (mut worst, mut at) = (0.0f32, 0);
    for lag in 160..e.len() - 1200 {
        let n = e.len() - lag;
        let c = e[..n]
            .iter()
            .zip(&e[lag..])
            .map(|(a, b)| a * b)
            .sum::<f32>()
            / n as f32
            / own;
        if c > worst {
            (worst, at) = (c, lag);
        }
    }
    println!(
        "strongest self-likeness {worst:.2} at {:.1} s",
        at as f32 / 20.0
    );
    assert!(worst < 0.75, "{worst} at {at}");
}

#[test]
fn scene_changes_are_seamless() {
    let mut m = Mixer::new(RATE);
    m.set_volume(1.0, 0.0);
    listen(&mut m, 3.0);
    // Largest single-sample step relative to the local level: a seam would stand far out.
    let mut worst = 0.0f32;
    for i in 0..24 {
        let on = (i % 2) as f32;
        m.set_scene(on, 1.0 - on, on, (i % 5) as u8);
        let x = side(&listen(&mut m, 0.5), 0);
        let level = rms(&x).max(1.0e-4);
        for w in x.windows(2) {
            worst = worst.max((w[1] - w[0]).abs() / level);
        }
    }
    println!("largest step {worst:.2} x rms");
    assert!(worst < 4.5, "{worst}");

    m.set_volume(0.0, 1.0);
    let x = listen(&mut m, 1.0);
    let steps = x.chunks(2).map(|f| f[0]).collect::<Vec<_>>();
    assert!(steps.windows(2).all(|w| (w[1] - w[0]).abs() < 0.2));
    assert_eq!(peak(&x[RATE as usize..]), 0.0, "muted means silent");
    m.set_volume(1.0, 1.0);
    assert!(rms(&listen(&mut m, 1.0)) > 1.0e-3);
}

#[test]
fn the_worst_battle_stays_clean_at_any_rate() {
    for rate in [0, 8_000, 22_050, 44_100, 48_000, 96_000, 192_000, u32::MAX] {
        let mut m = Mixer::new(rate);
        m.set_scene(1.0, 1.0, 1.0, 255);
        let mut out = [0.0f32; 938];
        let (mut pinned, mut total) = (0, 0);
        for i in 0..260 {
            m.play(CUES[i % 14], (i % 5) as f32 * 0.5 - 1.0, 1.0);
            m.play(CUES[(i * 5 + 1) % 14], 0.0, 1.0);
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
fn hostile_numbers_are_harmless() {
    let mut m = Mixer::new(44_100);
    let bad = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -7.0, 1.0e30];
    let mut out = [0.0f32; 333];
    for (i, a) in bad.into_iter().cycle().take(200).enumerate() {
        let b = bad[(i / 5) % 5];
        m.set_scene(a, b, a, (i * 37) as u8);
        m.set_volume(b, a);
        m.play(CUES[i % 14], a, b);
        m.render(&mut out[..i]);
        assert!(out.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
    }
    m.render(&mut []);
    m.set_scene(0.5, 0.2, 0.2, 1);
    m.set_volume(1.0, 1.0);
    assert!(rms(&listen(&mut m, 3.0)) > 1.0e-3);
}

#[test]
fn output_does_not_depend_on_buffer_size() {
    let render = |size: usize| {
        let mut m = Mixer::new(RATE);
        m.set_scene(0.7, 0.4, 0.8, 3);
        m.play(Cue::Cannon, -0.3, 1.0);
        let mut out = vec![0.0; RATE as usize * 2];
        out.chunks_mut(size).for_each(|c| m.render(c));
        out
    };
    let whole = render(RATE as usize * 2);
    for size in [2, 128, 256, 882, 2048] {
        assert!(render(size) == whole, "{size}");
    }
}

#[test]
fn cpu_cost_leaves_room_for_the_game() {
    let mut m = Mixer::new(RATE);
    m.set_scene(1.0, 1.0, 1.0, 4);
    listen(&mut m, 8.0);
    let mut out = [0.0f32; 256];
    let mut times = Vec::with_capacity(20 * RATE as usize / 128);
    let begin = Instant::now();
    for i in 0..20 * RATE as usize / 128 {
        if i % 140 == 0 {
            m.play(CUES[(i / 140) % 14], 0.2, 1.0);
        }
        let t = Instant::now();
        m.render(&mut out);
        times.push(t.elapsed().as_secs_f64() * 1.0e6);
    }
    let spent = begin.elapsed().as_secs_f64();
    // The very worst belongs to the operating system, so judge by one callback in a thousand.
    times.sort_by(f64::total_cmp);
    println!(
        "cpu: {:.2} % of one core in this profile, median {:.0} us and 99.9th percentile {:.0} us per 128 frames (2667 us)",
        spent / 20.0 * 100.0,
        times[times.len() / 2],
        times[times.len() * 999 / 1000],
    );
    assert!(spent < 20.0 * 0.35, "{spent} s for 20 s of sound");
}

#[test]
fn every_rate_plays_the_same_voyage() {
    let hear = |rate: u32| {
        let mut m = Mixer::new(rate);
        m.set_scene(0.7, 0.4, 0.2, 2);
        let mut out = vec![0.0; rate as usize * 2 * 20];
        m.render(&mut out);
        let calm = db(rms(&out));
        m.play(Cue::Cannon, 0.0, 0.8);
        let mut out = vec![0.0; rate as usize];
        m.render(&mut out);
        (calm, db(rms(&out)))
    };
    let usual = hear(RATE);
    for rate in [22_050, 44_100, 96_000, 192_000] {
        let here = hear(rate);
        println!("{rate}: {here:.1?} dB against {usual:.1?} dB");
        assert!((here.0 - usual.0).abs() < 3.0 && (here.1 - usual.1).abs() < 3.0);
    }
}

/// Two-second levels in dB of one fixed voyage, taken before songs, voices and horns existed.
const FIRST_VOYAGE: [f32; 12] = [
    -23.73, -26.07, -26.82, -25.19, -26.86, -20.45, -17.07, -18.10, -17.50, -17.68, -22.85, -21.44,
];

#[test]
fn later_instruments_leave_the_first_voyage_alone() {
    let mut m = Mixer::new(RATE);
    let mut x = Vec::new();
    m.set_scene(0.6, 0.2, 0.0, 2);
    m.play(Cue::Bell, 0.2, 0.7);
    x.extend(listen(&mut m, 10.0));
    m.set_scene(1.0, 0.6, 0.9, 3);
    for cue in [Cue::EnemyCannon, Cue::Cannon, Cue::HullHit, Cue::Collect] {
        m.play(cue, -0.4, 0.9);
        x.extend(listen(&mut m, 2.5));
    }
    m.set_volume(0.8, 0.5);
    x.extend(listen(&mut m, 4.0));
    // The bits are for comparing two builds on one machine; the levels hold everywhere.
    let print = x.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, v| {
        (h ^ v.to_bits() as u64).wrapping_mul(0x0100_0000_01b3)
    });
    let levels: Vec<f32> = x.chunks(RATE as usize * 4).map(|c| db(rms(c))).collect();
    println!("first voyage {print:016x} {levels:.2?}");
    for (now, then) in levels.iter().zip(FIRST_VOYAGE) {
        assert!((now - then).abs() < 0.1, "{levels:.2?}");
    }
}
