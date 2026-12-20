//! Lofted frames and strakes. The same mould surface locates trim and ports.
use super::*;

pub(super) const BOW: f32 = -6.93;
pub(super) const STERN: f32 = 6.16;
pub(super) fn sheer(z: f32) -> f32 {
    2.01 + 0.92 * (-z / 6.93).max(0.).powi(4) + 0.39 * (z / 6.16).max(0.).powi(3)
}
pub(super) fn beam(z: f32) -> f32 {
    let x = (-z / 6.93).max(0.);
    2.2 - 2.16 * x.powf(2.75) - 0.64 * (z / 6.16).max(0.).powi(3)
}
fn frame(z: f32, t: f32) -> Vec3 {
    let rake = if z < 0. {
        1.77 * (-z / 6.93).powi(4)
    } else {
        -1.48 * (z / 6.16).powi(4)
    };
    let x = beam(z) * (0.05 + 0.97 * (t * 1.85).sin().powf(0.78));
    vec3(
        x,
        -1.94 + t * (sheer(z) + 1.94),
        z + rake * (1. - t).powi(2),
    )
}
fn side(z: f32, t: f32, s: f32, offset: f32) -> Vec3 {
    let p = frame(z, t);
    vec3(s * (p.x + offset), p.y, p.z)
}
pub(super) fn gunwale(z: f32, s: f32) -> Vec3 {
    side(z, 1., s, 0.)
}

impl Yard {
    fn strake(&mut self, zs: &[f32], a: (f32, f32), b: (f32, f32), f: Finish) {
        for s in SIDES {
            let first = self.mesh.vertices.len() as u32;
            for &z in zs {
                for (t, offset) in [a, b] {
                    let dz = side(z + 0.001, t, s, offset) - side(z - 0.001, t, s, offset);
                    let dt = side(z, b.0, s, b.1) - side(z, a.0, s, a.1);
                    self.v(side(z, t, s, offset), s * dt.cross(dz), f);
                }
            }
            for i in 0..zs.len() - 1 {
                let k = first + 2 * i as u32;
                if s > 0. {
                    self.mesh.quad(k, k + 1, k + 3, k + 2)
                } else {
                    self.mesh.quad(k, k + 2, k + 3, k + 1)
                }
            }
        }
    }
    pub(super) fn hull(&mut self) {
        let n = [28, 16, 10, 5][self.lod];
        let zs: Vec<_> = (0..=n)
            .map(|i| BOW + (STERN - BOW) * fraction(i, n))
            .collect();
        let ts: &[f32] = match self.lod {
            0 => &[
                0., 0.048, 0.11, 0.18, 0.25, 0.32, 0.39, 0.46, 0.50, 0.555, 0.61, 0.665, 0.72,
                0.775, 0.83, 0.885, 0.94, 1.,
            ],
            1 => &[0., 0.11, 0.23, 0.39, 0.5, 0.58, 0.67, 0.78, 0.91, 1.],
            2 => &[0., 0.16, 0.36, 0.58, 0.89, 0.94, 1.],
            _ => &[0., 0.36, 0.91, 1.],
        };
        for (i, ab) in ts.windows(2).enumerate() {
            let (a, b) = (ab[0], ab[1]);
            let wood = if b <= 0.5 {
                paint(
                    if self.enemy {
                        [48, 32, 40]
                    } else {
                        [108, 46, 37]
                    },
                    WOOD,
                )
            } else if b < 0.6 || b > 0.94 {
                EBONY
            } else if a >= 0.88 {
                self.gold
            } else {
                self.blue
            };
            let f = Finish(
                tint(wood.0, [0.93, 1.05, 0.98, 1.08, 0.89][i % 5]),
                wood.1,
                0.,
            );
            if self.lod == 0 {
                self.strake(&zs, (a, -0.009), (a + 0.004, 0.), EBONY);
                self.strake(&zs, (a + 0.004, 0.), (b - 0.003, 0.), f);
                self.strake(
                    &zs,
                    (b - 0.003, 0.),
                    (b, -0.009),
                    Finish(tint(f.0, 1.2), f.1, 0.),
                );
            } else {
                self.strake(&zs, (a, 0.), (b, 0.), f);
            }
            for (z, s) in [(STERN, 1.), (BOW, -1.)] {
                self.face(
                    [
                        side(z, a, -s, 0.),
                        side(z, a, s, 0.),
                        side(z, b, s, 0.),
                        side(z, b, -s, 0.),
                    ],
                    f,
                );
            }
        }
        let boards = [19, 5, 1, 1][self.lod];
        for span in zs.windows(2) {
            let (a, b) = (span[0], span[1]);
            self.face(
                [
                    side(a, 0., -1., 0.),
                    side(a, 0., 1., 0.),
                    side(b, 0., 1., 0.),
                    side(b, 0., -1., 0.),
                ],
                EBONY,
            );
            let deck = |z: f32, u: f32| side(z, 1., 2. * u - 1., 0.);
            for j in 0..boards {
                let u = fraction(j, boards);
                let v = fraction(j + 1, boards);
                let k = [1.09, 0.96, 1.16, 1.03, 1.21, 0.91, 1.14][j % 7];
                let l = if self.lod == 0 { u + 0.004 } else { u };
                self.face(
                    [deck(a, l), deck(b, l), deck(b, v), deck(a, v)],
                    paint(tint(self.teak.0, k), WOOD),
                );
                if self.lod == 0 {
                    self.face([deck(a, u), deck(b, u), deck(b, l), deck(a, l)], EBONY)
                }
            }
        }
        if self.lod >= 2 {
            return;
        }
        // Double wale, waterline copper and the bright sheer rail.
        for (h, w, d, f) in [
            (0.503, 0.022, 0.03, COPPER),
            (0.569, 0.013, 0.034, self.gold),
            (0.659, 0.026, 0.06, EBONY),
            (0.686, 0.009, 0.055, self.gold),
            (0.911, 0.022, 0.065, self.gold),
            (0.969, 0.03, 0.07, self.teak),
        ] {
            if self.lod == 0 {
                self.strake(&zs, (h - 0.006, 0.), (h, d), EBONY);
                self.strake(&zs, (h + w, d), (h + w + 0.006, 0.), f);
            }
            self.strake(&zs, (h, d), (h + w, d), f);
        }
        for s in SIDES {
            for z in [-5.75, -4.25, -2., 0., 2., 4., 5.45] {
                let mut last = side(z, 0.3, s, 0.022);
                for t in [0.49, 0.67, 0.81, 1.] {
                    let p = side(z, t, s, 0.038);
                    self.line(last, p, if self.lod == 0 { 0.04 } else { 0.05 }, COPPER);
                    if self.lod == 0 && t > 0.6 {
                        self.spar(p, p + s * X * 0.07, 0.059, 0.038, 6, self.gold);
                    }
                    last = p;
                }
            }
            let rail: Vec<_> = zs.iter().map(|&z| gunwale(z, s) + Y * 0.065).collect();
            self.path(&rail, 0.104, EBONY);
            if self.lod == 0 {
                self.path(
                    &rail.iter().map(|p| p + Y * 0.075).collect::<Vec<_>>(),
                    0.048,
                    self.gold,
                );
            }
            for i in 0..17 {
                let z = -6.65 + fraction(i, 16) * 10.04;
                let foot = gunwale(z, s);
                self.spar(
                    foot,
                    foot + Y * 0.55,
                    0.06,
                    0.044,
                    if self.lod == 0 { 6 } else { 3 },
                    self.teak,
                );
                if i > 0 {
                    let prev = gunwale(z - 10.04 / 16., s);
                    for (h, r, f) in [(0.53, 0.063, self.teak), (0.34, 0.021, self.gold)] {
                        self.line(prev + Y * h, foot + Y * h, r, f);
                    }
                }
            }
        }
    }

