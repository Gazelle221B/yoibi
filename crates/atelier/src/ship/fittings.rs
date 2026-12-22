//! Raised quarterdeck, stern lights, turned wheel, ground tackle and figurehead.
use super::hull::{gunwale, sheer};
use super::*;

const POOP: f32 = 3.31;
const TRANSOM: f32 = 6.32;

impl Yard {
    pub(super) fn fittings(&mut self) {
        self.guns();
        if self.lod == 3 {
            self.face(
                [
                    vec3(-1.63, 2.36, 6.16),
                    vec3(1.63, 2.36, 6.16),
                    vec3(1.63, POOP, 6.32),
                    vec3(-1.63, POOP, 6.32),
                ],
                self.blue,
            );
        } else {
            self.gallery();
            self.prow();
        }
        for (i, x) in [-1.51, 1.51, -0.53, 0.53].into_iter().enumerate() {
            self.lantern(vec3(x, 4.15, TRANSOM - 0.04), i as u8);
        }
        if self.lod > 0 {
            return;
        }
        self.helm();
        self.tackle();
    }

    pub(super) fn lantern(&mut self, p: Vec3, i: u8) {
        let light = if self.enemy {
            paint([70, 42, 41], IRON)
        } else {
            Finish([75, 255, 235], CARGO + i, 1.)
        };
        if self.lod == 3 {
            let (x, y) = (X * 0.22, Y * 0.32);
            self.face([p - x - y, p + x - y, p + x + y, p - x + y], light);
            return;
        }
        if self.lod == 2 {
            self.turn(
                p,
                Y,
                5,
                &[
                    (-0.52, 0.07, self.gold),
                    (-0.23, 0.2, light),
                    (0.23, 0.2, self.gold),
                    (0.39, 0., self.gold),
                ],
            );
            return;
        }
        let n = if self.lod == 0 { 8 } else { 6 };
        self.turn(
            p,
            Y,
            n,
            &[
                (-0.89, 0.105, EBONY),
                (-0.49, 0.08, self.gold),
                (-0.34, 0.197, COPPER),
                (-0.28, 0.212, self.gold),
                (-0.22, 0.18, light),
                (0.16, 0.214, self.gold),
                (0.2, 0.259, self.blue),
                (0.31, 0.129, COPPER),
                (0.4, 0.058, self.gold),
                (0.48, 0., self.gold),
            ],
        );
        if self.lod == 0 {
            for j in 0..4 {
                let (s, c) = (TAU * fraction(j, 4) + PI * 0.25).sin_cos();
                self.line(
                    p - Y * 0.24 + vec3(s, 0., c) * 0.175,
                    p + Y * 0.18 + vec3(s, 0., c) * 0.219,
                    0.018,
                    COPPER,
                );
            }
        }
    }

