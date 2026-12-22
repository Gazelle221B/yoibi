//! Cross-cut silk, a four-flame sun worked into the main course, and running rigging.
use super::hull::gunwale;
use super::*;

#[derive(Clone, Copy)]
struct Sheet {
    z: f32,
    slope: f32,
    head: f32,
    drop: f32,
    half: f32,
    belly: f32,
}
const MAIN: Sheet = Sheet {
    z: 0.55,
    slope: 0.26,
    head: 9.22,
    drop: 5.24,
    half: 3.73,
    belly: 1.09,
};
const TOP: Sheet = Sheet {
    head: 11.42,
    drop: 1.88,
    half: 2.51,
    belly: 0.53,
    ..MAIN
};
const FORE: Sheet = Sheet {
    z: -3.26,
    slope: -0.32,
    head: 8.48,
    drop: 4.87,
    half: 2.89,
    belly: 0.83,
};

impl Sheet {
    fn point(self, u: f32, v: f32) -> Vec3 {
        let q = u * 2. - 1.;
        let middle = 1. - q * q;
        let arc = (PI * v).sin();
        let x = self.half * q * (1. + 0.16 * v - 0.069 * arc);
        let y = self.head - self.drop * v * (1. - 0.098 * middle * v);
        let fold = 0.043 * (u * TAU * 8. + q * 1.31 * v).cos() * (1. - 0.81 * middle);
        let billow = self.belly * (arc * (0.48 + 0.52 * middle + fold) + 0.24 * middle * v);
        vec3(x, y, self.z + self.slope * x + billow)
    }

    fn stitch(self, yard: &mut Yard, u: f32, v: f32, c: Color) -> u32 {
        let du = self.point(u + 0.0005, v) - self.point(u - 0.0005, v);
        let dv = self.point(u, v + 0.0005) - self.point(u, v - 0.0005);
        yard.mesh.vertex(Vertex::new(
            self.point(u, v),
            dv.cross(du),
            c,
            SAIL,
            [u, v],
            0.,
        ))
    }

    fn panel(self, yard: &mut Yard, uv: [[f32; 2]; 4], c: Color) {
        let [a, b, d, e] = uv.map(|[u, v]| self.stitch(yard, u, v, c));
        yard.mesh.quad(a, b, d, e);
    }
}

// The medallion replaces an entire square of the UV grid. There are no decals
// to fight the cloth or detach when the shader reefs and flutters the sheet.
const RX: f32 = 0.254;
const RY: f32 = 0.396;
fn border(center: usize, edge: usize, r: f32) -> Vec<f32> {
    let lo = 0.5 - r;
    let mut vals = Vec::new();
    for i in 0..edge {
        let k = match (edge, i) {
            (8, 1) => 0.049,
            (8, 2) => 0.097,
            (8, 3) => 0.18,
            (8, 4) => 0.237,
            (8, 5) => 0.39,
            (8, 6) => 0.605,
            (8, 7) => 0.81,
            (4, 1) => 0.10,
            (4, 2) => 0.24,
            (4, 3) => 0.62,
            _ => fraction(i, edge),
        };
        vals.push(lo * k)
    }
    for i in 0..=center {
        vals.push(lo + 2. * r * fraction(i, center))
    }
    for j in (0..edge).rev() {
        vals.push(1. - vals[j])
    }
    vals
}

