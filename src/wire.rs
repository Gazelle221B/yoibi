//! Validated rkyv datagrams shared by native saves and Mist peer packets.
//! Time, counts and positions are checked after the archive has been validated.
//! A host runs the only physics world. A guest owns a small interpolation buffer.
use chart::{BOUNDARY, Frame, Helm, MAX_FOES, MAX_SHOTS, Vessel, wrap};
use glam::Vec3;
use rkyv::{Archive, Deserialize, Serialize, rancor::Error, util::AlignedVec};
use std::collections::VecDeque;
pub const LIMIT: usize = 8192;
const FORMAT: u32 = u32::from_le_bytes(*b"YB04");
#[derive(Clone, Debug, Archive, Serialize, Deserialize)]
pub struct Snapshot {
    format: u32,
    pub state: Frame,
    pub song: u8,
    pub start: u64,
    pub chorus: u8,
}
#[derive(Clone, Copy, Debug, Archive, Serialize, Deserialize)]
pub struct Orders {
    format: u32,
    pub seq: u32,
    pub input: Helm,
    pub tap: u32,
}
fn bounded(v: f32, n: f32) -> bool {
    v.is_finite() && v.abs() <= n
}
fn vessel(v: &Vessel) -> bool {
    bounded(v.x, BOUNDARY + 420.)
        && bounded(v.z, BOUNDARY + 420.)
        && bounded(v.y, 128.)
        && bounded(v.yaw, 100000.)
        && bounded(v.roll, 4.)
        && bounded(v.pitch, 4.)
        && bounded(v.hp, 200.)
        && bounded(v.speed, 90.)
        && bounded(v.flash, 6.)
        && v.cooldown.iter().all(|x| bounded(*x, 30.))
}
fn credible(f: &Frame) -> bool {
    // A boarded lantern has no corresponding station. Each requires a kill.
    let gathered = f.taken.iter().filter(|b| **b).count() as u32;
    f.tick <= 60 * 60 * 24 * 365
        && (f.time - (f.tick as f64 / 60.) as f32).abs() < 0.12
        && f.sail <= 2
        && f.cargo <= chart::MAX_CARGO
        && (gathered..=gathered.saturating_add(f.kills)).contains(&u32::from(f.cargo))
        && bounded(f.rudder, 1.1)
        && bounded(f.gathering, 1.01)
        && bounded(f.storm, 1.01)
        && bounded(f.sinking, 4.)
        && f.nearby.is_none_or(|i| i < 4)
        && vessel(&f.ship)
        && f.ship.id == 1
        && f.enemies.len() <= MAX_FOES
        && f.enemies.iter().enumerate().all(|(i, v)| {
            (2..=5).contains(&v.id) && vessel(v) && f.enemies[..i].iter().all(|a| a.id != v.id)
        })
        && f.shots.len() <= MAX_SHOTS
        && f.shots.iter().all(|s| {
            s.p.into_iter().all(|x| bounded(x, 3000.)) && s.v.into_iter().all(|x| bounded(x, 300.))
        })
        && f.events.len() <= 32
        && f.events.iter().all(|e| {
            (e.kind != chart::EventKind::Prize
                || (1..=u32::from(chart::MAX_CARGO)).contains(&e.value))
                && e.time >= f.time - 3.
                && e.time <= f.time + 0.015
                && e.p.into_iter().all(|x| bounded(x, 3000.))
                && e.dir.into_iter().all(|x| bounded(x, 512.))
        })
        && f.tide >= f.voyages
        && f.tide <= chart::MAX_TIDE
        && bounded(f.storm_offset, f.time + std::f32::consts::TAU / 0.003)
        && f.dawn_tick <= f.tick
        && (f.dawn() || f.dawn_tick == 0 && f.next_dusk_ticks == 0)
        && f.next_dusk_ticks <= 90
        && f.night_lamps <= 20
        && f.squall_ticks <= 600
        && f.pursuit_ticks <= 2700
        && f.night_score < 3000000000
        && f.voyages < 1000000
        && f.kills < 1000000
        && f.losses < 1000000
        && f.total_score < 1000000000
        && f.banked < 4000000
}
fn aligned(buf: &[u8]) -> Option<AlignedVec<16>> {
    if buf.is_empty() || buf.len() > LIMIT {
        return None;
    }
    let mut b = AlignedVec::with_capacity(buf.len());
    b.extend_from_slice(buf);
    Some(b)
}
pub fn snapshot(state: &Frame, song: u8, start: u64, chorus: u8) -> Vec<u8> {
    let data = Snapshot {
        format: FORMAT,
        state: state.clone(),
        song,
        start,
        chorus,
    };
    rkyv::to_bytes::<Error>(&data)
        .map(|b| b.to_vec())
        .unwrap_or_default()
}
pub fn unseal(buf: &[u8]) -> Option<Snapshot> {
    let bytes = aligned(buf)?;
    // Validate byte ranges and vector lengths before allocating the live state.
    let a = rkyv::access::<rkyv::Archived<Snapshot>, Error>(&bytes).ok()?;
    if a.format != FORMAT
        || a.state.enemies.len() > MAX_FOES
        || a.state.events.len() > 32
        || a.state.shots.len() > MAX_SHOTS
    {
        return None;
    }
    let x = rkyv::deserialize::<Snapshot, Error>(a).ok()?;
    (credible(&x.state)
        && usize::from(x.song) <= crate::songs::LIST.len()
        && x.start <= x.state.tick + 600
        && x.chorus <= 15)
        .then_some(x)
}
pub fn controls(input: Helm, seq: u32, tap: u32) -> Vec<u8> {
    rkyv::to_bytes::<Error>(&Orders {
        format: FORMAT,
        input,
        seq,
        tap,
    })
    .map(|b| b.to_vec())
    .unwrap_or_default()
}
pub fn read_orders(data: &[u8]) -> Option<Orders> {
    if data.len() > 128 {
        return None;
    }
    let x = rkyv::from_bytes::<Orders, Error>(&aligned(data)?).ok()?;
    let h = x.input;
    (x.format == FORMAT
        && h.sail <= 2
        && bounded(h.rudder, 1.)
        && h.aim.iter().all(|v| bounded(*v, 0.89))
        && h.elevation.iter().all(|v| bounded(*v, 0.42)))
    .then_some(x)
}
#[derive(Default)]
pub struct Crewmate {
    command: Option<Orders>,
    age: f32,
}
impl Crewmate {
    pub fn accept(&mut self, x: Orders) -> bool {
        if self
            .command
            .is_some_and(|v| x.seq.wrapping_sub(v.seq).wrapping_sub(1) >= i32::MAX as u32)
        {
            return false;
        }
        self.command = Some(x);
        self.age = 0.;
        true
    }
    pub fn helm(&mut self, dt: f32) -> Option<Helm> {
        self.age += dt;
        self.command.filter(|_| self.age < 0.42).map(|v| v.input)
    }
    pub fn beat(&self) -> u32 {
        self.command.map_or(0, |x| x.tap)
    }
}
#[derive(Default)]
pub struct Stream {
    queue: VecDeque<Frame>,
    cursor: f64,
    pub age: f32,
    pub dropped: u32,
}
impl Stream {
    pub fn push(&mut self, f: Frame) -> bool {
        if let Some(last) = self.queue.back() {
            if f.tick <= last.tick || last.seed != f.seed {
                self.dropped += 1;
                return false;
            }
            if f.tick - last.tick > 90 {
                self.queue.clear();
            }
        }
        if self.queue.is_empty() {
            self.cursor = f.tick as f64;
        }
        self.age = 0.;
        self.queue.push_back(f);
        while self.queue.len() > 12 {
            self.queue.pop_front();
        }
        true
    }
    pub fn latest(&self) -> Option<&Frame> {
        self.queue.back()
    }
    pub fn sample(&mut self, dt: f32, out: &mut Frame) -> bool {
        self.age += dt;
        let Some(last) = self.queue.back() else {
            return false;
        };
        let edge = last.tick as f64;
        let k = (edge - 6. - self.cursor) * 0.055;
        let speed = if self.queue.len() < 3 && edge - self.cursor < 4. && self.age < 0.13 {
            0.
        } else {
            (1. + k).clamp(0.72, 1.55)
        };
        self.cursor = (self.cursor + speed * 60. * dt as f64)
            .clamp(self.queue.front().unwrap().tick as f64, edge);
        while self.queue.len() > 1 && self.queue[1].tick as f64 <= self.cursor {
            self.queue.pop_front();
        }
        let a = &self.queue[0];
        out.clone_from(a);
        if let Some(b) = self.queue.get(1) {
            let u = ((self.cursor - a.tick as f64) / (b.tick - a.tick) as f64) as f32;
            blend(out, b, u);
        }
        true
    }
}
fn mix_v(a: &mut Vessel, b: &Vessel, u: f32) {
    if a.pos().distance_squared(b.pos()) > 36. * 36. {
        return;
    }
    let p = a.xyz().lerp(b.xyz(), u);
    a.x = p.x;
    a.y = p.y;
    a.z = p.z;
    a.yaw = wrap(a.yaw + wrap(b.yaw - a.yaw) * u);
    a.pitch += (b.pitch - a.pitch) * u;
    a.roll += (b.roll - a.roll) * u;
    a.speed += (b.speed - a.speed) * u;
}
pub fn blend(out: &mut Frame, new: &Frame, u: f32) {
    if new.seed != out.seed || new.losses != out.losses {
        return;
    }
    mix_v(&mut out.ship, &new.ship, u);
    for v in &mut out.enemies {
        if let Some(peer) = new.enemies.iter().find(|e| e.id == v.id) {
            mix_v(v, peer, u);
        }
    }
    for q in &mut out.shots {
        if let Some(b) = new.shots.iter().find(|s| s.id == q.id) {
            q.p = Vec3::from_array(q.p)
                .lerp(Vec3::from_array(b.p), u)
                .to_array();
        }
    }
    out.time += (new.time - out.time) * u;
    out.gathering += (new.gathering - out.gathering) * u;
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn expanded_songbook_preserves_the_save_format_and_bounds_song_ids() {
        let game = tide::Game::new(2026);
        assert_eq!(FORMAT, u32::from_le_bytes(*b"YB04"));
        for song in [0, 1, 12, 13, 14, 15] {
            let restored = unseal(&snapshot(game.frame(), song, 0, 0)).unwrap();
            assert_eq!(restored.song, song);
            assert_eq!(&restored.state, game.frame());
        }
        assert!(unseal(&snapshot(game.frame(), 16, 0, 0)).is_none());
        assert!(unseal(&snapshot(game.frame(), u8::MAX, 0, 0)).is_none());
    }
    #[test]
    fn checked_snapshots() {
        let mut g = tide::Game::new(19);
        g.set_stress();
        for i in 0..7200 {
            g.step(tide::autopilot_with_chart(g.frame(), g.chart()));
            if i % 3 == 0 {
                let x = snapshot(g.frame(), 9, 0, 0);
                assert!(x.len() <= LIMIT);
                assert_eq!(
                    unseal(&x)
                        .unwrap_or_else(|| panic!("tick {i} {:?}", g.frame()))
                        .state,
                    *g.frame()
                );
            }
        }
        let mut bad = g.frame().clone();
        bad.nearby = Some(4);
        assert!(unseal(&snapshot(&bad, 1, 0, 0)).is_none());
        bad.nearby = None;
        bad.ship.yaw = f32::NAN;
        assert!(unseal(&snapshot(&bad, 1, 0, 0)).is_none());
        assert!(unseal(&[0; 460]).is_none());
        assert!(unseal(&vec![42; LIMIT + 4]).is_none());
    }
    #[test]
    fn reorder_seats_and_timeout() {
        let mut x = Crewmate::default();
        let cmd = Helm {
            fire: [true, false],
            ..Default::default()
        };
        assert!(x.accept(read_orders(&controls(cmd, 55, 0)).unwrap()));
        assert!(!x.accept(read_orders(&controls(cmd, 54, 0)).unwrap()));
        assert!(!x.accept(read_orders(&controls(cmd, 55, 0)).unwrap()));
        assert_eq!(x.helm(0.1), Some(cmd));
        assert_eq!(x.helm(0.34), None);
        assert!(
            read_orders(&controls(
                Helm {
                    rudder: f32::NAN,
                    ..cmd
                },
                56,
                1
            ))
            .is_none()
        );
    }
    #[test]
    fn interpolates_wrap_and_drops_late_frames() {
        let mut s = Stream::default();
        let mut f = tide::Game::new(16).frame().clone();
        f.ship.yaw = 3.12;
        assert!(s.push(f.clone()));
        f.tick = 6;
        f.ship.x = 3.;
        f.ship.yaw = -3.12;
        assert!(s.push(f.clone()));
        assert!(!s.push(f.clone()));
        f.tick = 12;
        assert!(s.push(f.clone()));
        assert!(s.sample(0.04, &mut f));
        assert!(f.ship.yaw.abs() > 3.1);
        assert!((0.2..2.8).contains(&f.ship.x));
        for _ in 0..20 {
            s.sample(0.04, &mut f);
        }
        assert_eq!(f.tick, 12);
    }
}