    fn gallery(&mut self) {
        // Slight overhang at the transom, narrower at the stern.
        let front = vec3(1.87, 2.02, 3.61);
        let back = vec3(1.63, 2.21, TRANSOM);
        let rail = |p: Vec3, s: f32, h: f32| vec3(p.x * s, POOP + h, p.z);
        let aft = |x: f32, h: f32| vec3(x, POOP + h, TRANSOM);
        for s in SIDES {
            let a = front * vec3(s, 1., 1.);
            let b = back * vec3(s, 1., 1.);
            let mut panel = [a, rail(front, s, 0.), rail(back, s, 0.), b];
            if s < 0. {
                panel.reverse()
            }
            self.face(panel, self.blue);
            let edge = if s > 0. { back } else { front };
            self.face(
                [
                    edge * vec3(-s, 1., 1.),
                    edge * vec3(s, 1., 1.),
                    rail(edge, s, 0.),
                    rail(edge, -s, 0.),
                ],
                self.blue,
            );
        }
        self.face(
            [
                rail(front, -1., 0.),
                rail(back, -1., 0.),
                rail(back, 1., 0.),
                rail(front, 1., 0.),
            ],
            self.teak,
        );
        // The beak of the gallery projects just past the sternpost.
        self.face(
            [
                vec3(-1.63, 2.21, TRANSOM),
                vec3(-1.63, 2.21, 6.05),
                vec3(1.63, 2.21, 6.05),
                vec3(1.63, 2.21, TRANSOM),
            ],
            EBONY,
        );
        let glass = if self.enemy {
            paint([62, 38, 46], PAINT)
        } else {
            Finish([255, 146, 59], GLASS, 0.65)
        };
        if self.lod == 2 {
            self.face(
                [
                    aft(-1.45, -0.8),
                    aft(1.45, -0.8),
                    aft(1.45, -0.19),
                    aft(-1.45, -0.19),
                ]
                .map(|p| p + Z * 0.03),
                glass,
            );
            self.line(aft(-1.66, 0.51), aft(1.66, 0.51), 0.08, self.gold);
            return;
        }
        for s in SIDES {
            let dir = vec3(s, 0., 0.24 / 2.71).normalize();
            for j in 0..3 {
                let center = front.lerp(back, 0.21 + j as f32 * 0.29);
                self.window(
                    vec3(center.x * s, 2.78, center.z) + dir * 0.026,
                    dir,
                    0.294,
                    glass,
                );
            }
            let a = rail(front, s, 0.);
            let b = rail(back, s, 0.);
            for (h, r, f) in [
                (0., 0.111, EBONY),
                (0.52, 0.071, self.teak),
                (-0.11, 0.056, self.gold),
                (-0.96, 0.061, COPPER),
            ] {
                self.line(a + Y * h, b + Y * h, r, f);
            }
            for i in 0..=6 {
                let foot = a.lerp(b, fraction(i, 6));
                self.line(foot, foot + Y * 0.52, 0.049, self.gold);
            }
        }
        for i in -2..=2 {
            self.window(vec3(i as f32 * 0.612, 2.8, 6.345), Z, 0.23, glass);
        }
        for (h, r, f) in [
            (0., 0.114, EBONY),
            (0.52, 0.072, self.teak),
            (-0.115, 0.047, self.gold),
            (-0.962, 0.078, self.gold),
        ] {
            self.line(aft(-1.7, h), aft(1.7, h), r, f);
        }
        for i in -6..=6 {
            let p = aft(i as f32 * 0.257, 0.);
            if self.lod == 0 {
                self.turn(
                    p,
                    Y,
                    6,
                    &[
                        (0., 0.07, self.teak),
                        (0.18, 0.034, self.gold),
                        (0.3, 0.065, self.teak),
                        (0.41, 0.035, self.gold),
                        (0.52, 0.06, EBONY),
                    ],
                );
            } else {
                self.line(p, p + Y * 0.52, 0.045, self.gold)
            }
        }
        // Sweep the lower stern into a descending fan below the lights.
        for s in SIDES {
            for (rise, f) in [(0., self.gold), (-0.17, self.teak)] {
                let mut p = vec3(0., 1.04 + rise, 6.12);
                for j in 1..=6 {
                    let t = fraction(j, 6);
                    let b = vec3(s * t * 1.6, 1.04 + rise + 0.84 * t * t, 6.12 + t * 0.04);
                    self.line(p, b, 0.066, f);
                    p = b;
                }
            }
        }
        self.turn(
            vec3(0., 1.52, 6.16),
            Z,
            12,
            &[
                (-0.11, 0.425, COPPER),
                (0.08, 0.41, self.gold),
                (0.08, 0.32, self.blue),
                (0.08, 0., self.blue),
            ],
        );
        if self.lod > 0 {
            return;
        }
        for i in 0..8 {
            let (s, c) = (TAU * fraction(i, 8)).sin_cos();
            let p = vec3(0., 1.52, 6.255);
            let q = vec3(c, s, 0.);
            let d = vec3(-s, c, 0.) * 0.088;
            let b = p + q * if i % 2 == 0 { 0.39 } else { 0.207 };
            self.triangle(p - d, b, p + Z * 0.071, self.gold);
            self.triangle(b, p + d, p + Z * 0.071, COPPER);
        }
        for i in -8..=8 {
            let p = vec3(i as f32 * 0.19, POOP + 0.005, 3.63);
            self.face(
                [p, p + Z * 2.67, p + Z * 2.67 + X * 0.014, p + X * 0.014],
                EBONY,
            );
        }
        for i in 0..6 {
            self.block(
                vec3(0., 2.18 + i as f32 * 0.208, 2.43 + i as f32 * 0.21),
                vec3(1.34, 0.124, 0.3),
                self.teak,
            );
        }
        for s in SIDES {
            self.line(
                vec3(s * 0.572, 2., 2.29),
                vec3(s * 0.572, 3.25, 3.68),
                0.091,
                EBONY,
            );
        }
        // Rudder and pintles.
        self.block(vec3(0., 0.03, 6.15), vec3(0.19, 2.05, 0.53), EBONY);
        for h in [0.12, 0.67] {
            self.block(vec3(0., h, 6.13), vec3(0.23, 0.093, 0.64), COPPER);
        }
    }

