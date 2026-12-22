//! Four watchkeepers. Bone numbers occupy normal.w and are decoded as
//! round(normal.w * 127) by the renderer. Positions are ship-local metres.
use super::*;
use crate::{CLOTH, LIGHT};
use chart::{EventKind, Frame};
use glam::{Mat4, Quat};

const FEET: [Vec3; 4] = [
    vec3(0., 3.31, 5.3),
    vec3(-1.45, 3.31, 3.95),
    vec3(1.45, 3.31, 3.95),
    vec3(1.05, 3.31, 5.80),
];
/// Centre of the wheel. The four seats are placed around it.
pub const WHEEL: Vec3 = vec3(0., 4.14, 4.67);
const SKIN: Finish = paint([164, 107, 73], PAINT);
const SHADE: Finish = paint([29, 31, 37], PAINT);
const STRAW: Finish = paint([173, 143, 86], CLOTH);

#[derive(Default, Clone, Copy, Debug)]
pub struct Act {
    pub occupied: u8,
    pub song: Option<u8>,
    pub beat: f32,
    pub chorus: u8,
    pub accent: f32,
    pub ensemble: f32,
    pub signal: u8,
    pub horn: f32,
    pub pan: f32,
}
fn yard() -> Yard {
    Yard {
        mesh: Mesh::default(),
        lod: 0,
        enemy: false,
        moving_wheel: false,
        blue: paint([31, 58, 78], CLOTH),
        teak: EBONY,
        gold: paint([220, 166, 78], BRASS),
        red: [177, 39, 43],
        ivory: [221, 206, 165],
    }
}
fn mark(y: &mut Yard, start: usize, bone: usize) {
    for v in &mut y.mesh.vertices[start..] {
        v.normal[3] = bone as i8;
    }
}
fn part(y: &mut Yard, bone: usize, f: impl FnOnce(&mut Yard)) {
    let start = y.mesh.vertices.len();
    f(y);
    mark(y, start, bone);
}
fn segment(y: &mut Yard, a: Vec3, b: Vec3, r: f32, r2: f32, f: Finish, n: usize) {
    y.spar(a, b, r, r2, n, f);
}
// Rounded stock with inverse-scale corrected normals. Small ellipsoids keep
// ears, knuckles and hair locks legible without a separate texture.
fn oval(y: &mut Yard, c: Vec3, r: Vec3, f: Finish, n: usize) {
    let start = y.mesh.vertices.len();
    let mut profile = Vec::new();
    for j in 0..=4 {
        let a = PI * j as f32 / 4.;
        profile.push((
            1. - a.cos(),
            a.sin().max(0.) * if j == 4 { 0. } else { 1. },
            f,
        ));
    }
    y.turn(c - Y, Y, n, &profile);
    for v in &mut y.mesh.vertices[start..] {
        let p = (Vec3::from_array(v.pos) - c) * r + c;
        let normal = (vec3(v.normal[0] as f32, v.normal[1] as f32, v.normal[2] as f32) / r)
            .normalize()
            * 127.;
        v.pos = p.to_array();
        v.normal[..3].copy_from_slice(&[
            normal.x.round() as i8,
            normal.y.round() as i8,
            normal.z.round() as i8,
        ]);
    }
}
fn details(y: &mut Yard, seat: usize, coat: Finish, trim: Finish) {
    let p = FEET[seat];
    let old_lod = y.lod;
    y.lod = 2;
    let root = 1 + seat * 7;
    let hair = paint([24, 22, 27], PAINT);
    part(y, root + 1, |y| {
        oval(
            y,
            p + vec3(0., 1.423, 0.),
            vec3(0.145, 0.185, 0.137),
            SKIN,
            10,
        );
        // The upper cap and nape have irregular locks rather than a flat lid.
        y.turn(
            p + Y * 1.48,
            Y,
            12,
            &[
                (0., 0.148, hair),
                (0.07, 0.143, hair),
                (0.117, 0.09, hair),
                (0.133, 0., hair),
            ],
        );
        for j in 0..7 {
            let a = (j as f32 / 6. - 0.5) * 2.9;
            let c = p + vec3(
                a.sin() * 0.13,
                1.435 + 0.012 * (j as f32 * 2.).cos(),
                a.cos() * 0.12,
            );
            oval(y, c, vec3(0.035, 0.098, 0.04), hair, 5);
        }
        for side in SIDES {
            oval(
                y,
                p + vec3(side * 0.15, 1.415, -0.01),
                vec3(0.027, 0.052, 0.033),
                SKIN,
                5,
            );
            segment(
                y,
                p + vec3(side * 0.035, 1.453, -0.131),
                p + vec3(side * 0.105, 1.444, -0.116),
                0.014,
                0.009,
                SHADE,
                4,
            );
        }
        oval(
            y,
            p + vec3(0., 1.407, -0.127),
            vec3(0.032, 0.045, 0.029),
            SKIN,
            5,
        );
        if seat == 1 || seat == 2 {
            oval(
                y,
                p + vec3(0., 1.55, 0.122),
                vec3(0.071, 0.066, 0.085),
                hair,
                8,
            );
            y.turn(
                p + vec3(0., 1.55, 0.147),
                Z,
                4,
                &[(0., 0.044, trim), (0.028, 0.044, trim)],
            );
            for j in 0..5 {
                let x = (j as f32 - 2.) * 0.024;
                y.line(
                    p + vec3(x, 1.535, 0.18),
                    p + vec3(x * 0.5, 1.581, 0.142),
                    0.005,
                    paint([60, 53, 47], PAINT),
                );
            }
        } else {
            for j in 0..16 {
                let a = j as f32 * TAU / 16.;
                let d = vec3(a.cos(), 0., a.sin());
                y.line(
                    p + Y * 1.713 + d * 0.04,
                    p + Y * 1.557 + d * 0.37,
                    0.0045,
                    paint([115, 86, 49], CLOTH),
                );
            }
            for j in 0..4 {
                let h = 0.026 + j as f32 * 0.032;
                let radius = 0.38 * (1. - h / 0.195);
                y.turn(
                    p + Y * (1.54 + h),
                    Y,
                    16,
                    &[
                        (0., radius, paint([197, 162, 96], CLOTH)),
                        (0.004, radius, paint([197, 162, 96], CLOTH)),
                    ],
                );
            }
            y.turn(
                p + Y * 1.543,
                Y,
                16,
                &[
                    (
                        0.,
                        0.382,
                        paint(
                            if seat == 0 {
                                [78, 27, 31]
                            } else {
                                [75, 63, 39]
                            },
                            PAINT,
                        ),
                    ),
                    (0.012, 0.382, paint([115, 77, 43], PAINT)),
                ],
            );
        }
    });
    part(y, root, |y| {
        let stitch = paint(
            if seat == 0 {
                [208, 149, 76]
            } else {
                [99, 135, 148]
            },
            CLOTH,
        );
        // The upper back is slightly bowed. Visible seams trace the tailoring.
        for side in SIDES {
            y.path(
                &[
                    p + vec3(side * 0.19, 1.24, 0.19),
                    p + vec3(side * 0.25, 1.11, 0.22),
                    p + vec3(side * 0.23, 0.91, 0.25),
                    p + vec3(side * 0.20, 0.77, 0.27),
                ],
                0.008,
                stitch,
            );
            for j in 0..3 {
                let x = side * (0.07 + j as f32 * 0.06);
                y.line(
                    p + vec3(x, 0.70, 0.29),
                    p + vec3(x * 1.30, 0.49, 0.19),
                    0.007,
                    paint(tint(coat.0, 0.62), CLOTH),
                );
            }
        }
        y.turn(
            p + Y * 0.715,
            Y,
            12,
            &[
                (0., 0.326, paint([74, 54, 41], CLOTH)),
                (0.038, 0.326, paint([135, 102, 61], CLOTH)),
            ],
        );
        let center = p + vec3(0., 1.08, 0.275);
        for j in 0..4 {
            let a = j as f32 * TAU / 4.;
            let d = vec3(a.sin(), a.cos(), 0.);
            let o = center + d * 0.055;
            let side = vec3(d.y, -d.x, 0.) * 0.025;
            y.face([o - d * 0.042, o + side, o + d * 0.052, o - side], stitch);
        }
        y.line(center - Y * 0.14, center - Y * 0.072, 0.008, stitch);
        if seat == 3 {
            for j in 0..12 {
                let x = (j as f32 / 11. - 0.5) * 0.60;
                y.line(
                    p + vec3(x * 0.24, 1.26, 0.344),
                    p + vec3(x, 0.64, 0.344),
                    0.009,
                    paint(
                        if j % 2 == 0 {
                            [137, 113, 70]
                        } else {
                            [188, 157, 92]
                        },
                        CLOTH,
                    ),
                );
            }
        }
    });
    for side in 0..2 {
        let s = if side == 0 { -1. } else { 1. };
        let elbow = p + vec3(s * 0.38, 0.93, -0.15);
        let hand = if seat == 0 {
            vec3(s * 0.43, 4.42, 4.72)
        } else {
            p + vec3(s * 0.32, 0.93, -0.42)
        };
        part(y, root + 2 + side, |y| {
            oval(
                y,
                p + vec3(s * 0.27, 1.16, 0.),
                vec3(0.14, 0.15, 0.14),
                coat,
                4,
            );
            oval(
                y,
                elbow,
                vec3(0.105, 0.115, 0.105),
                paint(tint(coat.0, 0.83), CLOTH),
                4,
            );
            let cuff = hand.lerp(elbow, 0.22);
            segment(y, cuff, cuff.lerp(hand, 0.22), 0.092, 0.085, trim, 8);
            oval(y, hand - Z * 0.04, vec3(0.071, 0.067, 0.096), SKIN, 6);
            for finger in 0..3 {
                let x = (finger as f32 - 1.) * 0.035;
                segment(
                    y,
                    hand + vec3(x, -0.03, -0.092),
                    hand + vec3(x, -0.065, -0.063),
                    0.012,
                    0.013,
                    paint([130, 79, 56], PAINT),
                    4,
                );
            }
        });
    }
    y.lod = old_lod;
}
/// One watchkeeper. A bare one is only what it carries: the linstock, lantern and belt light,
/// for a body that comes from elsewhere.
fn make_person(y: &mut Yard, seat: usize, low: bool, enemy: bool, bare: bool) {
    let p = FEET[seat];
    if low {
        let coat = paint(
            if enemy {
                [72, 36, 46]
            } else if seat == 0 {
                [152, 38, 43]
            } else {
                [31, 58, 78]
            },
            CLOTH,
        );
        segment(y, p + Y * 0.61, p + Y * 1.24, 0.32, 0.25, coat, 3);
        segment(y, p + Y * 1.28, p + Y * 1.57, 0.14, 0.14, SHADE, 3);
        y.turn(p + Y * 1.52, Y, 4, &[(0., 0.33, STRAW), (0.18, 0., STRAW)]);
        for side in SIDES {
            segment(
                y,
                p + vec3(side * 0.27, 1.17, 0.),
                p + vec3(side * 0.34, 0.90, -0.35),
                0.12,
                0.07,
                coat,
                3,
            );
            segment(
                y,
                p + vec3(side * 0.15, 0.65, 0.),
                p + vec3(side * 0.23, 0.04, -0.03),
                0.14,
                0.09,
                EBONY,
                3,
            );
        }
        return;
    }
    let root = 1 + seat * 7;
    let n = if low { 4 } else { 8 };
    let coat = paint(
        if enemy {
            [72, 36, 46]
        } else if seat == 0 {
            [152, 38, 43]
        } else {
            [31, 58, 78]
        },
        CLOTH,
    );
    let trim = paint(
        if seat == 2 {
            [70, 157, 151]
        } else {
            [184, 54, 43]
        },
        CLOTH,
    );
    if !bare {
        details(y, seat, coat, trim);
    }
    let b = |offset: usize| if low { 0 } else { root + offset };
    if !bare {
        part(y, b(0), |y| {
            segment(y, p + Y * 0.64, p + Y * 1.24, 0.31, 0.27, coat, n);
            if !low {
                y.turn(
                    p + Y * 0.70,
                    Y,
                    n,
                    &[(0., 0.32, y.gold), (0.045, 0.32, y.gold)],
                );
                y.face(
                    [
                        p + vec3(-0.21, 0.78, -0.275),
                        p + vec3(-0.06, 0.76, -0.29),
                        p + vec3(0.23, 1.22, -0.22),
                        p + vec3(0.07, 1.26, -0.24),
                    ],
                    trim,
                );
                // The open front and two hanging coat panels leave a human silhouette.
                for side in SIDES {
                    segment(
                        y,
                        p + vec3(side * 0.22, 0.67, 0.),
                        p + vec3(side * 0.26, 0.43, 0.03),
                        0.16,
                        0.20,
                        coat,
                        4,
                    );
                }
                if seat == 3 {
                    for side in SIDES {
                        y.face(
                            [
                                p + vec3(0., 1.32, 0.12),
                                p + vec3(side * 0.40, 0.68, 0.20),
                                p + vec3(side * 0.27, 0.63, 0.32),
                                p + vec3(0., 1.28, 0.33),
                            ],
                            STRAW,
                        );
                    }
                }
            }
        });
        part(y, b(1), |y| {
            let neck = p + Y * 1.27;
            segment(
                y,
                neck,
                neck + Y * 0.075,
                0.085,
                0.09,
                if low { SHADE } else { SKIN },
                n,
            );
            if seat == 0 || seat == 3 {
                y.turn(
                    p + Y * 1.54,
                    Y,
                    if low { 6 } else { 16 },
                    &[
                        (0., 0.38, if seat == 0 { coat } else { STRAW }),
                        (0.16, 0.10, STRAW),
                        (0.19, 0., STRAW),
                    ],
                );
                if !low {
                    y.turn(
                        p + Y * 1.54,
                        Y,
                        16,
                        &[(0., 0.38, y.gold), (0.025, 0.38, y.gold)],
                    );
                }
            } else {
                y.turn(p + Y * 1.49, Y, n, &[(0., 0.15, trim), (0.07, 0.15, trim)]);
                if !low {
                    for side in SIDES {
                        y.face(
                            [
                                p + vec3(side * 0.03, 1.51, 0.14),
                                p + vec3(side * 0.12, 1.52, 0.13),
                                p + vec3(side * 0.18, 1.16, 0.20),
                                p + vec3(side * 0.11, 1.15, 0.21),
                            ],
                            trim,
                        );
                    }
                }
            }
        });
    }
    for side in 0..2 {
        let s = if side == 0 { -1. } else { 1. };
        let shoulder = p + vec3(s * 0.27, 1.17, 0.);
        let elbow = p + vec3(s * 0.38, 0.93, -0.15);
        let hand = if seat == 0 {
            vec3(s * 0.43, 4.42, 4.72)
        } else {
            p + vec3(s * 0.32, 0.93, -0.42)
        };
        part(y, b(2 + side), |y| {
            if !bare {
                segment(y, shoulder, elbow, 0.13, 0.105, coat, n);
                segment(y, elbow, hand, 0.10, 0.065, coat, n);
                if !low {
                    segment(y, hand, hand - Z * 0.10, 0.075, 0.06, SKIN, 6);
                }
            }
            if (seat == 1 || seat == 2) && side == 1 {
                segment(
                    y,
                    hand - Y * 0.11,
                    hand + vec3(0., 0.43, -0.38),
                    0.021,
                    0.018,
                    EBONY,
                    6,
                );
                segment(
                    y,
                    hand + vec3(0., 0.40, -0.36),
                    hand + vec3(0., 0.46, -0.40),
                    0.027,
                    0.013,
                    Finish([255, 113, 31], LIGHT, 1.6),
                    6,
                );
            }
            if seat == 3 && side == 1 && !low {
                let at = hand + vec3(0., 0.38, 0.);
                segment(y, hand - Y * 0.18, at + Y * 0.23, 0.025, 0.025, EBONY, 6);
                y.turn(at, X, 8, &[(0., 0.03, HEMP), (0.24, 0.03, HEMP)]);
                let c = at + X * 0.24 - Y * 0.18;
                y.turn(
                    c,
                    Y,
                    8,
                    &[
                        (-0.12, 0.10, y.gold),
                        (-0.08, 0.13, Finish([255, 186, 87], LIGHT, 0.9)),
                        (0.10, 0.13, y.gold),
                        (0.16, 0., y.gold),
                    ],
                );
            }
        });
        if bare {
            continue;
        }
        part(y, b(4 + side), |y| {
            let hip = p + vec3(s * 0.15, 0.66, 0.);
            let knee = p + vec3(s * 0.19, 0.31, -0.035);
            segment(y, hip, knee, 0.14, 0.12, coat, n);
            segment(
                y,
                knee,
                p + vec3(s * 0.23, 0.07, 0.02),
                0.12,
                0.09,
                EBONY,
                n,
            );
            if !low {
                y.block(
                    p + vec3(s * 0.23, 0.06, -0.06),
                    vec3(0.18, 0.12, 0.32),
                    BLACK,
                );
            }
        });
    }
    if !low && seat == 0 {
        part(y, b(0), |y| {
            let c = p + vec3(-0.33, 0.66, 0.08);
            segment(y, c + Y * 0.08, c + Y * 0.22, 0.025, 0.025, HEMP, 6);
            y.turn(
                c,
                Y,
                8,
                &[
                    (-0.11, 0.09, y.gold),
                    (-0.08, 0.11, Finish([255, 190, 78], LIGHT, 0.6)),
                    (0.08, 0.11, y.gold),
                    (0.11, 0., y.gold),
                ],
            );
        });
    }
}
/// Four articulated silhouettes and a wheel share one vertex/index batch.
pub fn company() -> Mesh {
    let mut y = yard();
    for seat in 0..4 {
        make_person(&mut y, seat, false, false, false);
    }
    wheel(&mut y);
    y.mesh
}
/// The wheel and what the four carry, with the same bones as [`company`], for bodies from the pak.
pub fn fittings() -> Mesh {
    let mut y = yard();
    for seat in 0..4 {
        make_person(&mut y, seat, false, false, true);
    }
    wheel(&mut y);
    y.mesh
}
fn wheel(y: &mut Yard) {
    part(y, 29, |y| {
        for i in 0..32 {
            let axis = |j| {
                let (s, c) = (j as f32 * TAU / 32.).sin_cos();
                vec3(c, s, 0.)
            };
            let d = axis(i);
            y.line(WHEEL + d * 0.514, WHEEL + axis(i + 1) * 0.514, 0.065, EBONY);
            y.line(
                WHEEL + d * 0.514 + Z * 0.054,
                WHEEL + axis(i + 1) * 0.514 + Z * 0.054,
                0.017,
                y.gold,
            );
            if i % 4 == 0 {
                segment(
                    y,
                    WHEEL + d * 0.1,
                    WHEEL + d * 0.70,
                    0.035,
                    0.047,
                    y.gold,
                    6,
                );
            }
        }
    });
}
/// Distant watchkeepers have no joints or emission commands.
pub fn watch(enemy: bool) -> Mesh {
    let mut y = yard();
    for seat in 0..4 {
        make_person(&mut y, seat, true, enemy, false);
    }
    y.mesh
}
fn around(p: Vec3, q: Quat, shift: Vec3) -> Mat4 {
    Mat4::from_rotation_translation(q, p - q * p + shift)
}
fn set(out: &mut [[f32; 4]; 64], bone: usize, m: Mat4, light: f32) {
    let (_, q, p) = m.to_scale_rotation_translation();
    out[(bone - 1) * 2] = q.to_array();
    out[(bone - 1) * 2 + 1] = p.extend(light).to_array();
}
fn finite(v: f32) -> f32 {
    if v.is_finite() { v } else { 0. }
}
/// Deterministic procedural joints driven solely by received game state.
/// Each pair is quaternion xyzw followed by translation xyz and light gain.
pub fn pose(f: &Frame, act: Act) -> [[f32; 4]; 64] {
    let mut out = [[0., 0., 0., 1.]; 64];
    let t = finite(f.time);
    let pulse = (finite(act.beat) * TAU).cos();
    let singing = act.song.is_some();
    let amount = if singing { 1. } else { 0. };
    let cloak = if f.dimmed { 1. } else { 0. };
    let sail = f
        .events
        .iter()
        .rev()
        .find(|e| e.kind == EventKind::Sail)
        .map_or(0., |e| (-((t - e.time).max(0.) * 3.).powi(2)).exp());
    for (seat, p) in FEET.into_iter().enumerate() {
        let bone = 1 + seat * 7;
        let live = act.occupied & (1 << seat) != 0;
        let accent = if act.chorus & (1 << seat) != 0 {
            finite(act.accent).clamp(0., 1.)
        } else {
            0.
        };
        let light = (if live { 1. } else { 0.25 })
            * (1. - cloak * 0.9)
            * (1. + accent * 1.8 + finite(act.ensemble).clamp(0., 1.) * 0.35);
        let duck = finite(f.ship.flash).clamp(0., 1.) * 0.18 + cloak * 0.19;
        let bounce = amount * (1. - pulse) * 0.018 + accent * 0.045;
        let roll = (-finite(f.ship.roll) * 0.55 + 0.018 * (t * 1.6 + seat as f32).sin())
            .clamp(-0.25, 0.25);
        let root = around(
            p,
            Quat::from_rotation_z(roll) * Quat::from_rotation_x(duck),
            vec3(0., -duck - bounce, 0.),
        );
        set(&mut out, bone, root, light);
        let head = p + Y * 1.32;
        set(
            &mut out,
            bone + 1,
            root * around(
                head,
                Quat::from_rotation_y(finite(act.pan).clamp(-1., 1.) * 0.35),
                Vec3::ZERO,
            ),
            light,
        );
        for side in 0..2 {
            let s = if side == 0 { -1. } else { 1. };
            let pivot = p + vec3(s * 0.27, 1.17, 0.);
            let mut x = 0.;
            let mut z = 0.;
            if seat == 0 {
                z = -finite(f.rudder).clamp(-1., 1.) * 0.27;
                if side == 1 {
                    x -= sail * 0.9;
                }
            } else if seat == 1 || seat == 2 {
                let k = seat - 1;
                let loading = finite(f.ship.cooldown[k]).max(0.);
                x = if loading > 0.1 {
                    0.17 + 0.15 * (t * 4.5).sin()
                } else {
                    0.
                };
                let flash = finite(f.ship.flash).clamp(0., 1.);
                x += flash * 0.4;
            } else {
                x -= finite(f.gathering).clamp(0., 1.) * 0.95;
                if f.repairing {
                    x += 0.8 + 0.3 * (t * TAU * 3.).sin();
                }
                if act.signal > 0 && side == 1 {
                    z += s * (0.4 + finite(act.horn).clamp(0., 1.) * 0.5);
                    x -= 0.45;
                }
            }
            if singing {
                let tavern = matches!(act.song, Some(2 | 6 | 7));
                let work = matches!(act.song, Some(0 | 5));
                x += if tavern {
                    -0.7 - 0.16 * pulse
                } else if work {
                    0.25 * pulse
                } else {
                    0.045 * pulse
                };
            }
            x -= accent * 0.22;
            set(
                &mut out,
                bone + 2 + side,
                root * around(
                    pivot,
                    Quat::from_rotation_z(z) * Quat::from_rotation_x(x),
                    Vec3::ZERO,
                ),
                light,
            );
            let hip = p + vec3(s * 0.15, 0.66, 0.);
            set(
                &mut out,
                bone + 4 + side,
                root * around(
                    hip,
                    Quat::from_rotation_x(-duck * 0.8 + s * bounce),
                    Vec3::ZERO,
                ),
                light,
            );
        }
    }
    set(
        &mut out,
        29,
        around(
            WHEEL,
            Quat::from_rotation_z(-finite(f.rudder).clamp(-1., 1.) * TAU * 0.8),
            Vec3::ZERO,
        ),
        1.,
    );
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn meshes_and_joint_limits() {
        let m = company();
        eprintln!(
            "company {} triangles, watch {} triangles",
            m.indices.len() / 3,
            watch(false).indices.len() / 3
        );
        m.validate();
        assert!(m.indices.len() / 3 < 7000);
        assert!(m.vertices.iter().any(|v| v.normal[3] == 29));
        assert!(m.vertices.iter().all(|v| (1..=29).contains(&v.normal[3])));
        for enemy in [false, true] {
            let m = watch(enemy);
            m.validate();
            assert!(m.indices.len() / 3 <= 420, "{}", m.indices.len() / 3);
            assert!(m.vertices.iter().all(|v| v.normal[3] == 0));
        }
        flagship().validate();
    }
    #[test]
    fn all_poses_finite_and_normalized() {
        for i in 0..720 {
            let f = Frame {
                time: i as f32 / 60.,
                rudder: (i as f32 * 0.07).sin(),
                dimmed: i % 2 == 0,
                gathering: 0.5,
                repairing: i % 3 == 0,
                ..Frame::default()
            };
            let a = Act {
                occupied: 15,
                song: Some((i % 12) as u8),
                beat: i as f32 * 0.032,
                chorus: 15,
                accent: 0.8,
                ensemble: 1.,
                signal: 1,
                horn: 0.8,
                pan: 0.5,
            };
            let data = pose(&f, a);
            assert!(data.iter().flatten().all(|x| x.is_finite()));
            for j in 0..32 {
                assert!((Quat::from_array(data[j * 2]).length() - 1.).abs() < 0.0001);
            }
        }
    }
}
