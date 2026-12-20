//! The harbour light: banded stone tower, brass gallery and lantern room.
use super::{
    grain::unit,
    kit::{Kit, Paint, paint, shift, stand},
    village::{DARK, GOLD, INDIGO, MASONRY, PLASTER, VERMILION, WINDOW},
};
use crate::{BRASS, GLASS, LIGHT, STONE};
use glam::{Vec3, vec3};
use std::f32::consts::{PI, TAU};

/// Lens centre above the tower's footing.
pub const FOCUS: f32 = 20.4;
const SHAFT: [f32; 2] = [3.2, 16.8];
const BANDS: [(f32, Paint); 5] = [
    (5.9, PLASTER),
    (8.3, VERMILION),
    (11.0, PLASTER),
    (13.4, INDIGO),
    (16.8, PLASTER),
];
const LENS: Paint = paint(LIGHT, 255, 222, 158, 0.0).glow(6.0);

fn girth(y: f32) -> f32 {
    let t = ((y - SHAFT[0]) / (SHAFT[1] - SHAFT[0])).clamp(0.0, 1.0);
    2.15 + 1.25 * (1.0 - t).powf(1.55)
}
fn band(y: f32) -> Paint {
    BANDS.iter().find(|b| y < b.0).unwrap_or(&BANDS[4]).1
}

pub fn tower(k: &mut Kit) {
    if k.lod == 2 {
        let mut rows = vec![(4.2, -1.5), (3.4, SHAFT[0])];
        rows.extend(BANDS.iter().map(|b| (girth(b.0), b.0)));
        rows.extend([
            (3.3, 17.8),
            (1.7, 18.0),
            (1.5, 21.8),
            (2.4, 21.8),
            (0.0, 25.2),
        ]);
        let paints = |row: usize, _| match row {
            0 => MASONRY,
            1..=5 => BANDS[row - 1].1,
            8 => LENS,
            _ => GOLD,
        };
        k.turn(&rows, 7, 0.0, paints);
        return;
    }
    let sides = k.pick(30, 12, 7);
    // Stepped octagonal plinth, then a rusticated drum.
    k.turn(
        &[
            (5.6, -2.5),
            (5.6, 0.35),
            (4.9, 0.35),
            (4.9, 0.8),
            (4.2, 0.8),
        ],
        8,
        0.5,
        |_, _| MASONRY,
    );
    k.lathe(
        &[
            (4.1, 0.8),
            (3.95, 1.5),
            (3.85, 2.2),
            (3.8, 2.9),
            (4.05, 2.95),
            (4.05, 3.2),
            (3.3, 3.2),
        ],
        k.pick(20, 12, 7),
        MASONRY.shade(1.14),
    );
    let courses = k.pick(25, 7, 3);
    let mut rows = vec![];
    for i in 0..=courses {
        let y = SHAFT[0] + (SHAFT[1] - SHAFT[0]) * i as f32 / courses as f32;
        rows.push((girth(y), y));
    }
    if k.lod == 1 {
        rows = std::iter::once(SHAFT[0])
            .chain(BANDS.map(|b| b.0))
            .map(|y| (girth(y), y))
            .collect();
    }
    let mids: Vec<Paint> = rows
        .windows(2)
        .map(|w| band((w[0].1 + w[1].1) * 0.5))
        .collect();
    k.turn(&rows, sides, 0.0, |row, side| {
        // Running bond: blocks two facets long, offset every course.
        let block = (side + row % 2) % sides / 2;
        let worn = 0.95 + 0.07 * unit((row * 97 + block) as u32);
        Paint {
            vary: 0.008,
            ..mids[row].shade(worn)
        }
    });
    for (y, _) in &BANDS[..4] {
        k.within(shift(0.0, *y, 0.0), |k| {
            k.hoop(
                girth(*y) + 0.02,
                0.07,
                0.09,
                [0.0, TAU],
                k.pick(30, 12, 7),
                GOLD,
            )
        });
    }
    // Windows climb with the inner stair.
    for (i, y) in [5.0, 7.2, 9.6, 12.2, 14.8].into_iter().enumerate() {
        let a = -0.9 + i as f32 * 0.85;
        let r = girth(y);
        k.within(stand(vec3(a.sin() * r, y, a.cos() * r), a), |k| {
            let arch = |w: f32, h: f32, z: f32| -> Vec<Vec3> {
                let mut v = vec![vec3(-w, -h, z), vec3(w, -h, z)];
                v.extend((0..=4).map(|j| {
                    let t = PI * j as f32 / 4.0;
                    vec3(t.cos() * w, h * 0.45 + t.sin() * w, z)
                }));
                v
            };
            if k.lod == 0 {
                k.poly(&arch(0.48, 0.82, 0.07), Vec3::Z, MASONRY.shade(1.2));
                k.block(vec3(0.0, -0.86, 0.08), vec3(0.58, 0.08, 0.18), MASONRY);
            }
            k.poly(&arch(0.32, 0.66, 0.11), Vec3::Z, WINDOW);
            if k.lod == 0 {
                k.block(vec3(0.0, 0.0, 0.14), vec3(0.025, 0.72, 0.02), DARK);
                k.block(vec3(0.0, 0.1, 0.14), vec3(0.32, 0.025, 0.02), DARK);
            }
        });
    }
    if k.lod == 0 {
        door(k);
    }
    gallery(k);
    lantern_room(k);
}

