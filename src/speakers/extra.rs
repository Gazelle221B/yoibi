//! Opens the optional `yoibi.pak` and decodes the recordings in it, away from the game's thread.
//!
//! The pak is not part of this repository or of public builds. Without it, or with a broken one,
//! the mixer synthesizes everything as it always has.
use rayon::prelude::*;
use sound::{Clip, Stock};

/// Every recording of the pak that this game knows a place for. Entries for other parts of the
/// game, such as textures, are left for them; a recording that will not decode is skipped.
pub fn unpack(bytes: &[u8]) -> Result<Vec<(Stock, Clip)>, String> {
    let pak = pak::Pak::parse(bytes)?;
    let wanted: Vec<(Stock, &pak::Entry)> = pak
        .entries()
        .iter()
        .filter_map(|entry| Some((Stock::from_name(&entry.name)?, entry)))
        .collect();
    let found: Vec<(Stock, Clip)> = wanted
        .into_par_iter()
        .filter_map(|(stock, entry)| {
            let ogg = pak.read(entry).ok()?;
            Some((stock, Clip::decode(&ogg).ok()?))
        })
        .collect();
    if found.is_empty() {
        return Err("the pak holds no sound".into());
    }
    Ok(found)
}

/// Reads the pak from `YOIBI_EXTRA_PAK`, beside the program, or in the folder it was started in.
#[cfg(not(target_arch = "wasm32"))]
pub fn load() -> Result<Vec<(Stock, Clip)>, String> {
    use std::path::{Path, PathBuf};
    /// The file's place beside the program, as for the songs. The browser fetches the same path.
    const FILE: &str = "assets/yoibi.pak";
    let chosen = std::env::var_os("YOIBI_EXTRA_PAK").map(PathBuf::from);
    let installed = std::env::current_exe()
        .ok()
        .and_then(|program| Some(program.parent()?.join(FILE)));
    let path = chosen
        .into_iter()
        .chain(installed)
        .chain([Path::new(FILE).to_path_buf()])
        .find(|path| path.is_file())
        .ok_or("no pak")?;
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    unpack(&bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A complete Vorbis file that the game already ships.
    fn ogg() -> Vec<u8> {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/songs/gun.ogg");
        std::fs::read(path).unwrap()
    }

    #[test]
    fn known_recordings_are_decoded_and_the_rest_is_left() {
        let song = ogg();
        let bytes = pak::build(
            &[
                ("sfx/cannon-01.ogg", &song),
                ("bed/deck.ogg", &song),
                ("tex/sky.png", b"not for the speakers"),
                ("sfx/splash-01.ogg", b"not vorbis"),
            ],
            99,
        )
        .unwrap();
        let mut found: Vec<Stock> = unpack(&bytes)
            .unwrap()
            .into_iter()
            .map(|(s, _)| s)
            .collect();
        found.sort_by_key(|s| format!("{s:?}"));
        assert_eq!(
            found,
            [
                Stock::Bed(sound::Bed::Deck),
                Stock::Shot(sound::Pool::Cannon, 0)
            ]
        );
    }

    #[test]
    fn anything_else_is_refused_with_a_reason() {
        assert!(unpack(b"").is_err());
        assert!(unpack(b"<!DOCTYPE html><title>404</title>").is_err());
        let empty = pak::build(&[("tex/sky.png", b"png")], 1).unwrap();
        assert!(unpack(&empty).unwrap_err().contains("no sound"));
        let mut broken = pak::build(&[("bed/deck.ogg", &ogg())], 1).unwrap();
        let end = broken.len() - 1;
        broken[end] ^= 1;
        assert!(unpack(&broken).is_err());
    }
}

/// Levels with and without the pak, for tuning by ear's proxy. Run with the pak at hand:
/// `YOIBI_EXTRA_PAK=<path> cargo test --release --lib levels_with_the_pak -- --ignored --nocapture`
#[cfg(test)]
mod levels {
    use sound::{Cue, Mixer};

    fn db(x: f32) -> f32 {
        20.0 * x.max(1.0e-9).log10()
    }
    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }
    fn mixer(extras: &[(sound::Stock, sound::Clip)]) -> Mixer {
        let mut m = Mixer::new(48_000);
        for (stock, clip) in extras {
            m.stock(*stock, clip.clone());
        }
        m
    }
    fn render(m: &mut Mixer, seconds: f32) -> Vec<f32> {
        let mut out = vec![0.0; (seconds * 48_000.0) as usize * 2];
        m.render(&mut out);
        out
    }

    #[test]
    #[ignore]
    fn levels_with_the_pak() {
        let extras = super::load().expect("set YOIBI_EXTRA_PAK");
        println!("{} recordings", extras.len());
        for (speed, storm, coast, harbour, night, tavern) in [
            (0.6, 0.0, 0.0, 0.0, 1.0, 0.0),
            (0.6, 0.5, 0.0, 0.0, 1.0, 0.0),
            (0.9, 1.0, 0.0, 0.0, 1.0, 0.0),
            (0.3, 0.0, 1.0, 0.0, 1.0, 0.0),
            (0.2, 0.0, 0.5, 1.0, 0.0, 0.0),
            (0.0, 0.0, 0.0, 1.0, 1.0, 1.0),
        ] {
            let [plain, full] = [&[][..], &extras[..]].map(|extras| {
                let mut m = mixer(extras);
                m.set_scene(speed, storm, 0.0, 0);
                m.set_place(coast, harbour, night, tavern);
                render(&mut m, 8.0);
                db(rms(&render(&mut m, 20.0)))
            });
            println!(
                "speed {speed} storm {storm} coast {coast} harbour {harbour} night {night} tavern {tavern}: synth {plain:.1} dB, with pak {full:.1} dB"
            );
        }
        for (cue, gain) in [
            (Cue::Cannon, 0.75),
            (Cue::EnemyCannon, 1.0),
            (Cue::EnemyCannon, 0.3),
            (Cue::Splash, 0.84),
            (Cue::HullHit, 1.0),
            (Cue::EnemyHit, 0.6),
            (Cue::Sink, 1.0),
            (Cue::Thunder, 1.0),
            (Cue::Bell, 0.8),
        ] {
            let [plain, full] = [&[][..], &extras[..]].map(|extras| {
                let [quiet, loud] = [false, true].map(|fire| {
                    let mut m = mixer(extras);
                    m.set_scene(0.5, 0.0, 0.0, 0);
                    render(&mut m, 4.0);
                    if fire {
                        m.play(cue, 0.0, gain);
                    }
                    render(&mut m, 2.0)
                });
                let cue: Vec<f32> = loud.iter().zip(&quiet).map(|(a, b)| a - b).collect();
                // Loudest 300 ms and the peak.
                let window = 2 * 14_400;
                let most = (0..cue.len().saturating_sub(window))
                    .step_by(4800)
                    .map(|i| rms(&cue[i..i + window]))
                    .fold(0.0, f32::max);
                let peak = cue.iter().fold(0.0f32, |p, x| p.max(x.abs()));
                (db(most), db(peak))
            });
            println!(
                "{cue:?} at {gain}: synth {:.1} dB (peak {:.1}), with pak {:.1} dB (peak {:.1})",
                plain.0, plain.1, full.0, full.1
            );
        }
    }
}
