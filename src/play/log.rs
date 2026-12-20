//! Local resume points are separate from the signed crew log. Neither peers nor
//! exhibition voyages can replace the player's saved world.
use super::*;
use rkyv::{Archive, Deserialize, Serialize, rancor::Error, util::AlignedVec};

const VERSION: u32 = u32::from_le_bytes(*b"LOG1");
#[derive(Archive, Serialize, Deserialize)]
struct OnDisk {
    version: u32,
    best: u32,
    visits: u32,
    lamps: u32,
    prefs: Preferences,
    world: Vec<u8>,
}
impl OnDisk {
    fn decode(data: &[u8]) -> Option<Self> {
        if data.is_empty() || data.len() > wire::LIMIT + 128 {
            return None;
        }
        let mut bytes = AlignedVec::<16>::with_capacity(data.len());
        bytes.extend_from_slice(data);
        let file = rkyv::from_bytes::<Self, Error>(&bytes).ok()?;
        let p = file.prefs;
        if file.version != VERSION
            || p.master > 10
            || p.music > 10
            || !(8..=12).contains(&p.ui)
            || file.lamps > 100_000_000
            || file.visits > 100_000_000
            || file.best > 1_000_000_000
        {
            return None;
        }
        Some(file)
    }
}

impl Voyage {
    /// Check an older on-disk checkpoint before rotating it into the backup.
    pub fn valid_checkpoint(data: &[u8]) -> bool {
        OnDisk::decode(data).is_some_and(|header| wire::unseal(&header.world).is_some())
    }
    pub fn save_game(&mut self) -> Option<Vec<u8>> {
        self.request_save = false;
        if self.crew.role == Role::Guest || self.home.is_some() {
            return None;
        }
        self.checkpoint()
    }
    /// A visiting player saves personal unlocks/settings along with the
    /// parked home world. Never serialize a remote captain's world as ours.
    pub fn checkpoint(&mut self) -> Option<Vec<u8>> {
        self.request_save = false;
        let frame = self
            .home
            .as_ref()
            .map_or_else(|| self.live.frame(), |a| a.game.frame());
        let world = wire::snapshot(frame, 0, 0, 0);
        wire::unseal(&world)?;
        let header = OnDisk {
            version: VERSION,
            best: self.best,
            visits: self.visits,
            lamps: self.collected,
            prefs: self.prefs,
            world,
        };
        let encoded = rkyv::to_bytes::<Error>(&header).ok()?;
        self.saved_at = frame.tick;
        Some(encoded.to_vec())
    }
    pub fn load_game(&mut self, data: &[u8]) -> bool {
        let Some(file) = OnDisk::decode(data) else {
            return false;
        };
        if self.crew.role != Role::Solo || !self.restore(&file.world) {
            return false;
        }
        let p = file.prefs;
        self.prefs = p;
        self.volume();
        self.collected = self.collected.max(file.lamps);
        self.best = self.best.max(file.best);
        self.visits = self.visits.max(file.visits);
        self.page = Page::Sail;
        self.stress = false;
        self.self_steer = false;
        self.idle = 0.;
        self.voyage_start = self.display.tick;
        self.request_save = false;
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resume_at_sea() {
        let mut a = Voyage::new(77);
        a.interact();
        a.collected = 9;
        a.best = 2600;
        a.visits = 4;
        for _ in 0..300 {
            a.advance(0.025, 1.6);
        }
        a.prefs.master = 5;
        a.prefs.caps = true;
        let file = a.save_game().unwrap();
        let mut b = Voyage::new(81);
        assert!(b.load_game(&file));
        assert_eq!(a.live.frame(), b.live.frame());
        assert_eq!(a.prefs, b.prefs);
        assert_eq!((b.best, b.visits, b.collected), (2600, 4, 9));
        assert!(!b.demo());
        let frame = b.live.frame().clone();
        for n in 0..file.len() {
            assert!(!b.load_game(&file[..n]));
        }
        assert_eq!(*b.live.frame(), frame);
        b.enter_demo(true);
        for _ in 0..20 {
            b.advance(0.1, 1.6);
        }
        assert_eq!(b.save_game().unwrap(), file);
        b.link(Role::Guest, 3, 9, 400);
        assert_eq!(b.save_game(), None);
        assert!(!b.load_game(&file));
    }
}