fn door(k: &mut Kit) {
    k.within(shift(0.0, 0.0, 3.9), |k| {
        for i in 0..3 {
            let t = i as f32;
            k.block(
                vec3(0.0, 0.1 + t * 0.27, 1.7 - t * 0.42),
                vec3(1.5 - t * 0.12, 0.14, 0.42),
                MASONRY.shade(1.1),
            );
        }
        k.block(vec3(0.0, 1.9, 0.0), vec3(1.0, 1.2, 0.34), PLASTER);
        k.poly(
            &[
                vec3(-0.62, 0.85, 0.36),
                vec3(0.62, 0.85, 0.36),
                vec3(0.62, 2.45, 0.36),
                vec3(0.0, 2.85, 0.36),
                vec3(-0.62, 2.45, 0.36),
            ],
            Vec3::Z,
            VERMILION,
        );
        k.block(vec3(0.0, 1.7, 0.37), vec3(0.03, 0.85, 0.03), GOLD);
        for s in [-1.0, 1.0] {
            k.rod(
                vec3(s * 0.92, 0.8, 0.6),
                vec3(s * 0.92, 2.95, 0.6),
                0.12,
                0.1,
                8,
                PLASTER,
            );
            super::village::lantern(k, vec3(s * 1.28, 2.3, 0.5), 0.2);
        }
        let (l, r, top) = (
            vec3(-1.25, 2.95, 0.8),
            vec3(1.25, 2.95, 0.8),
            vec3(0.0, 3.7, 0.8),
        );
        let back = Vec3::NEG_Z * 1.0;
        k.poly(&[l, r, top], Vec3::Z, INDIGO);
        k.poly(&[l, top, top + back, l + back], vec3(-0.5, 1.0, 0.0), GOLD);
        k.poly(&[r, top, top + back, r + back], vec3(0.5, 1.0, 0.0), GOLD);
    });
}

fn gallery(k: &mut Kit) {
    let sides = k.pick(30, 12, 7);
    k.lathe(
        &[
            (2.15, 16.8),
            (2.5, 16.9),
            (2.55, 17.15),
            (3.15, 17.5),
            (3.75, 17.62),
            (3.75, 17.86),
            (1.7, 17.86),
        ],
        sides,
        GOLD,
    );
    if k.lod == 0 {
        for i in 0..15 {
            let a = TAU * i as f32 / 15.0;
            k.within(stand(Vec3::ZERO, a), |k| {
                let line = [
                    vec3(0.0, 15.6, 2.25),
                    vec3(0.0, 16.5, 2.45),
                    vec3(0.0, 17.2, 2.95),
                    vec3(0.0, 17.62, 3.6),
                ];
                k.strap(&line, Vec3::X, 0.09, 0.1, GOLD.shade(0.85));
            });
        }
    }
    let posts = k.pick(30, 10, 0);
    for i in 0..posts {
        let a = TAU * i as f32 / posts as f32;
        let p = vec3(a.sin(), 0.0, a.cos()) * 3.6;
        let w = if i % 5 == 0 { 0.06 } else { 0.028 };
        k.rod(
            p + Vec3::Y * 17.86,
            p + Vec3::Y * 18.95,
            w,
            w,
            k.pick(4, 3, 3),
            GOLD,
        );
    }
    for y in [18.4, 18.95] {
        k.within(shift(0.0, y, 0.0), |k| {
            k.hoop(3.6, 0.045, 0.04, [0.0, TAU], k.pick(30, 10, 7), GOLD)
        });
    }
}