    fn window(&mut self, o: Vec3, n: Vec3, r: f32, f: Finish) {
        let x = Y.cross(n);
        let point = |u: f32, v: f32| o + x * u + Y * v;
        let mut border = vec![point(-r, -0.301), point(r, -0.301)];
        let steps = if self.lod == 0 { 8 } else { 3 };
        for i in 0..=steps {
            let (s, c) = (PI * fraction(i, steps)).sin_cos();
            border.push(point(c * r, 0.102 + s * 0.205));
        }
        border.push(border[0]);
        for (i, ab) in border.windows(2).enumerate() {
            self.triangle(
                o,
                ab[0],
                ab[1],
                Finish(tint(f.0, if i % 2 == 0 { 0.95 } else { 1.08 }), f.1, f.2),
            );
        }
        if self.lod == 0 {
            self.path(&border, 0.034, self.gold);
            self.line(point(0., -0.3), point(0., 0.3), 0.02, EBONY);
            self.line(point(-r, 0.101), point(r, 0.101), 0.023, EBONY);
            for s in SIDES {
                self.line(point(s * r, 0.101), point(0., 0.286), 0.014, COPPER);
                self.line(point(s * r, 0.101), point(0., -0.28), 0.014, COPPER);
            }
        } else {
            self.path(&border, 0.04, self.gold);
            self.line(point(0., -0.3), point(0., 0.3), 0.028, EBONY);
        }
    }

    fn helm(&mut self) {
        let o = vec3(0., 4.14, 4.67);
        self.block(o - Y * 0.43 - Z * 0.23, vec3(0.27, 0.95, 0.26), EBONY);
        self.turn(
            o,
            Z,
            12,
            &[
                (-0.44, 0.078, COPPER),
                (-0.09, 0.13, self.teak),
                (0.08, 0.13, self.gold),
                (0.133, 0., self.gold),
            ],
        );
        if self.moving_wheel {
            return;
        }
        let spoke = |i: usize| {
            let (s, c) = (TAU * fraction(i, 32)).sin_cos();
            vec3(c, s, 0.)
        };
        for i in 0..32 {
            let d = spoke(i);
            self.line(o + d * 0.514, o + spoke(i + 1) * 0.514, 0.065, self.teak);
            self.line(
                o + d * 0.514 + Z * 0.054,
                o + spoke(i + 1) * 0.514 + Z * 0.054,
                0.017,
                self.gold,
            );
            if i % 4 == 0 {
                self.turn(
                    o,
                    d,
                    6,
                    &[
                        (0.1, 0.04, self.teak),
                        (0.32, 0.028, self.gold),
                        (0.39, 0.044, self.teak),
                        (0.56, 0.032, COPPER),
                        (0.59, 0.047, self.teak),
                        (0.68, 0.041, self.gold),
                        (0.724, 0., self.gold),
                    ],
                );
            }
        }
    }