impl Yard {
    fn sun(&mut self, n: usize) {
        let gold = if self.enemy {
            [167, 111, 67]
        } else {
            [255, 195, 72]
        };
        let flash = if self.enemy {
            [212, 151, 98]
        } else {
            [255, 235, 146]
        };
        let shadow = if self.enemy {
            [117, 61, 54]
        } else {
            [220, 104, 31]
        };
        let ground = self.red;
        let radii: &[f32] = match self.lod {
            0 => &[
                0., 0.115, 0.192, 0.224, 0.241, 0.28, 0.31, 0.36, 0.396, 0.443, 0.5, 0.557, 0.617,
                0.68, 0.74, 0.8, 0.82, 0.84, 0.86, 0.88, 0.9, 0.92, 0.94, 0.96, 0.98, 1.,
            ],
            1 => &[
                0., 0.19, 0.23, 0.304, 0.367, 0.45, 0.556, 0.666, 0.8, 0.85, 0.9, 0.94, 0.98, 1.,
            ],
            _ => &[0., 0.235, 0.355, 0.52, 0.78, 1.],
        };
        let curl = [1., 0.82, 0.36][self.lod];
        for q in 0..4 {
            // Each flame curls over the next with a small sliver of red in its heart.
            let uv = |j: usize, r: f32| {
                let t = 2. * fraction(j, n) - 1.;
                let (x, y) = match q {
                    0 => (1., t),
                    1 => (-t, 1.),
                    2 => (-1., -t),
                    _ => (t, -1.),
                };
                // Bend whole rows into the swept outline. Sharing the very same
                // curve on both sides of a colour break keeps the tips sharp.
                let a = fraction(j, n);
                let peak = if a < 0.4375 {
                    a / 0.4375
                } else {
                    (1. - a) / 0.5625
                };
                let tongue = 0.404 + 0.536 * peak;
                let rim = (x * x + y * y).sqrt();
                let radius = if r <= 0.36 {
                    r
                } else if r <= 0.8 {
                    0.36 + (tongue - 0.36) * (r - 0.36) / 0.44
                } else {
                    if r == 1. {
                        rim
                    } else {
                        tongue + (0.99 - tongue) * (r - 0.8) / 0.18
                    }
                };
                let twist = (0.99 - radius).max(0.);
                let theta = y.atan2(x) - curl * (1.34 * twist * twist + 0.44 * twist);
                let (s, c) = theta.sin_cos();
                [0.5 + RX * c * radius, 0.5 + RY * s * radius]
            };
            for ab in radii.windows(2) {
                let (a, b) = (ab[0], ab[1]);
                for i in 0..n {
                    let r = (a + b) * 0.5;
                    let t = (i as f32 + 0.5) / n as f32;
                    let f = if r < 0.199 {
                        if r < 0.11 { flash } else { gold }
                    } else if r < 0.229 {
                        shadow
                    } else if r < 0.27 {
                        ground
                    } else if r < 0.36 {
                        gold
                    } else {
                        if r > 0.8
                            || !(0.0625..0.9375).contains(&t)
                            || (r > 0.443 && r < 0.68 && (0.53..0.62).contains(&t))
                        {
                            ground
                        } else if t > 0.78 || (r > 0.74 && t > 0.52) {
                            shadow
                        } else if t < 0.19 || (r > 0.74 && t < 0.44) {
                            flash
                        } else {
                            gold
                        }
                    };
                    if a == 0. {
                        let [a, b, c] = [[0.5, 0.5], uv(i + 1, b), uv(i, b)]
                            .map(|[u, v]| MAIN.stitch(self, u, v, f));
                        self.mesh.tri(a, b, c);
                    } else {
                        let mut corners = [uv(i, a), uv(i + 1, a), uv(i + 1, b), uv(i, b)];
                        if i * 16 < n * 7 {
                            corners.rotate_left(1)
                        }
                        MAIN.panel(self, corners, f);
                    }
                }
            }
        }
    }