fn lantern_room(k: &mut Kit) {
    let sides = k.pick(24, 12, 7);
    k.lathe(
        &[
            (2.0, 17.86),
            (1.95, 18.6),
            (2.12, 18.66),
            (2.12, 18.86),
            (1.0, 18.86),
        ],
        sides,
        INDIGO,
    );
    // Open bays show the lens; only the mullions and friezes are solid.
    let panes = 12;
    let at = |i: f32, r: f32, y: f32| {
        let a = TAU * i / panes as f32;
        vec3(a.sin() * r, y, a.cos() * r)
    };
    let r = 1.88;
    for i in 0..panes {
        let i = i as f32;
        k.rod(
            at(i, r, 18.8),
            at(i, r, 22.0),
            0.06,
            0.06,
            k.pick(5, 3, 3),
            GOLD,
        );
        if k.lod == 0 {
            k.rod(at(i, r, 18.9), at(i + 1.0, r, 20.4), 0.025, 0.025, 3, GOLD);
            k.rod(at(i + 1.0, r, 18.9), at(i, r, 20.4), 0.025, 0.025, 3, GOLD);
            k.rod(at(i, r, 20.4), at(i + 1.0, r, 21.9), 0.025, 0.025, 3, GOLD);
            k.rod(at(i + 1.0, r, 20.4), at(i, r, 21.9), 0.025, 0.025, 3, GOLD);
            let glass = paint(GLASS, 178, 220, 214, 0.05).glow(0.6);
            for (lo, hi) in [(18.88, 19.06), (21.66, 21.95)] {
                k.poly(
                    &[
                        at(i, r, lo),
                        at(i + 1.0, r, lo),
                        at(i + 1.0, r, hi),
                        at(i, r, hi),
                    ],
                    at(i + 0.5, 1.0, 0.0),
                    glass,
                );
            }
        }
    }
    // Fresnel lens: stepped prisms either side of a bull's-eye belt.
    k.within(shift(0.0, FOCUS, 0.0), |k| {
        if k.lod == 1 {
            k.lathe(
                &[(0.45, -1.1), (0.95, -0.4), (0.95, 0.4), (0.45, 1.1)],
                8,
                LENS,
            );
            return;
        }
        let mut rows = vec![(0.0, -1.24), (0.42, -1.2)];
        for i in 0..9 {
            let y = -1.2 + i as f32 * 2.4 / 9.0;
            let mid = y + 1.2 / 9.0;
            let r = 0.5 + 0.5 * (1.0 - (mid / 1.3).powi(2)).sqrt();
            rows.extend([(r, y + 0.05), (r * 0.93, y + 0.24)]);
        }
        rows.push((0.0, 1.24));
        k.lathe(&rows, 16, LENS);
        for i in 0..4 {
            let a = PI * 0.5 * i as f32 + 0.4;
            let p = vec3(a.sin(), 0.0, a.cos()) * 1.12;
            k.rod(p - Vec3::Y * 1.5, p + Vec3::Y * 1.5, 0.035, 0.035, 4, GOLD);
        }
        k.lathe(
            &[(0.5, -1.62), (1.15, -1.5), (1.15, -1.38), (0.3, -1.3)],
            12,
            GOLD,
        );
    });
    let dome = [
        (2.1, 21.95),
        (2.62, 22.0),
        (2.62, 22.16),
        (2.3, 22.5),
        (1.72, 23.0),
        (1.05, 23.42),
        (0.48, 23.72),
        (0.34, 24.1),
        (0.5, 24.2),
        (0.0, 24.3),
    ];
    k.lathe(&dome, sides, paint(BRASS, 206, 142, 74, 0.04));
    if k.lod == 0 {
        for i in 0..12 {
            let a = TAU * i as f32 / 12.0;
            let line: Vec<_> = dome[2..7]
                .iter()
                .map(|(r, y)| (vec3(a.sin() * r, *y + 0.02, a.cos() * r), 0.05))
                .collect();
            k.tube(&line, 4, GOLD);
        }
    }
    k.orb(
        vec3(0.0, 24.5, 0.0),
        Vec3::splat(0.34),
        k.pick(12, 6, 4),
        k.pick(8, 4, 3),
        GOLD,
    );
    k.rod(
        vec3(0.0, 24.7, 0.0),
        vec3(0.0, 27.0, 0.0),
        0.06,
        0.02,
        5,
        GOLD,
    );
    // Weather vane: a little ship running before the wind.
    k.within(stand(vec3(0.0, 25.7, 0.0), 1.1), |k| {
        let p = GOLD;
        let flat = |pts: &[(f32, f32)]| -> Vec<Vec3> {
            pts.iter().map(|(z, y)| vec3(0.0, *y, *z)).collect()
        };
        k.poly(
            &flat(&[(-0.62, -0.02), (0.5, -0.02), (0.86, 0.26), (-0.8, 0.22)]),
            Vec3::X,
            p,
        );
        k.poly(
            &flat(&[(0.1, 0.3), (0.72, 0.34), (0.14, 1.1)]),
            Vec3::X,
            VERMILION,
        );
        k.poly(
            &flat(&[(-0.7, 0.3), (0.0, 0.3), (-0.02, 0.92)]),
            Vec3::X,
            VERMILION,
        );
        k.rod(
            vec3(0.0, -0.12, -1.0),
            vec3(0.0, -0.12, 1.0),
            0.02,
            0.02,
            3,
            p,
        );
    });
}

/// Keeper's kitchen garden wall, hung with nets in the island's dressing.
pub fn parapet(k: &mut Kit, r: f32, arc: [f32; 2]) {
    let segs = k.pick(14, 5, 2);
    k.within(shift(0.0, 0.35, 0.0), |k| {
        k.hoop(r, 0.22, 0.75, arc, segs, paint(STONE, 206, 196, 178, 0.1))
    });
    if k.lod == 0 {
        k.within(shift(0.0, 1.14, 0.0), |k| {
            k.hoop(r, 0.3, 0.07, arc, segs, MASONRY)
        });
    }
}
