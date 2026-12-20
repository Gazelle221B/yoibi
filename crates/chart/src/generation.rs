use super::{BOUNDARY, ISLANDS, Isle, STATIONS, forward};
use glam::Vec2;

/// Keep the storm encounter's four launch points clear on every chart.
pub const STRESS_FLEET: [Vec2; 4] = [
    Vec2::new(320., -535.),
    Vec2::new(244., -541.),
    Vec2::new(408., -561.),
    Vec2::new(378., -470.),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Chart {
    pub islands: [Isle; 22],
    pub stations: [Vec2; 4],
    prevailing: f32,
    frequency: f32,
}

impl Chart {
    pub fn new(seed: u32) -> Self {
        Self::for_voyage(seed, 0)
    }

    /// Rebuild directly from the two snapshot counters, independent of the
    /// number of prior voyages. Only lights change between landfalls.
    pub fn for_voyage(seed: u32, voyages: u32) -> Self {
        let mut chart = Self {
            islands: ISLANDS,
            stations: STATIONS,
            prevailing: 0.57,
            frequency: 0.025,
        };
        let mut rng = Sequence(seed);
        if seed != 0 {
            chart.generate_islands(&mut rng);
        } else if voyages == 0 {
            return chart;
        }

        // Preserve the opening chart's exact draw order and straight approach.
        let (first, span) = if voyages == 0 {
            (1, 170)
        } else {
            rng = Sequence(seed ^ voyages.wrapping_mul(0x85eb_ca6b));
            (0, 320)
        };
        for i in first..chart.stations.len() {
            for _ in 0..32 {
                let p = if i == 0 {
                    // Keep one short return route through the harbour channel.
                    Vec2::new(rng.offset(32), -260. + rng.offset(60))
                } else {
                    chart.stations[i] + rng.displacement(span)
                };
                if p.length_squared() <= (BOUNDARY - 100.).powi(2)
                    && (voyages == 0 || i == 0 || p.length_squared() >= 360. * 360.)
                    && chart
                        .stations
                        .iter()
                        .enumerate()
                        .all(|(j, &q)| i == j || p.distance_squared(q) >= 250. * 250.)
                    && chart
                        .islands
                        .iter()
                        .all(|isle| p.distance_squared(isle.pos) >= (isle.radius + 80.).powi(2))
                {
                    chart.stations[i] = p;
                    break;
                }
            }
        }
        chart
    }

    fn generate_islands(&mut self, rng: &mut Sequence) {
        self.prevailing += rng.offset(150) * 0.001;
        self.frequency += rng.offset(35) * 0.0001;

        // Start with a feasible layout, moving the close pair and rim islands
        // inwards. Each accepted move respects even the as-yet unmoved sites,
        // so an exhausted retry budget always leaves a navigable chart.
        for (i, x, z) in [
            (3, -232., -331.),
            (16, 630., -652.),
            (17, -523., -757.),
            (20, 716., 510.),
            (21, 42., -934.),
        ] {
            self.islands[i].pos = Vec2::new(x, z);
        }
        for i in 3..self.islands.len() {
            let span = match i {
                3..=5 => 68,
                6..=11 => 170,
                _ => 320,
            };
            for _ in 0..32 {
                let p = self.islands[i].pos + rng.displacement(span);
                if self.can_move(i, p) {
                    self.islands[i].pos = p;
                    break;
                }
            }
        }
    }

    // A 60 m passage keeps even the hull-expanded obstacles disjoint,
    // so no chain of islands can enclose a light or cut off the harbour.
    fn can_move(&self, index: usize, p: Vec2) -> bool {
        let r = self.islands[index].radius;
        let approach = Vec2::new(0., p.y.clamp(-320., 0.));
        p.length_squared() <= (BOUNDARY - r - 60.).powi(2)
            && p.length_squared() >= (r + 130.).powi(2)
            && p.distance_squared(approach) >= (r + 48.).powi(2)
            && STRESS_FLEET
                .iter()
                .all(|&q| p.distance_squared(q) >= (r + 48.).powi(2))
            && self
                .stations
                .iter()
                .all(|&q| p.distance_squared(q) >= (r + 80.).powi(2))
            && self.islands.iter().enumerate().all(|(j, other)| {
                index == j || p.distance_squared(other.pos) >= (r + other.radius + 60.).powi(2)
            })
    }

    pub fn wind(&self, time: f32) -> Vec2 {
        forward(self.prevailing + (time * self.frequency).sin() * 1.03)
    }
}

// Integer mixing and whole-metre candidates keep placement decisions identical
// on native and wasm. Never depend on iteration order outside the fixed arrays.
struct Sequence(u32);

impl Sequence {
    fn offset(&mut self, span: u32) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9);
        let mut x = self.0;
        x = (x ^ (x >> 16)).wrapping_mul(0x7feb_352d);
        x = (x ^ (x >> 15)).wrapping_mul(0x846c_a68b);
        ((x ^ (x >> 16)) % (2 * span + 1)) as f32 - span as f32
    }

    fn displacement(&mut self, span: u32) -> Vec2 {
        Vec2::new(self.offset(span), self.offset(span))
    }
}
