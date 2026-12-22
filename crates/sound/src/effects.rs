//! What each moment of the voyage sounds like. Every cue is layered, and no two strikes are equal.
use crate::Cue;
use crate::dsp::{BLOCK, Bus, Rng, ease};
use crate::grain::{Bank, Grain, Source};
use crate::strings::{Pluck, Plucks};

const CUES: usize = 14;
/// Struck-bronze partials: ratio, level, ring.
const BRONZE: [(f32, f32, f32); 7] = [
    (0.5, 0.22, 4.2),
    (1.0, 0.34, 3.4),
    (1.003, 0.20, 3.1),
    (1.19, 0.24, 2.3),
    (1.506, 0.13, 1.7),
    (2.0, 0.24, 1.5),
    (2.74, 0.12, 0.8),
];

/// How far the music and sea step back for each cue, as [`Effects::fire`] says. A cue that is
/// played from a recording alone still makes the same room.
pub fn weight(cue: Cue) -> f32 {
    match cue {
        Cue::Sail | Cue::Splash | Cue::Repair | Cue::Ui => 0.0,
        Cue::Cannon => 0.5,
        Cue::EnemyCannon => 0.25,
        Cue::HullHit => 0.35,
        Cue::EnemyHit | Cue::Signal => 0.12,
        Cue::Sink => 0.45,
        Cue::Collect | Cue::Bell => 0.1,
        Cue::Bank => 0.3,
        Cue::Thunder => 0.4,
    }
}

pub struct Effects {
    bank: Bank,
    plucks: Plucks,
    rng: Rng,
    /// Recent use of each cue, so broadsides build without piling up.
    worn: [f32; CUES],
    rest: f32,
}

struct Shot<'a> {
    bank: &'a mut Bank,
    plucks: &'a mut Plucks,
    pan: f32,
    gain: f32,
}
impl Shot<'_> {
    fn put(&mut self, mut g: Grain) {
        g.gain *= self.gain;
        g.pan = (self.pan * 0.9 + g.pan).clamp(-1.0, 1.0);
        self.bank.add(g);
    }
    fn pluck(&mut self, hz: f32, force: f32, ring: f32, side: f32, wait: f32) {
        self.plucks.strike(Pluck {
            hz,
            force: force * self.gain,
            ring,
            bright: 0.42,
            pan: (self.pan * 0.9 + side).clamp(-1.0, 1.0),
            send: 0.5,
            wait,
        });
    }
    /// A lantern glass touched by flame.
    fn glass(&mut self, hz: f32, gain: f32, ring: f32, side: f32, wait: f32) {
        for (ratio, level, fall) in [
            (1.0, 1.0, 1.0),
            (1.0027, 0.45, 0.9),
            (2.005, 0.26, 0.6),
            (2.76, 0.22, 0.34),
            (5.4, 0.08, 0.12),
        ] {
            self.put(
                Grain::partial(hz * ratio)
                    .env(0.004, 0.0, ring * fall)
                    .gain(gain * level)
                    .after(wait)
                    .side(side)
                    .wet(0.7),
            );
        }
    }
    fn bronze(&mut self, hz: f32, gain: f32, length: f32, wait: f32) {
        for (i, (ratio, level, ring)) in BRONZE.into_iter().enumerate() {
            self.put(
                Grain::partial(hz * ratio)
                    .env(0.0015, 0.0, ring * length)
                    .gain(gain * level)
                    .after(wait)
                    .side(if i % 2 == 0 { -0.12 } else { 0.12 })
                    .wet(0.45),
            );
        }
        self.put(
            Grain::noise(Source::Band, hz * 5.2, hz * 4.0, 0.01, 1.4)
                .env(0.0006, 0.0, 0.05)
                .gain(gain * 0.22)
                .after(wait)
                .wet(0.3),
        );
    }
    /// Split timber: short wooden modes and a dry snap.
    fn timber(&mut self, root: f32, gain: f32, wait: f32, side: f32) {
        for (ratio, level, ring) in [
            (1.0, 0.5, 0.24),
            (1.72, 0.36, 0.17),
            (2.61, 0.3, 0.11),
            (3.9, 0.2, 0.07),
        ] {
            self.put(
                Grain::tone(root * ratio * 1.06, root * ratio, 0.012)
                    .env(0.0007, 0.0, ring)
                    .bend(0.7, 1.41)
                    .gain(gain * level)
                    .after(wait)
                    .side(side)
                    .wet(0.16),
            );
        }
        self.put(
            Grain::noise(Source::Band, root * 9.0, root * 5.0, 0.02, 0.8)
                .env(0.0005, 0.004, 0.10)
                .gain(gain * 0.42)
                .after(wait)
                .side(side)
                .wet(0.16),
        );
    }
}

