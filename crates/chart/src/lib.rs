//! Shared nautical chart, wave field, helm input and network presentation state.
//! SI units. +X east, +Y up, north = -Z. Bearings turn clockwise from north.
mod generation;
#[cfg(test)]
mod navigation_tests;
pub use generation::{Chart, STRESS_FLEET};

use glam::{Vec2, Vec3};
use rkyv::{Archive, Deserialize, Serialize};
pub const DT: f32 = 1.0 / 60.0;
/// Same inclusive ceiling as the signed fleet hello.
pub const MAX_TIDE: u32 = 1_999_999;
pub const PORT: Vec2 = Vec2::new(0.0, 0.0);
pub const PORT_RADIUS: f32 = 44.0;
pub const START: Vec2 = Vec2::new(0.0, -23.0);
pub const SALVAGE_RADIUS: f32 = 36.0;
pub const SALVAGE_SPEED: f32 = 5.4;
pub const HOLD_SECONDS: f32 = 3.0;
pub const MAX_CARGO: u8 = 4;
pub const PRIZE_RANGE: f32 = 48.0;
pub const RELOAD: f32 = 3.5;
pub const SHOT_SPEED: f32 = 70.0;
pub const GRAVITY: f32 = 9.81;
pub const MAX_SHOTS: usize = 64;
pub const MAX_FOES: usize = 3;
pub const RANGE: f32 = 260.0;
pub const BOUNDARY: f32 = 1080.0;
pub const STORM_RADIUS: f32 = 290.0;
pub const STATIONS: [Vec2; 4] = [
    Vec2::new(4.0, -283.0),
    Vec2::new(396.0, -513.0),
    Vec2::new(-220.0, -810.0),
    Vec2::new(-540.0, -238.0),
];
pub const LIGHT_NAMES: [&str; 4] = ["宵待の環", "鯨骨の門", "星降り岬", "凪の祠"];
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Isle {
    pub pos: Vec2,
    pub radius: f32,
    pub height: f32,
    pub style: u8,
}
const fn isle(x: f32, z: f32, radius: f32, height: f32, style: u8) -> Isle {
    Isle {
        pos: Vec2::new(x, z),
        radius,
        height,
        style,
    }
}
/// Island 0 is the beacon rock. 1 has a natural arch. Radii are collision proxies at sea level.
pub const ISLANDS: [Isle; 22] = [
    isle(-54.0, -73.0, 26.0, 14.0, 0),
    isle(88.0, -113.0, 37.0, 45.0, 1),
    isle(-133.0, -190.0, 41.0, 46.0, 2),
    isle(-200.0, -295.0, 57.0, 66.0, 3),
    isle(120.0, -366.0, 42.0, 33.0, 4),
    isle(-32.0, -415.0, 45.0, 53.0, 2),
    isle(455.0, -410.0, 28.0, 21.0, 3),
    isle(303.0, -642.0, 48.0, 76.0, 2),
    isle(-92.0, -712.0, 35.0, 43.0, 4),
    isle(-385.0, -563.0, 61.0, 101.0, 1),
    isle(-634.0, -332.0, 49.0, 71.0, 3),
    isle(-282.0, -88.0, 51.0, 42.0, 4),
    isle(265.0, 95.0, 92.0, 115.0, 2),
    isle(544.0, -30.0, 61.0, 68.0, 4),
    isle(-108.0, 175.0, 53.0, 67.0, 2),
    isle(-650.0, 74.0, 72.0, 126.0, 3),
    isle(684.0, -701.0, 80.0, 125.0, 1),
    isle(-638.0, -909.0, 95.0, 105.0, 4),
    isle(-393.0, 493.0, 71.0, 97.0, 3),
    isle(70.0, 646.0, 81.0, 115.0, 1),
    isle(755.0, 532.0, 106.0, 136.0, 2),
    isle(42.0, -1013.0, 68.0, 99.0, 3),
];
#[inline]
pub fn forward(yaw: f32) -> Vec2 {
    Vec2::new(yaw.sin(), -yaw.cos())
}
#[inline]
pub fn right(yaw: f32) -> Vec2 {
    Vec2::new(yaw.cos(), yaw.sin())
}
#[inline]
pub fn bearing(d: Vec2) -> f32 {
    d.x.atan2(-d.y)
}
#[inline]
pub fn wrap(a: f32) -> f32 {
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}
#[inline]
pub fn xyz(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, y, p.y)
}
/// Each row is k.x, k.z, angular frequency and amplitude. Shared directly with WGSL.
pub const SWELL: [[f32; 4]; 4] = [
    [0.04908739, 0.08502184, 0.981388, 0.90],
    [-0.154536, 0.070409, 1.290726, 0.45],
    [0.2094395, -0.21367, 1.713244, 0.22],
    [0.09512, 0.51488, 2.266374, 0.10],
];
pub fn storm_center(time: f32) -> Vec2 {
    Vec2::new(
        301.0 * (time * 0.009).cos(),
        -605.0 + 158.0 * (time * 0.015).sin(),
    )
}
pub fn storm_at(p: Vec2, time: f32) -> f32 {
    let v = ((STORM_RADIUS - p.distance(storm_center(time))) / 125.0).clamp(0.0, 1.0);
    v * v * (3.0 - 2.0 * v)
}
#[inline]
pub fn wave(p: Vec2, time: f32) -> f32 {
    let mut h = 0.0;
    for [kx, kz, w, a] in SWELL {
        h += (kx * p.x + kz * p.y - w * time).sin() * a;
    }
    h * (1.0 + 1.2 * storm_at(p, time))
}
pub fn wind(time: f32) -> Vec2 {
    forward(0.57 + (time * 0.025).sin() * 1.03)
}
pub fn bounty(n: u8) -> u32 {
    [0, 100, 250, 450, 700][n.min(4) as usize]
}
/// Signed steering in [-1,1] (starboard positive), persistent sail 0,1,2.
/// Aim per side is a horizontal bias in radians relative to its broadside;
/// elevation is in radians above horizontal. Slots 0/1 = port/starboard.
#[derive(Clone, Copy, Debug, Default, PartialEq, Archive, Serialize, Deserialize)]
pub struct Helm {
    pub rudder: f32,
    pub sail: u8,
    pub gather: bool,
    pub repair: bool,
    pub dim: bool,
    pub fire: [bool; 2],
    pub aim: [f32; 2],
    pub elevation: [f32; 2],
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Archive, Serialize, Deserialize)]
pub struct Vessel {
    pub id: u32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub speed: f32,
    pub hp: f32,
    pub cooldown: [f32; 2],
    pub flash: f32,
}
impl Vessel {
    pub fn pos(&self) -> Vec2 {
        Vec2::new(self.x, self.z)
    }
    pub fn xyz(&self) -> Vec3 {
        Vec3::new(self.x, self.y, self.z)
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Archive, Serialize, Deserialize)]
pub struct Shot {
    pub id: u32,
    pub hostile: bool,
    pub p: [f32; 3],
    pub v: [f32; 3],
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Archive, Serialize, Deserialize)]
pub enum EventKind {
    #[default]
    Sail,
    Cannon,
    EnemyCannon,
    Splash,
    HullHit,
    EnemyHit,
    EnemySunk,
    Sunk,
    Collect,
    Bank,
    Repair,
    Respawn,
    Ground,
    Boundary,
    Prize,
}
/// Latest effects (ring, including roughly the last 1 s). Unique increasing seq per session.
#[derive(Clone, Copy, Debug, Default, PartialEq, Archive, Serialize, Deserialize)]
pub struct Event {
    pub seq: u32,
    pub time: f32,
    pub kind: EventKind,
    pub p: [f32; 3],
    pub dir: [f32; 3],
    pub value: u32,
}
/// Transmitted state. All time-dependent observations are in simulation seconds.
#[derive(Clone, Debug, Default, PartialEq, Archive, Serialize, Deserialize)]
pub struct Frame {
    pub tick: u64,
    pub time: f32,
    pub seed: u32,
    pub tide: u32,
    pub storm_offset: f32,
    pub dawn_tick: u64,
    pub next_dusk_ticks: u16,
    pub ship: Vessel,
    pub enemies: Vec<Vessel>,
    pub shots: Vec<Shot>,
    pub events: Vec<Event>,
    pub sail: u8,
    pub rudder: f32,
    pub cargo: u8,
    pub taken: [bool; 4],
    /// Index into the seeded chart’s stations in range, otherwise None
    pub nearby: Option<u8>,
    pub gathering: f32,
    pub repairing: bool,
    pub dimmed: bool,
    pub storm: f32,
    pub sinking: f32,
    pub total_score: u32,
    pub banked: u32,
    pub voyages: u32,
    /// Progress in the current night, capped at dawn (20 lights).
    pub night_lamps: u8,
    /// Watch and squall bonuses only. Bank events and total_score stay unscaled.
    pub night_score: u32,
    /// Cumulative qualifying storm exposure this voyage, up to 600 steps.
    pub squall_ticks: u16,
    /// Steps carrying two or more lights while visible and below the fleet cap.
    pub pursuit_ticks: u16,
    pub kills: u32,
    pub losses: u32,
}
impl Frame {
    pub fn storm_time(&self) -> f32 {
        self.time + self.storm_offset
    }
    pub fn wave(&self, p: Vec2) -> f32 {
        let h: f32 = SWELL
            .iter()
            .map(|[x, z, w, a]| (x * p.x + z * p.y - w * self.time).sin() * a)
            .sum();
        h * (1.
            + 1.2
                * if self.dawn() {
                    0.
                } else {
                    storm_at(p, self.storm_time())
                })
    }

