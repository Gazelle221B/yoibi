//! The drifting light: a ruined copper armillary around a stolen star.
use super::{
    flora::vine,
    grain::{noise, ramp, rgb},
    kit::{Kit, Paint, flow, hang, paint, shift, stand},
};
use crate::{BRASS, GLASS, LIGHT, STONE, WOOD};
use glam::{Affine3A, EulerRot, Quat, Vec3, vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Height of the glowing core above the waterline.
pub const CORE: Vec3 = Vec3::new(0.0, 5.0, 0.0);

const COPPER: Paint = paint(BRASS, 186, 112, 70, 0.1);
const BRIGHT: Paint = paint(BRASS, 220, 164, 88, 0.06);
const PATINA: Paint = paint(BRASS, 92, 154, 136, 0.12);
const STAR: Paint = paint(LIGHT, 74, 255, 226, 0.08).glow(5.0);
const SHARD: Paint = paint(GLASS, 118, 232, 220, 0.12).glow(1.6);

fn tilt(x: f32, y: f32, z: f32) -> Affine3A {
    Affine3A::from_rotation_translation(Quat::from_euler(EulerRot::YXZ, y, x, z), CORE)
}

/// Engraved band: copper rails, a bright scale and studs at every division.
fn scale(k: &mut Kit, r: f32, w: f32, h: f32, arc: [f32; 2], marks: usize, p: Paint) {
    let segs = (k.pick(56, 18, 9) as f32 * (arc[1] - arc[0]) / TAU).ceil() as usize;
    k.hoop(r, w, h, arc, segs, p);
    if k.lod > 0 {
        return;
    }
    for s in [-1.0, 1.0] {
        k.within(shift(0.0, s * h * 0.9, 0.0), |k| {
            k.hoop(r, w * 1.18, h * 0.14, arc, segs, BRIGHT)
        });
    }
    for i in 0..marks {
        let a = arc[0] + (arc[1] - arc[0]) * (i as f32 + 0.5) / marks as f32;
        let long = if i % 5 == 0 { 0.72 } else { 0.4 };
        k.within(stand(vec3(a.sin(), 0.0, a.cos()) * r, a), |k| {
            k.block(Vec3::ZERO, vec3(0.025, h * long, w * 1.12), BRIGHT);
        });
    }
}

pub fn build(k: &mut Kit) {
    float(k);
    rings(k);
    core(k);
    if k.lod < 2 {
        relics(k);
    }
}

fn float(k: &mut Kit) {
    let segs = k.pick(40, 16, 8);
    let round = k.pick(9, 5, 3);
    // A flooded pontoon, verdigris above and weed below the waterline.
    let mut prev: Vec<u32> = vec![];
    for i in 0..=segs {
        let a = TAU * i as f32 / segs as f32;
        let out = vec3(a.sin(), 0.0, a.cos());
        let ring: Vec<u32> = (0..=round)
            .map(|j| {
                let b = TAU * j as f32 / round as f32;
                let n = out * b.cos() + Vec3::Y * b.sin();
                let p = out * 4.7 + n * 0.82 + Vec3::Y * 0.1;
                let grime = noise(p * 1.3);
                let c =
                    rgb(94, 146, 130).lerp(rgb(178, 112, 74), ramp(-0.1, 0.6, grime + n.y * 0.3));
                let c = c.lerp(rgb(58, 82, 60), ramp(0.45, -0.1, p.y + grime * 0.3));
                k.put(p, n, c, BRASS, [a * 4.7, b], 0.0)
            })
            .collect();
        if i > 0 {
            for j in 0..round {
                k.mesh.quad(prev[j], ring[j], ring[j + 1], prev[j + 1]);
            }
        }
        prev = ring;
    }
    if k.lod == 2 {
        return;
    }
    // Catwalk, missing a bite, and hull ribs reaching down to a counterweight.
    let boards = k.pick(52, 0, 0);
    for i in 0..boards {
        let a = 0.5 + 5.1 * i as f32 / boards as f32;
        let long = 0.62 + 0.16 * (i as f32 * 2.7).sin();
        let gone = [7, 8, 23, 40].contains(&i);
        if !gone {
            k.within(
                stand(vec3(a.sin(), 0.0, a.cos()) * 3.9 + Vec3::Y * 0.86, a),
                |k| {
                    k.block(
                        Vec3::ZERO,
                        vec3(0.16, 0.05, long),
                        paint(WOOD, 138, 104, 78, 0.22),
                    );
                },
            );
        }
    }
    let n = k.pick(8, 4, 0);
    for i in 0..n {
        let a = TAU * (i as f32 + 0.5) / n as f32;
        k.within(stand(Vec3::ZERO, a), |k| {
            let hull = [
                (vec3(0.0, 0.2, 4.6), 0.16),
                (vec3(0.0, -1.5, 3.6), 0.14),
                (vec3(0.0, -2.8, 1.2), 0.12),
                (vec3(0.0, -3.1, 0.0), 0.1),
            ];
            k.tube(&hull, k.pick(5, 3, 3), PATINA);
            // Collars, then a stanchion curling up to the horizon ring.
            let broken = i == 2;
            let arm = [
                vec3(0.0, 0.7, 4.8),
                vec3(0.0, 1.9, 5.75),
                vec3(0.0, 3.4, 6.0),
                vec3(0.0, 4.75, 5.45),
            ];
            let arm = flow(&arm, k.pick(12, 4, 2));
            let upto = if broken { arm.len() * 2 / 3 } else { arm.len() };
            k.strap(
                &arm[..upto],
                Vec3::X,
                0.16,
                0.1,
                if i % 2 == 0 { COPPER } else { PATINA },
            );
            if k.lod == 0 {
                k.rod(
                    vec3(0.0, 1.2, 4.0),
                    vec3(0.0, 2.6, 5.85),
                    0.06,
                    0.06,
                    5,
                    BRIGHT,
                );
                k.block(vec3(0.0, 0.12, 4.7), vec3(0.2, 0.92, 0.92), COPPER);
                k.orb(vec3(0.0, 1.2, 4.0), Vec3::splat(0.16), 7, 5, BRIGHT);
            }
        });
    }
    k.orb(
        vec3(0.0, -3.0, 0.0),
        vec3(0.8, 0.6, 0.8),
        k.pick(10, 6, 4),
        k.pick(6, 4, 3),
        PATINA,
    );
}

fn rings(k: &mut Kit) {
    // Horizon, torn open toward the east.
    k.within(shift(0.0, 5.0, 0.0), |k| {
        scale(k, 5.5, 0.32, 0.09, [0.35, TAU - 0.5], 72, COPPER)
    });
    // Meridian and its polar frame, leaning at the earth's tilt.
    k.within(tilt(FRAC_PI_2, 0.5, 0.0), |k| {
        scale(k, 5.05, 0.1, 0.3, [0.0, TAU], 72, COPPER)
    });
    k.within(tilt(FRAC_PI_2, 0.5 + FRAC_PI_2, 0.2), |k| {
        scale(k, 4.72, 0.09, 0.2, [0.7, TAU], 60, PATINA)
    });
    k.within(tilt(0.41, 0.5, 0.0), |k| {
        scale(k, 4.4, 0.08, 0.26, [0.0, TAU], 60, BRIGHT)
    });
    // Zodiac band, wide and tilted against the equator.
    k.within(tilt(0.82, 1.4, 0.1), |k| {
        scale(k, 4.02, 0.06, 0.46, [0.2, TAU - 0.9], 48, PATINA);
        for i in 0..k.pick(12, 0, 0) {
            let a = 0.4 + i as f32 * 0.43;
            k.within(stand(vec3(a.sin(), 0.0, a.cos()) * 4.09, a), |k| {
                k.orb(Vec3::ZERO, vec3(0.2, 0.2, 0.06), 8, 4, BRIGHT);
            });
        }
    });
    if k.lod < 2 {
        k.within(tilt(1.15, -0.4, 0.3), |k| {
            scale(k, 2.75, 0.07, 0.16, [0.0, TAU], 36, BRIGHT)
        });
        k.within(tilt(0.25, 0.8, 0.9), |k| {
            scale(k, 2.3, 0.06, 0.12, [0.0, TAU], 30, COPPER)
        });
    }
    // Polar axis, split around the core, with sun and arrow finials.
    k.within(tilt(0.41, 0.5, 0.0), |k| {
        let s = k.pick(8, 5, 3);
        for e in [-1.0, 1.0] {
            let y = Vec3::Y * e;
            k.tube(
                &[
                    (y * 1.5, 0.05),
                    (y * 2.2, 0.12),
                    (y * 5.0, 0.1),
                    (y * 6.5, 0.04),
                ],
                s,
                BRIGHT,
            );
            if k.lod < 2 {
                k.orb(y * 5.1, vec3(0.34, 0.2, 0.34), s + 2, 5, COPPER);
                k.orb(y * 2.3, vec3(0.2, 0.28, 0.2), s, 5, COPPER);
            }
        }
        if k.lod < 2 {
            let rays = k.pick(16, 8, 0);
            let c = Vec3::Y * 6.5;
            k.orb(c, vec3(0.3, 0.3, 0.12), 10, 6, BRIGHT);
            for i in 0..rays {
                let a = TAU * i as f32 / rays as f32;
                let d = vec3(a.sin(), a.cos(), 0.0);
                let side = vec3(d.y, -d.x, 0.0) * 0.09;
                let long = if i % 2 == 0 { 0.95 } else { 0.62 };
                k.poly(
                    &[c + d * 0.26 - side, c + d * 0.26 + side, c + d * long],
                    Vec3::Z,
                    BRIGHT,
                );
            }
        }
    });
}

fn core(k: &mut Kit) {
    k.within(shift(CORE.x, CORE.y, CORE.z), |k| {
        // A cut star: two nested solids so facets catch the eye at any range.
        k.orb(
            Vec3::ZERO,
            Vec3::splat(0.82),
            k.pick(12, 8, 6),
            k.pick(8, 6, 4),
            STAR,
        );
        let n = k.pick(12, 6, 0);
        for i in 0..n {
            let y = 1.0 - 2.0 * (i as f32 + 0.5) / n as f32;
            let a = i as f32 * 2.399_963;
            let d = vec3(
                a.sin() * (1.0 - y * y).sqrt(),
                y,
                a.cos() * (1.0 - y * y).sqrt(),
            );
            let (u, v) = d.any_orthonormal_pair();
            let long = if i % 3 == 0 { 1.75 } else { 1.32 };
            for j in 0..4 {
                let at = |j: usize| {
                    let (s, c) = (FRAC_PI_2 * j as f32).sin_cos();
                    d * 0.86 + (u * c + v * s) * 0.2
                };
                let m = (at(j) + at(j + 1)) * 0.5 - d * 0.86;
                k.poly(&[at(j), at(j + 1), d * long], m, SHARD);
            }
        }
        if k.lod == 0 {
            for i in 0..4 {
                k.within(stand(Vec3::ZERO, PI * 0.5 * i as f32 + 0.3), |k| {
                    for s in [-1.0, 1.0] {
                        let claw = [
                            (vec3(0.0, s * 2.1, 0.0), 0.09),
                            (vec3(0.0, s * 1.75, 0.85), 0.08),
                            (vec3(0.0, s * 0.95, 1.22), 0.055),
                            (vec3(0.0, s * 0.45, 1.02), 0.02),
                        ];
                        k.tube(&claw, 5, BRIGHT);
                    }
                });
            }
        }
    });
}

fn relics(k: &mut Kit) {
    // Planets on crooked arms.
    let planets: [(f32, f32, f32, Paint); 3] = [
        (2.0, 3.35, 0.36, paint(BRASS, 66, 92, 152, 0.06)),
        (3.7, 3.0, 0.24, paint(BRASS, 206, 84, 56, 0.06)),
        (5.3, 3.5, 0.44, PATINA),
    ];
    for (a, r, size, p) in planets {
        let at = CORE + vec3(a.sin() * r, (a * 1.7).sin() * 0.9, a.cos() * r);
        k.orb(at, Vec3::splat(size), k.pick(12, 6, 4), k.pick(8, 4, 3), p);
        let hub = CORE - Vec3::Y * 2.2;
        k.tube(
            &[
                (hub, 0.05),
                (hub.lerp(at, 0.6) - Vec3::Y * 0.6, 0.045),
                (at, 0.04),
            ],
            k.pick(5, 3, 3),
            BRIGHT,
        );
        if k.lod == 0 {
            k.within(
                Affine3A::from_rotation_translation(Quat::from_rotation_x(0.5), at),
                |k| k.hoop(size * 1.6, 0.05, 0.02, [0.0, TAU], 18, BRIGHT),
            );
        }
    }
    // The torn piece of horizon, half drowned against the float.
    let fallen = Affine3A::from_rotation_translation(
        Quat::from_euler(EulerRot::YXZ, 0.2, 1.05, 0.35),
        vec3(-1.2, 0.4, 1.4),
    );
    k.within(fallen, |k| {
        scale(k, 5.4, 0.3, 0.09, [-0.15, 0.62], 10, PATINA)
    });
    if k.lod > 0 {
        return;
    }
    for i in 0..5 {
        let a = 0.9 + i as f32 * 1.25;
        let (p, q) = (
            vec3(a.sin() * 5.5, 5.0, a.cos() * 5.5),
            vec3((a + 0.6).sin() * 5.5, 5.0, (a + 0.6).cos() * 5.5),
        );
        let links = 11;
        for j in 0..links {
            let at = |j: usize| hang(p, q, 1.5, j as f32 / links as f32);
            let (u, v) = (at(j), at(j + 1));
            let side = if j % 2 == 0 {
                Vec3::Y
            } else {
                (v - u).cross(Vec3::Y).normalize()
            };
            k.strap(&[u, v], side, 0.07, 0.022, COPPER);
        }
        let low = hang(p, q, 1.5, 0.5);
        k.within(shift(low.x, low.y - 0.62, low.z), |k| {
            k.lathe(
                &[
                    (0.27, 0.0),
                    (0.2, 0.16),
                    (0.14, 0.42),
                    (0.05, 0.54),
                    (0.0, 0.62),
                ],
                9,
                BRIGHT,
            )
        });
    }
    for i in 0..9 {
        let a = i as f32 * 2.4;
        let r = if i % 2 == 0 { 5.5 } else { 4.7 };
        vine(
            k,
            vec3(a.sin() * r, if i % 2 == 0 { 4.9 } else { 0.5 }, a.cos() * r),
            0.9 + 0.3 * (i % 3) as f32,
            i as u32 + 40,
        );
    }
    for i in 0..22 {
        let a = i as f32 * 2.399;
        let c = vec3(
            a.sin() * 5.35,
            0.22 + 0.16 * (i as f32 * 1.7).sin(),
            a.cos() * 5.35,
        );
        let s = 0.12 + 0.09 * (i as f32 * 3.1).sin().abs();
        k.boulder(c, vec3(s, s * 0.8, s), i as u32, false, |_, _| {
            (STONE, rgb(206, 196, 176))
        });
    }
}