    fn cloth(&mut self, k: usize, sheet: Sheet) {
        let (n, edge) = match (self.lod, k) {
            (0, 0) => (40, 8),
            (0, 1) => (16, 4),
            (0, _) => (20, 4),
            (1, 0) => (16, 4),
            (1, _) => (8, 2),
            (2, 0) => (4, 2),
            (2, _) => (4, 1),
            _ => (2, 0),
        };
        let us = border(n, edge, if edge == 0 { 0.5 } else { RX });
        let vs = border(n, edge, if edge == 0 { 0.5 } else { RY });
        for (i, uu) in us.windows(2).enumerate() {
            for (j, vv) in vs.windows(2).enumerate() {
                let x = i.min(us.len() - 2 - i);
                let y = j.min(vs.len() - 2 - j);
                if k == 0 && self.lod < 3 && x >= edge && y >= edge {
                    continue;
                }
                let main = if k == 0 { self.red } else { self.ivory };
                let other = if k == 0 { self.ivory } else { self.red };
                let gold = if self.enemy {
                    [127, 84, 63]
                } else {
                    [255, 187, 68]
                };
                let mut c = match edge {
                    8 if x == 0 || y == 0 || x == 3 || y == 3 => gold,
                    8 if x == 2 || y == 2 => other,
                    8 if x == 1 || y == 1 => tint(self.red, 0.7),
                    4 if x == 0 || y == 0 => gold,
                    4 if x == 1 || y == 1 => other,
                    2 if k == 0 && x == 0 => other,
                    2 if k != 0 && (x == 0 || y == 0) => other,
                    1 if x == 0 => other,
                    _ => main,
                };
                if self.lod < 2 {
                    let panel = (uu[0] * 14.).floor() as usize;
                    c = tint(c, [0.96, 1.026, 0.99, 1.045, 1.][panel % 5]);
                }
                sheet.panel(
                    self,
                    [
                        [uu[0], vv[0]],
                        [uu[0], vv[1]],
                        [uu[1], vv[1]],
                        [uu[1], vv[0]],
                    ],
                    c,
                );
            }
        }
        if k == 0 && self.lod < 3 {
            self.sun(n)
        }
        if self.lod != 0 {
            return;
        }
        // Short gold stitches along the vertical bolt ropes.
        for side in SIDES {
            for j in 0..42 {
                let v = 0.03 + 0.94 * fraction(j, 42);
                let u = 0.5 + side * if k == 0 { 0.485 } else { 0.46 };
                let v1 = v + 0.012;
                let corners = [
                    [u - 0.0016, v],
                    [u - 0.0016, v1],
                    [u + 0.0016, v1],
                    [u + 0.0016, v],
                ];
                let ids = corners.map(|[u, v]| {
                    let id = sheet.stitch(self, u, v, self.gold.0);
                    self.mesh.vertices[id as usize].pos[2] += 0.014;
                    id
                });
                self.mesh.quad(ids[0], ids[1], ids[2], ids[3]);
            }
        }
    }

    fn jib(&mut self) {
        let n = [13, 6, 3, 1][self.lod];
        let origin = vec3(0., 8.48, -3.68);
        let sample = |u: f32, v: f32| {
            let camber = (PI * u).sin() * v;
            let p = origin.lerp(vec3(-0.19, 3.76, -7.84 + u * 3.83), v);
            p + vec3(-0.96 * camber, 0.21 * camber * v, -0.15 * (PI * v).sin())
        };
        for j in 0..n {
            let a = fraction(j, n);
            let b = fraction(j + 1, n);
            for i in 0..n {
                let c = if n > 1 && (i == 0 || j == n - 1) {
                    self.red
                } else {
                    self.ivory
                };
                let u = fraction(i, n);
                let w = fraction(i + 1, n);
                let [p, q, r, s] = [[u, a], [w, a], [w, b], [u, b]].map(|[u, v]| {
                    let normal = vec3(1., 0., 0.77 * (PI * u).cos());
                    self.mesh
                        .vertex(Vertex::new(sample(u, v), normal, c, SAIL, [u, v], 0.))
                });
                if j != 0 {
                    self.mesh.tri(p, q, r)
                }
                self.mesh.tri(p, r, s);
            }
        }
    }

    pub(super) fn streamer(&mut self) {
        let n = [28, 12, 5, 3][self.lod];
        let rows: &[f32] = if self.lod < 2 {
            &[0., 0.088, 0.79, 1.]
        } else {
            &[0., 1.]
        };
        let point = |u: f32, v: f32, s: f32| {
            let split = ((u - 0.53) / 0.47).max(0.);
            let tip = u * (1. - v * 0.141 * split);
            let y = s * (0.34 * (1. - v) + split * (0.18 * v + 0.19 + 0.09 * s));
            let h = 11.965 + y * (1. - 0.42 * u) + 0.11 * (TAU * 1.4 * tip).sin() - tip * 0.52;
            vec3(
                -4.39 * tip,
                h,
                0.32 + tip * 1.47 + 0.36 * (TAU * 1.38 * tip).sin() + y * 0.17 * tip,
            )
        };
        for s in SIDES {
            for i in 0..n {
                for (j, vs) in rows.windows(2).enumerate() {
                    let c = if rows.len() > 2 && (j == 0 || i == 0 || i == 3) {
                        self.gold.0
                    } else if j == 2 && s > 0. {
                        self.ivory
                    } else {
                        self.red
                    };
                    let (a, b) = (fraction(i, n), fraction(i + 1, n));
                    let mut ids = [[a, vs[0]], [b, vs[0]], [b, vs[1]], [a, vs[1]]].map(|[u, v]| {
                        let p = point(u, v, s);
                        let n = (point(u + 0.001, v, s) - p).cross(point(u, v + 0.001, s) - p) * s;
                        self.mesh.vertex(Vertex::new(
                            p,
                            n,
                            c,
                            FLAG,
                            [u, 0.5 + 0.5 * s * (1. - v)],
                            0.,
                        ))
                    });
                    if s < 0. {
                        ids.reverse()
                    }
                    self.mesh.quad(ids[0], ids[1], ids[2], ids[3]);
                }
            }
        }
    }