    /// The watch in which the haul started determines the payout. Round
    /// the two bonuses separately, including for the pending HUD preview.
    pub fn haul_bonus(&self) -> u32 {
        let points = bounty(self.cargo);
        let quarters = [0, 1, 2, 4, 8][self.watch() as usize - 1];
        points * quarters / 4
            + if self.squall_ticks == 600 {
                points / 4
            } else {
                0
            }
    }
    pub fn watch(&self) -> u8 {
        (1 + self.night_lamps / 4).min(5)
    }
    pub fn dawn(&self) -> bool {
        self.night_lamps >= 20
    }
    pub fn alive(&self) -> bool {
        self.sinking <= 0.0 && self.ship.hp > 0.0
    }
    pub fn nearest(&self) -> Option<usize> {
        self.nearest_with_chart(&Chart::for_voyage(self.seed, self.tide.max(self.voyages)))
    }
    pub fn nearest_with_chart(&self, chart: &Chart) -> Option<usize> {
        if self.dawn() {
            return None;
        }
        let distance = |i: usize| self.ship.pos().distance_squared(chart.stations[i]);
        (0..4)
            .filter(|i| !self.taken[*i])
            .min_by(|&i, &j| distance(i).total_cmp(&distance(j)))
    }
    pub fn light(&self) -> f32 {
        (0.18 + 0.205 * self.cargo as f32) * if self.dimmed { 0.18 } else { 1.0 }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chart_clearance() {
        for p in STATIONS.into_iter().chain([START, PORT]) {
            for i in ISLANDS {
                assert!(p.distance(i.pos) > i.radius + 25.0);
            }
        }
        for i in 0..4096 {
            let a = i as f32 * 0.01;
            assert!((wrap(bearing(forward(a)) - a)).abs() < 1e-5);
        }
    }
    #[test]
    fn first_approach_is_safe() {
        for z in 0..320 {
            let p = Vec2::new(0.0, -(z as f32));
            for island in ISLANDS {
                assert!(island.pos.distance(p) > island.radius + 12.0)
            }
        }
    }
}