impl Effects {
    pub fn new(rate: f32) -> Self {
        Self {
            bank: Bank::new(160, 0xbeef_0012, rate),
            plucks: Plucks::new(10, 0x1de5, rate),
            rng: Rng::new(0x00ca_110e),
            worn: [0.0; CUES],
            rest: 1.0 - ease(0.09, rate / BLOCK as f32),
        }
    }

    pub fn render(&mut self, dry: &mut Bus, send: &mut Bus) {
        for w in &mut self.worn {
            *w *= self.rest;
        }
        self.bank.render(dry, send);
        self.plucks.render(dry, send);
    }

    /// Starts a cue and returns how far the music and sea should step back for it.
    /// `tones` is the harmony of the moment, `cargo` 0..1.
    pub fn fire(&mut self, cue: Cue, pan: f32, gain: f32, tones: [f32; 4], cargo: f32) -> f32 {
        let worn = &mut self.worn[cue as usize];
        let gain = gain / (1.0 + *worn).sqrt();
        *worn += 1.0;
        let rng = &mut self.rng;
        let mut s = Shot {
            bank: &mut self.bank,
            plucks: &mut self.plucks,
            pan,
            gain,
        };
        // Small differences in size and charge.
        let k = rng.range(0.955, 1.045);
        match cue {
            Cue::Sail => {
                s.put(
                    Grain::noise(Source::Low, 380.0, 950.0, 0.12, 0.8)
                        .env(0.11, 0.06, 0.55)
                        .gain(0.30)
                        .wet(0.15),
                );
                // The canvas fills with a crack, then shivers.
                s.put(
                    Grain::noise(Source::Low, 1700.0 * k, 420.0, 0.03, 0.9)
                        .env(0.002, 0.012, 0.24)
                        .after(0.19)
                        .gain(0.42)
                        .drive(1.4)
                        .wet(0.22),
                );
                s.put(
                    Grain::tone(118.0 * k, 64.0, 0.04)
                        .env(0.003, 0.0, 0.3)
                        .after(0.19)
                        .gain(0.24),
                );
                s.put(
                    Grain::noise(Source::Band, 1300.0, 800.0, 0.3, 0.7)
                        .env(0.02, 0.22, 0.6)
                        .after(0.24)
                        .flutter(27.0, 1.0)
                        .gain(0.13)
                        .wet(0.2),
                );
                s.put(
                    Grain::creak(44.0, 25.0, 0.16, 520.0 * k)
                        .env(0.05, 0.16, 0.3)
                        .after(0.06)
                        .gain(0.10)
                        .side(0.2),
                );
                0.0
            }
            Cue::Cannon => {
                s.put(
                    Grain::tone(126.0 * k, 35.0, 0.075)
                        .env(0.0015, 0.05, 1.5)
                        .drive(2.4)
                        .gain(0.46)
                        .wet(0.10),
                );
                s.put(
                    Grain::tone(250.0 * k, 68.0, 0.03)
                        .env(0.0008, 0.01, 0.42)
                        .drive(2.6)
                        .gain(0.30)
                        .wet(0.2),
                );
                s.put(
                    Grain::noise(Source::High, 1500.0, 900.0, 0.03, 0.7)
                        .env(0.0004, 0.004, 0.09)
                        .gain(0.27)
                        .wet(0.35),
                );
                s.put(
                    Grain::noise(Source::Low, 3200.0 * k, 260.0, 0.12, 0.6)
                        .env(0.0008, 0.04, 1.1)
                        .drive(1.7)
                        .gain(0.50)
                        .wet(0.35),
                );
                s.put(
                    Grain::noise(Source::Low, 380.0, 110.0, 0.6, 0.6)
                        .env(0.03, 0.12, 2.7)
                        .flutter(10.0, 0.55)
                        .gain(0.26)
                        .wet(0.45),
                );
                // The report returns from the islands on either hand.
                for (after, side, level) in
                    [(0.33, -0.7, 0.15), (0.62, 0.65, 0.10), (1.04, -0.3, 0.06)]
                {
                    s.put(
                        Grain::noise(Source::Low, 620.0, 150.0, 0.2, 0.7)
                            .env(0.012, 0.03, 1.0)
                            .after(after * rng.range(0.92, 1.1))
                            .side(side)
                            .gain(level)
                            .wet(0.7),
                    );
                }
                // Iron and carriage running back.
                for (f, ring) in [(417.0, 0.3), (1093.0, 0.16), (1741.0, 0.1)] {
                    s.put(
                        Grain::partial(f * k)
                            .env(0.001, 0.0, ring)
                            .after(0.055)
                            .gain(0.035)
                            .wet(0.2),
                    );
                }
                s.put(
                    Grain::creak(58.0, 26.0, 0.12, 290.0 * k)
                        .env(0.02, 0.12, 0.28)
                        .after(0.16)
                        .gain(0.10)
                        .side(-0.15),
                );
                0.5
            }
            Cue::EnemyCannon => {
                // Heard across water: the flash is gone, the weight and the incoming iron remain.
                s.put(
                    Grain::tone(96.0 * k, 41.0, 0.09)
                        .env(0.006, 0.05, 1.1)
                        .drive(1.6)
                        .gain(0.25)
                        .wet(0.3),
                );
                s.put(
                    Grain::noise(Source::Low, 1250.0 * k, 210.0, 0.15, 0.6)
                        .env(0.005, 0.05, 1.3)
                        .gain(0.38)
                        .wet(0.75),
                );
                s.put(
                    Grain::noise(Source::Low, 190.0, 80.0, 0.5, 0.6)
                        .env(0.05, 0.2, 2.6)
                        .flutter(8.0, 0.6)
                        .gain(0.17)
                        .wet(0.6),
                );
                s.put(
                    Grain::noise(Source::Band, 1650.0 * k, 430.0, 0.34, 7.0)
                        .env(0.34, 0.06, 0.4)
                        .after(0.1)
                        .flutter(30.0, 0.4)
                        .gain(0.075)
                        .wet(0.25),
                );
                s.put(
                    Grain::noise(Source::Low, 480.0, 130.0, 0.2, 0.7)
                        .env(0.02, 0.03, 1.2)
                        .after(0.5)
                        .side(if pan > 0.0 { -0.7 } else { 0.7 })
                        .gain(0.10)
                        .wet(0.8),
                );
                0.25
            }
            Cue::Splash => {
                s.put(
                    Grain::tone(92.0 * k, 46.0, 0.06)
                        .env(0.004, 0.0, 0.4)
                        .gain(0.22),
                );
                s.put(
                    Grain::noise(Source::Band, 480.0, 1750.0 * k, 0.1, 0.55)
                        .env(0.03, 0.10, 0.95)
                        .gain(0.38)
                        .wet(0.2),
                );
                s.put(
                    Grain::noise(Source::Band, 2600.0, 4600.0, 0.25, 0.6)
                        .env(0.08, 0.12, 1.3)
                        .flutter(34.0, 0.6)
                        .gain(0.17)
                        .wet(0.25),
                );
                // The column falls back as drops, each closing on a rising bubble.
                for i in 0..12 {
                    let f = rng.range(420.0, 1500.0);
                    s.put(
                        Grain::tone(f, f * rng.range(1.5, 2.3), 0.03)
                            .env(0.004, 0.004, rng.range(0.04, 0.10))
                            .after(0.22 + i as f32 * 0.055 + rng.range(0.0, 0.08))
                            .gain(rng.range(0.018, 0.05))
                            .side(rng.range(-0.35, 0.35))
                            .wet(0.25),
                    );
                }
                0.0
            }
            Cue::HullHit => {
                s.put(
                    Grain::tone(142.0 * k, 43.0, 0.05)
                        .env(0.001, 0.01, 0.7)
                        .drive(2.2)
                        .gain(0.30),
                );
                s.timber(187.0 * k, 0.74, 0.0, 0.0);
                s.timber(281.0 / k, 0.50, 0.045, 0.2);
                s.timber(428.0 * k, 0.34, 0.11, -0.25);
                // Splinters landing.
                for i in 0..7 {
                    let f = rng.range(900.0, 2600.0);
                    s.put(
                        Grain::tone(f, f * 0.93, 0.01)
                            .env(0.0006, 0.0, rng.range(0.025, 0.06))
                            .bend(1.1, 1.73)
                            .after(0.2 + i as f32 * 0.07 + rng.range(0.0, 0.09))
                            .gain(rng.range(0.02, 0.055))
                            .side(rng.range(-0.5, 0.5)),
                    );
                }
                s.put(
                    Grain::creak(66.0, 21.0, 0.25, 240.0 * k)
                        .env(0.04, 0.3, 0.5)
                        .after(0.13)
                        .gain(0.17)
                        .wet(0.2),
                );
                0.35
            }
            Cue::EnemyHit => {
                s.put(
                    Grain::tone(168.0 * k, 61.0, 0.04)
                        .env(0.001, 0.01, 0.45)
                        .drive(1.8)
                        .gain(0.18)
                        .wet(0.25),
                );
                s.timber(231.0 * k, 0.40, 0.0, 0.0);
                // Stolen light shakes loose: the answer that a shot struck home.
                s.glass(tones[2] * 2.0, 0.085, 1.3, 0.1, 0.035);
                s.glass(tones[3] * 2.0, 0.070, 1.5, -0.15, 0.105);
                0.12
            }
            Cue::Sink => {
                s.put(
                    Grain::tone(92.0, 37.0, 0.9)
                        .env(0.04, 0.5, 3.6)
                        .drive(2.0)
                        .gain(0.20)
                        .wet(0.3),
                );
                s.put(
                    Grain::noise(Source::Low, 1300.0, 240.0, 1.1, 0.7)
                        .env(0.12, 0.7, 4.0)
                        .flutter(6.0, 0.5)
                        .gain(0.30)
                        .wet(0.4),
                );
                for (after, from, to, body, side, level) in [
                    (0.1, 52.0, 19.0, 235.0, -0.3, 0.42),
                    (0.9, 38.0, 13.0, 327.0, 0.35, 0.38),
                    (2.0, 29.0, 9.0, 196.0, -0.1, 0.36),
                ] {
                    s.put(
                        Grain::creak(from, to, 0.7, body * k)
                            .env(0.25, 0.7, 0.9)
                            .after(after)
                            .side(side)
                            .gain(level)
                            .wet(0.45),
                    );
                }
                s.timber(148.0 * k, 0.42, 0.28, 0.2);
                s.timber(117.0, 0.38, 1.35, -0.3);
                // Lamps go under one by one.
                s.put(
                    Grain::noise(Source::Band, 5200.0, 2100.0, 0.5, 0.7)
                        .env(0.03, 0.1, 1.2)
                        .after(1.7)
                        .flutter(40.0, 0.5)
                        .gain(0.07)
                        .wet(0.4),
                );
                for (i, tone) in [tones[3], tones[2], tones[0]].into_iter().enumerate() {
                    s.put(
                        Grain::tone(tone, tone * 0.94, 1.4)
                            .env(0.03, 0.1, 2.0)
                            .after(0.5 + i as f32 * 0.75)
                            .gain(0.075)
                            .side([0.4, -0.4, 0.0][i])
                            .wet(0.9),
                    );
                }
                for i in 0..22 {
                    let f = rng.range(130.0, 520.0);
                    s.put(
                        Grain::tone(f, f * rng.range(1.4, 2.0), 0.05)
                            .env(0.01, 0.01, rng.range(0.07, 0.18))
                            .after(1.5 + i as f32 * 0.16 + rng.range(0.0, 0.2))
                            .gain(rng.range(0.02, 0.07) * (1.0 - i as f32 * 0.03))
                            .side(rng.range(-0.5, 0.5))
                            .wet(0.3),
                    );
                }
                0.45
            }
            Cue::Collect => {
                // A flame catches and climbs the chord; a full hold starts higher.
                s.put(
                    Grain::noise(Source::Band, 420.0, 1500.0, 0.22, 0.7)
                        .env(0.16, 0.02, 0.5)
                        .gain(0.09)
                        .wet(0.4),
                );
                let rise = (cargo * 3.0) as usize;
                for i in 0..4 {
                    let n = rise + i;
                    let hz = tones[n % 4] * if n >= 4 { 4.0 } else { 2.0 };
                    let wait = 0.05 + i as f32 * 0.095 + rng.range(0.0, 0.012);
                    let level = 0.10 + 0.018 * i as f32;
                    s.glass(
                        hz,
                        level,
                        1.5 + 0.3 * i as f32,
                        [-0.3, 0.25, -0.1, 0.12][i],
                        wait,
                    );
                }
                s.pluck(tones[0], 0.42, 2.4, 0.0, 0.04);
                0.1
            }
            Cue::Bank => {
                // The lighthouse takes the fire: strummed strings, bronze, and a wide warm floor.
                let root = tones[0] * 0.5;
                for (i, hz) in [root, tones[0], tones[1], tones[2], tones[3], tones[1] * 2.0]
                    .into_iter()
                    .enumerate()
                {
                    let side = -0.45 + i as f32 * 0.18;
                    s.pluck(hz, 0.56, 4.5, side, i as f32 * 0.075);
                }
                s.bronze(tones[0], 0.42, 1.15, 0.46);
                for (i, tone) in tones.into_iter().enumerate() {
                    let wait = 0.62 + i as f32 * 0.13;
                    s.glass(tone * 2.0, 0.065, 2.8, [-0.5, 0.5, -0.2, 0.3][i], wait);
                    s.put(
                        Grain::partial(tone * 0.5)
                            .env(0.7, 0.5, 2.6)
                            .bend(0.5, 1.0)
                            .gain(0.06)
                            .side([-0.4, 0.4, 0.2, -0.2][i])
                            .wet(0.7),
                    );
                }
                s.put(
                    Grain::noise(Source::Band, 300.0, 1300.0, 0.5, 0.6)
                        .env(0.5, 0.1, 1.3)
                        .gain(0.10)
                        .wet(0.5),
                );
                0.3
            }
            Cue::Repair => {
                for (after, root, level) in
                    [(0.0, 214.0, 0.42), (0.21, 229.0, 0.36), (0.50, 206.0, 0.46)]
                {
                    let wait = after + rng.range(0.0, 0.018);
                    s.timber(root * k, level, wait, rng.range(-0.1, 0.1));
                    s.put(
                        Grain::partial(1630.0 * k)
                            .env(0.0008, 0.0, 0.11)
                            .after(wait)
                            .gain(0.05),
                    );
                }
                s.put(
                    Grain::creak(26.0, 49.0, 0.14, 430.0 * k)
                        .env(0.06, 0.1, 0.25)
                        .after(0.66)
                        .gain(0.10)
                        .side(0.2),
                );
                s.pluck(tones[1], 0.34, 2.2, -0.15, 0.72);
                s.pluck(tones[3], 0.38, 2.8, 0.15, 0.87);
                0.0
            }
            Cue::Bell => {
                s.bronze(622.0 * (1.0 + (k - 1.0) * 0.08), 0.62, 1.0, 0.0);
                s.bronze(622.0 * (1.0 + (k - 1.0) * 0.08), 0.46, 1.1, 0.34);
                0.1
            }
            Cue::Signal => {
                // A conch across the water: a low call that opens upward by a fifth.
                let root = tones[0] * 0.5;
                for (hz, wait, hold, level) in
                    [(root, 0.0, 0.32, 0.26), (root * 1.4983, 0.42, 0.7, 0.30)]
                {
                    for (detune, side) in [(0.9985, -0.12), (1.0018, 0.12)] {
                        s.put(
                            Grain::tone(hz * detune * 0.965, hz * detune, 0.05)
                                .env(0.09, hold, 0.7)
                                .bend(1.5, 1.0)
                                .after(wait)
                                .gain(level * 0.5)
                                .side(side)
                                .wet(0.65),
                        );
                    }
                    s.put(
                        Grain::noise(Source::Band, hz * 3.0, hz * 3.0, 1.0, 1.6)
                            .env(0.05, hold, 0.4)
                            .after(wait)
                            .gain(0.045)
                            .wet(0.5),
                    );
                }
                0.12
            }
            Cue::Thunder => {
                // A torn edge, then the whole sky rolling away.
                for i in 0..6 {
                    let side = rng.range(-0.6, 0.6);
                    s.put(
                        Grain::noise(Source::Low, rng.range(2200.0, 4200.0), 320.0, 0.07, 0.6)
                            .env(0.002, 0.02, rng.range(0.2, 0.5))
                            .after(i as f32 * 0.07 + rng.range(0.0, 0.06))
                            .gain(rng.range(0.10, 0.24))
                            .side(side)
                            .wet(0.5),
                    );
                }
                for (wait, side, level, rate) in [
                    (0.05, -0.45, 0.40, 7.0),
                    (0.4, 0.5, 0.36, 5.0),
                    (1.3, 0.0, 0.28, 3.5),
                ] {
                    s.put(
                        Grain::noise(Source::Low, 360.0, 115.0, 1.2, 0.7)
                            .env(0.12, 0.8, 4.6)
                            .after(wait)
                            .flutter(rate, 0.8)
                            .side(side)
                            .gain(level)
                            .wet(0.5),
                    );
                }
                s.put(
                    Grain::tone(58.0, 33.0, 0.4)
                        .env(0.02, 0.3, 2.2)
                        .drive(1.5)
                        .gain(0.26),
                );
                0.4
            }
            Cue::Ui => {
                // A fingertip on lacquered wood.
                s.timber(612.0 * k, 0.15, 0.0, 0.0);
                s.put(
                    Grain::tone(930.0 * k, 840.0 * k, 0.01)
                        .env(0.001, 0.0, 0.09)
                        .gain(0.07)
                        .wet(0.3),
                );
                0.0
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_cue_makes_the_room_its_weight_says() {
        use Cue::*;
        let mut effects = Effects::new(48_000.0);
        let tones = [220.0, 277.0, 330.0, 440.0];
        for cue in [
            Sail,
            Cannon,
            EnemyCannon,
            Splash,
            HullHit,
            EnemyHit,
            Sink,
            Collect,
            Bank,
            Repair,
            Bell,
            Signal,
            Thunder,
            Ui,
        ] {
            assert_eq!(
                effects.fire(cue, 0.0, 1.0, tones, 0.5),
                weight(cue),
                "{cue:?}"
            );
        }
    }
}
