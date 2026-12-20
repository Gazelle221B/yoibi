//! Renders a short voyage to a WAV file: `cargo run -p sound --example demo -- <out.wav>`.
//! Nothing is played back. Levels are printed so a mix can be judged without listening.
use sound::{Cue, Mixer};
use std::io::{BufWriter, Write};
use std::time::Instant;

const RATE: u32 = 48_000;
const SECONDS: usize = 96;
const FRAMES: usize = 800;

/// Seconds, then speed, storm, danger, cargo. Values between rows are interpolated.
const VOYAGE: [(f32, f32, f32, f32, u8); 12] = [
    (0.0, 0.15, 0.05, 0.0, 0),
    (8.0, 0.6, 0.08, 0.0, 0),
    (20.0, 0.5, 0.10, 0.0, 1),
    (26.0, 0.7, 0.18, 0.10, 2),
    (33.0, 0.8, 0.35, 0.30, 3),
    (38.0, 1.0, 0.55, 0.85, 3),
    (52.0, 0.9, 0.70, 1.00, 3),
    (63.0, 0.9, 0.60, 0.90, 3),
    (67.0, 0.7, 0.25, 0.0, 3),
    (80.0, 0.4, 0.08, 0.0, 3),
    (86.0, 0.1, 0.05, 0.0, 0),
    (96.0, 0.0, 0.05, 0.0, 0),
];
const EVENTS: [(f32, Cue, f32, f32); 30] = [
    (0.8, Cue::Bell, 0.2, 0.6),
    (4.0, Cue::Sail, -0.1, 0.9),
    (19.5, Cue::Collect, 0.3, 1.0),
    (25.5, Cue::Collect, -0.4, 1.0),
    (32.0, Cue::Collect, 0.1, 1.0),
    (35.0, Cue::Signal, -0.7, 0.8),
    (38.5, Cue::EnemyCannon, 0.8, 0.9),
    (40.0, Cue::Splash, 0.6, 0.8),
    (41.6, Cue::Cannon, 0.3, 1.0),
    (42.9, Cue::Splash, 0.7, 0.4),
    (44.2, Cue::EnemyCannon, 0.6, 1.0),
    (45.3, Cue::HullHit, 0.2, 0.9),
    (47.0, Cue::Thunder, -0.3, 0.9),
    (49.5, Cue::Cannon, 0.4, 1.0),
    (49.62, Cue::Cannon, -0.2, 0.9),
    (50.6, Cue::EnemyHit, 0.6, 1.0),
    (53.0, Cue::EnemyCannon, -0.8, 1.0),
    (54.2, Cue::Splash, -0.5, 1.0),
    (56.0, Cue::Cannon, -0.5, 1.0),
    (57.0, Cue::EnemyHit, -0.6, 1.0),
    (60.0, Cue::Cannon, -0.4, 1.0),
    (61.0, Cue::EnemyHit, -0.5, 1.0),
    (61.5, Cue::Sink, -0.5, 1.0),
    (71.0, Cue::Repair, 0.1, 0.9),
    (74.0, Cue::Ui, 0.0, 0.8),
    (74.6, Cue::Ui, 0.0, 0.8),
    (79.0, Cue::Signal, 0.4, 0.5),
    (84.0, Cue::Bank, 0.0, 1.0),
    (85.2, Cue::Bell, 0.3, 0.5),
    (90.0, Cue::Sail, 0.0, 0.4),
];

fn main() -> std::io::Result<()> {
    let Some(path) = std::env::args_os().nth(1) else {
        eprintln!("usage: demo <out.wav>");
        std::process::exit(2);
    };
    let mut mixer = Mixer::new(RATE);
    let mut sound = vec![0.0f32; RATE as usize * SECONDS * 2];
    let mut next = 0;
    let begin = Instant::now();
    for (i, part) in sound.chunks_mut(FRAMES * 2).enumerate() {
        let now = (i * FRAMES) as f32 / RATE as f32;
        let leg = VOYAGE.iter().rposition(|v| v.0 <= now).unwrap_or(0);
        let (a, b) = (VOYAGE[leg], VOYAGE[(leg + 1).min(VOYAGE.len() - 1)]);
        let t = ((now - a.0) / (b.0 - a.0).max(0.001)).clamp(0.0, 1.0);
        let mix = |a: f32, b: f32| a + (b - a) * t;
        mixer.set_scene(mix(a.1, b.1), mix(a.2, b.2), mix(a.3, b.3), a.4);
        mixer.set_volume(1.0, 1.0);
        while next < EVENTS.len() && EVENTS[next].0 <= now {
            let (_, cue, pan, gain) = EVENTS[next];
            mixer.play(cue, pan, gain);
            next += 1;
        }
        // The last moments fade so the file ends on the sea, not on a cut.
        if now > SECONDS as f32 - 3.0 {
            mixer.set_volume(((SECONDS as f32 - now - 0.2) / 2.8).clamp(0.0, 1.0), 1.0);
        }
        mixer.render(part);
    }
    let spent = begin.elapsed().as_secs_f32();

    println!(" time   rms dB  peak dB");
    for (i, part) in sound.chunks(RATE as usize * 4).enumerate() {
        let rms = (part.iter().map(|x| x * x).sum::<f32>() / part.len() as f32).sqrt();
        let peak = part.iter().fold(0.0f32, |a, x| a.max(x.abs()));
        let bar = (48.0 + 20.0 * rms.max(1.0e-5).log10()).max(0.0) as usize;
        println!(
            "{:4} s  {:6.1}  {:6.1}  {}",
            i * 2,
            20.0 * rms.max(1.0e-9).log10(),
            20.0 * peak.max(1.0e-9).log10(),
            "#".repeat(bar)
        );
    }
    println!(
        "{SECONDS} s rendered in {spent:.2} s: {:.2} % of one core",
        spent / SECONDS as f32 * 100.0
    );

    let mut file = BufWriter::new(std::fs::File::create(path)?);
    let bytes = sound.len() as u32 * 2;
    file.write_all(b"RIFF")?;
    file.write_all(&(36 + bytes).to_le_bytes())?;
    file.write_all(b"WAVEfmt ")?;
    file.write_all(&16u32.to_le_bytes())?;
    file.write_all(&1u16.to_le_bytes())?;
    file.write_all(&2u16.to_le_bytes())?;
    file.write_all(&RATE.to_le_bytes())?;
    file.write_all(&(RATE * 4).to_le_bytes())?;
    file.write_all(&4u16.to_le_bytes())?;
    file.write_all(&16u16.to_le_bytes())?;
    file.write_all(b"data")?;
    file.write_all(&bytes.to_le_bytes())?;
    for x in &sound {
        file.write_all(&((x * 32_767.0).round() as i16).to_le_bytes())?;
    }
    file.flush()
}
