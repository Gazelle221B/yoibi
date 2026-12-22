//! Names of the recordings that an optional pak may bring. Without them every cue is synthesized.

/// Sets of one-shot recordings. Each holds up to [`VARIANTS`] takes, one chosen at random.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pool {
    Cannon,
    EnemyCannon,
    Splash,
    /// Shot striking timber, the player's hull or another.
    Hit,
    Sink,
    Thunder,
    Bell,
    /// Timber working, now and then while sailing.
    Creak,
    Gull,
    /// Mugs, dice and coins while the tavern is open.
    Tavern,
}
pub const POOLS: usize = 10;
pub const VARIANTS: usize = 8;
const POOL_NAMES: [(Pool, &str); POOLS] = [
    (Pool::Cannon, "cannon"),
    (Pool::EnemyCannon, "enemy-cannon"),
    (Pool::Splash, "splash"),
    (Pool::Hit, "hit"),
    (Pool::Sink, "sink"),
    (Pool::Thunder, "thunder"),
    (Pool::Bell, "bell"),
    (Pool::Creak, "creak"),
    (Pool::Gull, "gull"),
    (Pool::Tavern, "tavern"),
];

/// Recorded loops under the voyage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bed {
    /// The open sea heard from the deck.
    Deck,
    Wind,
    Rain,
    /// Waves on a shore close by.
    Surf,
    /// A shore at night.
    Crickets,
    /// Gulls over the harbour.
    Gulls,
    Crowd,
    Fire,
}
pub const BEDS: usize = 8;
const BED_NAMES: [(Bed, &str); BEDS] = [
    (Bed::Deck, "deck"),
    (Bed::Wind, "wind"),
    (Bed::Rain, "rain"),
    (Bed::Surf, "surf"),
    (Bed::Crickets, "crickets"),
    (Bed::Gulls, "gulls"),
    (Bed::Crowd, "crowd"),
    (Bed::Fire, "fire"),
];

/// A place for one recording in the mixer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stock {
    /// A pool and the take in it, 0 to [`VARIANTS`] - 1.
    Shot(Pool, u8),
    Bed(Bed),
}

impl Stock {
    /// Finds the place of a pak entry: `sfx/<pool>-<01..08>.ogg` or `bed/<bed>.ogg`. Anything
    /// else, such as a texture, belongs to somebody else.
    pub fn from_name(name: &str) -> Option<Stock> {
        let name = name.strip_suffix(".ogg")?;
        if let Some(bed) = name.strip_prefix("bed/") {
            let (bed, _) = BED_NAMES.iter().find(|(_, n)| *n == bed)?;
            return Some(Stock::Bed(*bed));
        }
        let (pool, take) = name.strip_prefix("sfx/")?.rsplit_once('-')?;
        let (pool, _) = POOL_NAMES.iter().find(|(_, n)| *n == pool)?;
        if take.len() != 2 || !take.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let take: u8 = take.parse().ok()?;
        (1..=VARIANTS as u8)
            .contains(&take)
            .then(|| Stock::Shot(*pool, take - 1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_are_found_by_name() {
        assert_eq!(
            Stock::from_name("sfx/enemy-cannon-03.ogg"),
            Some(Stock::Shot(Pool::EnemyCannon, 2))
        );
        assert_eq!(
            Stock::from_name("sfx/cannon-08.ogg"),
            Some(Stock::Shot(Pool::Cannon, 7))
        );
        assert_eq!(
            Stock::from_name("bed/deck.ogg"),
            Some(Stock::Bed(Bed::Deck))
        );
        for other in [
            "sfx/cannon-09.ogg",
            "sfx/cannon-00.ogg",
            "sfx/cannon-1.ogg",
            "sfx/cannons-01.ogg",
            "sfx/cannon-01.png",
            "bed/sea.ogg",
            "tex/sky.png",
            "cannon-01.ogg",
        ] {
            assert_eq!(Stock::from_name(other), None, "{other}");
        }
        for (pool, name) in POOL_NAMES {
            let found = Stock::from_name(&format!("sfx/{name}-01.ogg"));
            assert_eq!(found, Some(Stock::Shot(pool, 0)));
            assert_eq!(
                pool as usize,
                POOL_NAMES.iter().position(|(p, _)| *p == pool).unwrap()
            );
        }
        for (i, (bed, _)) in BED_NAMES.iter().enumerate() {
            assert_eq!(*bed as usize, i);
        }
    }
}
