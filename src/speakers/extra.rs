//! Opens the optional `yoibi.pak` and decodes the recordings in it, away from the game's thread.
//!
//! The pak is not part of this repository or of public builds. Without it, or with a broken one,
//! the mixer synthesizes everything as it always has.
use rayon::prelude::*;
use sound::{Clip, Stock};

/// The file's place beside the program, as for the songs.
pub const FILE: &str = "assets/yoibi.pak";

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