    pub(super) fn guns(&mut self) {
        if self.lod == 3 {
            return;
        }
        for s in SIDES {
            for z in [-3., -1., 1., 3.] {
                let base = vec3(s * beam(z), 1.22, z);
                let dir = s * X;
                let muzzle = 2.57 - beam(z);
                if self.lod == 2 {
                    self.line(base - dir * 0.12, base + dir * muzzle, 0.18, BLACK);
                    continue;
                }
                // Recessed port with a pitched storm shutter above the barrel.
                let port = |dy: f32, dz: f32| vec3(s * (beam(z + dz) + 0.066), 1.22 + dy, z + dz);
                let corners = [
                    port(-0.31, 0.37 * s),
                    port(-0.31, -0.37 * s),
                    port(0.31, -0.37 * s),
                    port(0.31, 0.37 * s),
                ];
                self.face(corners, BLACK);
                if self.lod == 0 {
                    for j in 0..4 {
                        self.line(corners[j], corners[(j + 1) % 4], 0.043, self.teak)
                    }
                    let d = dir * 0.35 + Y * 0.18;
                    self.face(
                        [corners[2], corners[3], corners[3] + d, corners[2] + d],
                        self.teak,
                    );
                    self.line(corners[2] + d, corners[3] + d, 0.038, self.gold);
                    let m = muzzle;
                    self.turn(
                        base,
                        dir,
                        12,
                        &[
                            (-0.15, 0.21, STEEL),
                            (0.11, 0.18, COPPER),
                            (0.14, 0.18, STEEL),
                            (m - 0.098, 0.14, self.gold),
                            (m - 0.072, 0.177, COPPER),
                            (m, 0.177, self.gold),
                            (m, 0.109, TAR),
                            (m - 0.14, 0.103, BLACK),
                            (m - 0.14, 0., BLACK),
                        ],
                    );
                } else {
                    self.turn(
                        base,
                        dir,
                        6,
                        &[
                            (-0.1, 0.21, STEEL),
                            (muzzle, 0.16, COPPER),
                            (muzzle, 0.09, BLACK),
                            (muzzle, 0., BLACK),
                        ],
                    );
                }
            }
        }
    }
}