    fn prow(&mut self) {
        let root = vec3(0., 2.46, -5.26);
        let tip = vec3(0., 3.72, -7.93);
        if self.lod == 2 {
            self.line(root, tip, 0.109, self.teak);
            return;
        }
        self.spar(root, tip, 0.188, 0.067, 8, self.teak);
        let d = (tip - root).normalize();
        for t in [0.35, 0.52, 0.74, 0.96] {
            let p = root.lerp(tip, t);
            let r = 0.215 - 0.121 * t;
            self.spar(p, p + d * 0.091, r, r, 8, self.gold);
        }
        // Gilt kingfisher with laminated, swept pinions on both cheeks.
        let throat = vec3(0., 2.48, -7.);
        self.spar(vec3(0., 0.6, -6.52), throat, 0.102, 0.19, 8, COPPER);
        let beak = vec3(0., 2.79, -7.39);
        self.spar(throat, beak, 0.185, 0.131, 8, self.gold);
        self.spar(
            beak,
            beak - Z * 0.49 - Y * 0.064,
            0.122,
            0.012,
            8,
            self.gold,
        );
        for s in SIDES {
            self.spar(
                beak + s * X * 0.088,
                beak + s * X * 0.138,
                0.044,
                0.034,
                6,
                TAR,
            );
            for j in 0..4 {
                let t = j as f32;
                let a = throat + vec3(0.1 * s, -0.12 * t, 0.14 * t);
                let b = vec3((1.07 - 0.09 * t) * s, 3.36 - 0.22 * t, -5.81 + 0.072 * t);
                let c = a.lerp(b, 0.38) + vec3(0.17 * s, 0.08, 0.03);
                let e = a.lerp(b, 0.58) + vec3(0.14 * s, -0.14, 0.04);
                let m = (c + e) * 0.5 + X * 0.083 * s;
                self.triangle(a, c, m, self.gold);
                self.triangle(m, c, b, self.gold);
                self.triangle(m, b, e, COPPER);
                self.triangle(m, e, a, COPPER);
            }
            self.line(tip, gunwale(-4.5, s), 0.022, STAY);
        }
        self.line(tip, vec3(0., 0.8, -6.49), 0.033, STAY);
    }

    fn tackle(&mut self) {
        for s in SIDES {
            let cap = vec3(1.21 * s, sheer(-1.54), -1.54);
            self.turn(
                cap,
                Y,
                10,
                &[
                    (0., 0.24, EBONY),
                    (0.12, 0.19, self.teak),
                    (0.39, 0.14, self.gold),
                    (0.44, 0.22, COPPER),
                    (0.52, 0.22, self.teak),
                    (0.52, 0., self.teak),
                ],
            );
            // A continuous coil, including the standing line leading to its sheave.
            let mut prev = cap + X * 0.21 + Y * 0.115;
            for j in 1..=52 {
                let t = fraction(j, 52);
                let (sn, cs) = (t * TAU * 3.25).sin_cos();
                let p = cap
                    + vec3(
                        cs * (0.21 - 0.04 * t),
                        0.115 + 0.229 * t,
                        sn * (0.21 - 0.04 * t),
                    );
                self.line(prev, p, 0.032, HEMP);
                prev = p;
            }
            let block = vec3(s * 1.91, 2.61, -0.4);
            self.line(prev, block, 0.026, HEMP);
            self.line(block, gunwale(-0.4, s), 0.054, STAY);
            self.turn(
                block,
                X,
                10,
                &[
                    (-0.095, 0., COPPER),
                    (-0.095, 0.148, self.teak),
                    (-0.046, 0.148, EBONY),
                    (0., 0.113, EBONY),
                    (0.046, 0.148, self.teak),
                    (0.095, 0.148, COPPER),
                    (0.095, 0., COPPER),
                ],
            );
            self.line(block, vec3(0., 9.24, 0.32), 0.021, HEMP);
            let cleat = vec3(s * 1.04, POOP, 5.35);
            for i in 0..4 {
                let r = 0.155 + i as f32 * 0.046;
                let coil: Vec<_> = (0..=15)
                    .map(|j| {
                        let (sn, cs) = (TAU * fraction(j, 15)).sin_cos();
                        cleat + vec3(cs * r, 0.034, sn * r * 1.35)
                    })
                    .collect();
                self.path(&coil, 0.026, HEMP);
            }
        }
        for z in [-4.53, 1.67] {
            let p = vec3(0., sheer(z) + 0.081, z);
            self.block(p, vec3(1.21, 0.18, 1.15), EBONY);
            for i in -5..=5 {
                self.block(
                    p + vec3(i as f32 * 0.105, 0.1, 0.),
                    vec3(0.048, 0.029, 1.08),
                    self.teak,
                );
                self.block(
                    p + vec3(0., 0.093, i as f32 * 0.098),
                    vec3(1.13, 0.025, 0.043),
                    COPPER,
                );
            }
        }
    }
}