    pub(super) fn rig(&mut self) {
        for (z, h) in [(0.32, 12.39), (-3.49, 9.08)] {
            let foot = vec3(0., 2., z);
            let peak = vec3(0., h, z);
            if self.lod >= 2 {
                self.line(foot, peak, 0.117, EBONY);
            } else {
                let n = if self.lod == 0 { 12 } else { 6 };
                self.spar(foot, peak, 0.211, 0.073, n, self.teak);
                for (y, r) in [
                    (2.21, 0.241),
                    (2.63, 0.231),
                    (h - 0.61, 0.115),
                    (h - 0.15, 0.11),
                ] {
                    self.spar(vec3(0., y, z), vec3(0., y + 0.11, z), r, r, n, self.gold);
                }
                if self.lod == 0 {
                    self.turn(
                        peak,
                        Y,
                        10,
                        &[
                            (-0.15, 0.089, self.gold),
                            (-0.018, 0.126, self.gold),
                            (0.092, 0., self.gold),
                        ],
                    );
                }
            }
            if self.lod == 3 {
                continue;
            }
            for s in SIDES {
                let land = if z > 0. { 0.49 } else { -3.22 };
                let high = peak - Y * 0.62;
                let a = gunwale(land, s);
                let b = gunwale(land - 1.08, s);
                self.line(high, a, 0.034, STAY);
                self.line(high, b, 0.029, STAY);
                if self.lod == 0 {
                    self.line(high, a.lerp(b, 0.5), 0.018, STAY);
                    for j in 1..=16 {
                        let t = j as f32 * 0.039;
                        self.line(a.lerp(high, t), b.lerp(high, t), 0.012, HEMP);
                    }
                    for foot in [a, b] {
                        let block = foot.lerp(high, 0.076);
                        self.spar(
                            block - Y * 0.121,
                            block + Y * 0.121,
                            0.094,
                            0.078,
                            7,
                            self.teak,
                        );
                        self.line(foot - X * 0.044, block - X * 0.044, 0.018, HEMP);
                    }
                }
            }
        }
        for (k, sheet) in [MAIN, TOP, FORE].into_iter().enumerate() {
            self.cloth(k, sheet);
            let a = sheet.point(-0.044, 0.) + Y * 0.06;
            let b = sheet.point(1.044, 0.) + Y * 0.06;
            if self.lod >= 2 {
                self.line(a, b, 0.097, EBONY);
                continue;
            }
            let n = if self.lod == 0 { 9 } else { 5 };
            let mid = a.lerp(b, 0.5);
            self.spar(mid - Z * 0.33, mid + Z * 0.133, 0.141, 0.156, n, self.gold);
            for end in [a, b] {
                self.spar(mid, end, 0.134, 0.064, n, EBONY);
                self.line(
                    end,
                    vec3(
                        0.,
                        if k == 1 { 12.33 } else { sheet.head + 0.614 },
                        sheet.z - 0.23,
                    ),
                    0.024,
                    HEMP,
                );
                self.spar(
                    end.lerp(mid, 0.009),
                    end.lerp(mid, 0.045),
                    0.088,
                    0.095,
                    n,
                    self.gold,
                );
                let z = match k {
                    0 => 3.57,
                    1 => 2.25,
                    _ => -1.66,
                };
                self.line(end, gunwale(z, end.x.signum()), 0.021, STAY);
            }
            if self.lod == 0 {
                for j in 0..=16 {
                    let p = sheet.point(fraction(j, 16), 0.);
                    self.line(p - Y * 0.063, p + Y * 0.17, 0.023, HEMP);
                }
            }
        }
        self.jib();
        self.streamer();
        if self.lod < 3 {
            let fore = vec3(0., 8.97, -3.49);
            self.line(fore, vec3(0., 12.17, 0.32), 0.034, STAY);
            self.line(fore, vec3(0., 3.72, -7.93), 0.033, STAY);
        }
    }
}
