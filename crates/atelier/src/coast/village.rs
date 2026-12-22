//! Torii, stairs, houses, piers and the small things people leave beside them.
//! Every builder stands at the local origin and faces local +Z.
use super::stock::{Fit, Piece};
use super::{
    grain::unit,
    kit::{Kit, Paint, hang, paint, shift, stand},
};
use crate::{BRASS, CLOTH, FLAG, IRON, LIGHT, PAINT, ROPE, STONE, WOOD};
use glam::{Vec3, vec3};
use std::f32::consts::{PI, TAU};

pub const VERMILION: Paint = paint(PAINT, 204, 62, 40, 0.06);
pub const INDIGO: Paint = paint(PAINT, 44, 66, 122, 0.06);
pub const PLASTER: Paint = paint(STONE, 232, 222, 202, 0.035);
pub const TIMBER: Paint = paint(WOOD, 98, 70, 54, 0.14);
pub const PLANK: Paint = paint(WOOD, 154, 120, 88, 0.2);
pub const MASONRY: Paint = paint(STONE, 148, 138, 128, 0.12);
pub const DARK: Paint = paint(PAINT, 46, 44, 54, 0.08);
pub const GOLD: Paint = paint(BRASS, 214, 164, 82, 0.05);
pub const GLOW: Paint = paint(LIGHT, 255, 184, 96, 0.04).glow(2.2);
pub const WINDOW: Paint = paint(LIGHT, 255, 190, 112, 0.1).glow(1.1);
pub const CORD: Paint = paint(ROPE, 186, 156, 108, 0.1);
pub const TILE_INDIGO: Paint = paint(STONE, 66, 84, 122, 0.12);
pub const TILE_TEAL: Paint = paint(STONE, 62, 106, 110, 0.12);
pub const TILE_RUST: Paint = paint(STONE, 168, 88, 62, 0.12);

pub fn torii(k: &mut Kit, h: f32) {
    let (w, r) = (h * 0.4, h * 0.042);
    let sides = k.pick(9, 6, 3);
    for s in [-1.0, 1.0] {
        let (foot, head) = (
            vec3(s * w * 1.08, -2.0, 0.0),
            vec3(s * w * 0.95, h * 0.87, 0.0),
        );
        k.rod(foot, head, r * 1.12, r * 0.9, sides, VERMILION);
        if k.lod < 2 {
            let at = |t: f32| foot.lerp(head, t);
            k.rod(at(0.0), at(0.2), r * 1.4, r * 1.32, sides, DARK);
        }
    }
    let (wide, rise) = (w * 1.62, h * 0.075);
    let segs = k.pick(8, 4, 2);
    let line = |y: f32, reach: f32| -> Vec<Vec3> {
        (0..=segs)
            .map(|i| {
                let t = i as f32 / segs as f32 * 2.0 - 1.0;
                vec3(t * reach, y + rise * t.abs().powf(2.4), 0.0)
            })
            .collect()
    };
    k.strap(
        &line(h * 0.89, wide * 0.95),
        Vec3::Z,
        r * 0.95,
        h * 0.034,
        VERMILION,
    );
    k.strap(&line(h * 0.942, wide), Vec3::Z, r * 1.6, h * 0.02, DARK);
    k.block(
        vec3(0.0, h * 0.68, 0.0),
        vec3(w * 1.24, h * 0.032, r * 0.6),
        VERMILION,
    );
    if k.lod < 2 {
        k.block(
            vec3(0.0, h * 0.785, 0.0),
            vec3(r * 0.95, h * 0.078, r * 0.7),
            DARK,
        );
        k.block(
            vec3(0.0, h * 0.785, 0.0),
            vec3(r * 0.6, h * 0.058, r * 0.85),
            GOLD,
        );
    }
    if k.lod == 0 {
        let rope: Vec<_> = (0..=8)
            .map(|i| {
                let t = i as f32 / 8.0;
                let fat = 0.35 + 0.65 * (t * PI).sin();
                (
                    hang(vec3(-w, h * 0.62, r), vec3(w, h * 0.62, r), h * 0.045, t),
                    r * 0.85 * fat,
                )
            })
            .collect();
        k.tube(&rope, 6, CORD);
        for i in 1..4 {
            let mut p = rope[i * 2].0;
            for j in 0..3 {
                let s = r * 0.8;
                let q = p + vec3(if j % 2 == 0 { s } else { -s }, -h * 0.045, 0.02);
                let x = Vec3::X * s * 0.8;
                k.poly(
                    &[p - x, p + x, q + x, q - x],
                    Vec3::Z,
                    paint(CLOTH, 244, 238, 224, 0.03),
                );
                p = q;
            }
        }
    }
}

/// A paper lantern, `at` being its centre.
pub fn lantern(k: &mut Kit, at: Vec3, r: f32) {
    if k.lod == 2 {
        return;
    }
    let sides = k.pick(6, 4, 3);
    k.within(shift(at.x, at.y, at.z), |k| {
        if k.lod == 1 {
            k.lathe(&[(r * 0.7, -r), (r * 0.7, r)], sides, GLOW);
            return;
        }
        k.lathe(
            &[
                (r * 0.62, -r * 1.2),
                (r, -r * 0.5),
                (r, r * 0.5),
                (r * 0.62, r * 1.2),
            ],
            sides,
            GLOW,
        );
        k.lathe(&[(0.0, -r * 1.35), (r * 0.64, -r * 1.2)], sides, DARK);
        k.lathe(&[(r * 0.74, r * 1.15), (0.0, r * 1.5)], sides, DARK);
    });
}

pub fn lamp_post(k: &mut Kit, h: f32) {
    if k.lod == 2 {
        return;
    }
    k.block(
        vec3(0.0, h * 0.5 - 0.5, 0.0),
        vec3(0.08, h * 0.5 + 0.5, 0.08),
        TIMBER,
    );
    if k.lod == 0 {
        k.beam(
            vec3(0.0, h * 0.9, -0.15),
            vec3(0.0, h * 0.97, 0.72),
            0.05,
            0.06,
            TIMBER,
        );
        k.poly(
            &[
                vec3(0.0, h * 0.66, 0.0),
                vec3(0.0, h * 0.93, 0.45),
                vec3(0.0, h * 0.9, 0.0),
            ],
            Vec3::X,
            TIMBER,
        );
    }
    lantern(k, vec3(0.0, h * 0.97 - 0.5, 0.6), 0.26);
}

pub fn stone_lantern(k: &mut Kit, h: f32) {
    if k.lod == 2 {
        return;
    }
    let s = k.pick(6, 4, 3);
    k.lathe(
        &[
            (h * 0.24, -0.5),
            (h * 0.24, h * 0.1),
            (h * 0.1, h * 0.14),
            (h * 0.085, h * 0.5),
            (h * 0.22, h * 0.56),
            (h * 0.2, h * 0.62),
        ],
        s,
        MASONRY,
    );
    k.lathe(&[(h * 0.13, h * 0.6), (h * 0.13, h * 0.78)], s, GLOW);
    k.lathe(
        &[
            (h * 0.33, h * 0.76),
            (h * 0.3, h * 0.82),
            (h * 0.06, h * 0.94),
            (0.0, h * 1.02),
        ],
        s,
        MASONRY,
    );
}

/// Stone stair between two points with low walls and lamps.
pub fn stairs(k: &mut Kit, a: Vec3, b: Vec3, half: f32, lamps: bool) {
    let (run, rise) = ((b - a).with_y(0.0), b.y - a.y);
    let (dir, length) = (run.normalize(), run.length());
    let side = dir.cross(Vec3::Y);
    if k.lod == 2 {
        let (s, up) = (side * half, Vec3::Y * 0.2);
        k.poly(
            &[a - s + up, a + s + up, b + s + up, b - s + up],
            Vec3::Y,
            MASONRY,
        );
        return;
    }
    let n = (rise.abs() / k.pick(0.34, 1.1, 2.0)).ceil().max(1.0) as usize;
    let tread = length / n as f32;
    for i in 0..n {
        let t = (i as f32 + 0.5) / n as f32;
        let top = a + run * t + Vec3::Y * (rise * (i as f32 + 1.0) / n as f32 + 0.04);
        let (s, d, deep) = (
            side * half,
            dir * tread * 0.53,
            Vec3::Y * (rise.abs() / n as f32 + 0.25),
        );
        k.poly(
            &[top - s - d, top + s - d, top + s + d, top - s + d],
            Vec3::Y,
            MASONRY,
        );
        let f = -dir * rise.signum();
        let e = f * tread * 0.53;
        k.poly(
            &[
                top - s + e,
                top + s + e,
                top + s + e - deep,
                top - s + e - deep,
            ],
            f,
            MASONRY.shade(0.82),
        );
    }
    for s in [-1.0, 1.0] {
        let off = side * (half + 0.22) * s + Vec3::Y * 0.05;
        k.strap(&[a + off, b + off], side, 0.22, 0.42, MASONRY);
        if k.lod == 0 {
            for p in [a, b] {
                k.block(p + off + Vec3::Y * 0.2, vec3(0.34, 0.85, 0.34), MASONRY);
            }
        }
    }
    if lamps {
        let count = (length / 6.5).ceil() as usize;
        for i in 0..=count {
            let s = if i % 2 == 0 { 1.0 } else { -1.0 };
            let p = a.lerp(b, i as f32 / count as f32) + side * s * (half + 0.75);
            k.within(stand(p, (-side.x * s).atan2(-side.z * s)), |k| {
                lamp_post(k, 2.7)
            });
        }
    }
}

/// Four-sided sweeping roof with lifted corners. `w`,`d` are wall half sizes.
#[allow(clippy::too_many_arguments)]
pub fn hip_roof(k: &mut Kit, w: f32, d: f32, y: f32, rise: f32, over: f32, top: f32, tile: Paint) {
    let rows = k.pick(3, 2, 1);
    let cols = k.pick(6, 2, 1);
    let point = |side: usize, row: usize, col: usize| {
        let t = row as f32 / rows as f32;
        let s = col as f32 / cols as f32 * 2.0 - 1.0;
        let (hw, hd) = (
            (w + over) * (top + (1.0 - top) * t),
            (d + over) * (top + (1.0 - top) * t),
        );
        let lift = rise * 0.2 * s.abs().powi(3) * t * t;
        let h = y + rise * (1.0 - t).powf(1.5) + lift;
        let (a, b) = if side.is_multiple_of(2) {
            (hw, hd)
        } else {
            (hd, hw)
        };
        let (sn, cs) = (side as f32 * PI * 0.5).sin_cos();
        let (x, z) = (a * s, b);
        vec3(x * cs + z * sn, h, z * cs - x * sn)
    };
    for side in 0..4 {
        let out = (point(side, rows, 0) + point(side, rows, cols))
            .with_y(0.0)
            .normalize();
        for row in 0..rows {
            for col in 0..cols {
                let q = [
                    point(side, row, col),
                    point(side, row, col + 1),
                    point(side, row + 1, col + 1),
                    point(side, row + 1, col),
                ];
                let p = if col % 2 == 0 { tile } else { tile.shade(0.84) };
                k.poly(&q, Vec3::Y + out * 0.3, p);
            }
        }
        if k.lod == 2 {
            continue;
        }
        for col in 0..cols {
            let (a, b) = (point(side, rows, col), point(side, rows, col + 1));
            let drop = Vec3::Y * 0.16;
            k.poly(&[a, b, b - drop, a - drop], out, GOLD.shade(0.8));
            let inner = |p: Vec3| (p * vec3(0.72, 0.0, 0.72)).with_y(y + 0.02);
            k.poly(&[a - drop, b - drop, inner(b), inner(a)], -Vec3::Y, TIMBER);
        }
        if k.lod == 0 {
            let ridge: Vec<_> = (0..=rows)
                .map(|r| (point(side, r, cols) + Vec3::Y * 0.06, 0.11))
                .collect();
            k.tube(&ridge, 4, tile.shade(0.72));
        }
    }
}

/// Ridge roof along local X with a concave sweep and raked gables.
#[allow(clippy::too_many_arguments)]
pub fn gable_roof(
    k: &mut Kit,
    w: f32,
    d: f32,
    y: f32,
    rise: f32,
    over: f32,
    tile: Paint,
    wall: Paint,
) {
    let rows = k.pick(4, 2, 1);
    let cols = k.pick(10, 2, 1);
    let long = w + over * 0.8;
    let point = |s: f32, row: usize, col: usize| {
        let t = row as f32 / rows as f32;
        let x = col as f32 / cols as f32 * 2.0 - 1.0;
        let h = y - over * 0.22
            + (rise + over * 0.22) * (1.0 - t).powf(1.3)
            + rise * 0.1 * x.abs().powi(3);
        vec3(x * long, h, s * t * (d + over))
    };
    for s in [-1.0, 1.0] {
        for col in 0..cols {
            for row in 0..rows {
                let q = [
                    point(s, row, col),
                    point(s, row, col + 1),
                    point(s, row + 1, col + 1),
                    point(s, row + 1, col),
                ];
                let p = if col % 2 == 0 { tile } else { tile.shade(0.86) };
                k.poly(&q, vec3(0.0, 1.0, s), p);
            }
            if k.lod < 2 {
                let (a, b, e) = (point(s, rows, col), point(s, rows, col + 1), Vec3::Y * 0.14);
                k.poly(&[a, b, b - e, a - e], Vec3::Z * s, tile.shade(0.6));
            }
        }
        if k.lod < 2 {
            for (col, out) in [(0, -1.0), (cols, 1.0)] {
                for row in 0..rows {
                    let (a, b, e) = (point(s, row, col), point(s, row + 1, col), Vec3::Y * 0.24);
                    k.poly(&[a, b, b - e, a - e], Vec3::X * out, TIMBER);
                }
            }
        }
        let peak = vec3(s * w, y + rise * 0.94, 0.0);
        k.poly(
            &[vec3(s * w, y, -d), vec3(s * w, y, d), peak],
            Vec3::X * s,
            wall,
        );
    }
    if k.lod == 0 {
        let ridge: Vec<_> = (0..=6)
            .map(|i| point(1.0, 0, 0).lerp(point(1.0, 0, cols), i as f32 / 6.0))
            .collect();
        let ridge: Vec<_> = ridge
            .iter()
            .enumerate()
            .map(|(i, p)| {
                *p + Vec3::Y * (0.1 - rise * 0.1 * (1.0 - (i as f32 / 3.0 - 1.0).abs().powi(3)))
            })
            .collect();
        k.strap(&ridge, Vec3::Z, 0.16, 0.17, tile.shade(0.7));
        for s in [-1.0, 1.0] {
            let p = vec3(s * long, y + rise * 1.1, 0.0);
            k.beam(p, p + vec3(s * 0.22, 0.55, 0.0), 0.1, 0.12, GOLD);
        }
    }
}

#[derive(Clone, Copy)]
pub struct House {
    pub w: f32,
    pub d: f32,
    pub storeys: usize,
    pub tile: Paint,
    pub wall: Paint,
    pub chimney: bool,
}

pub fn house(k: &mut Kit, o: House, seed: u32) {
    const STOREY: f32 = 2.7;
    let (w, d, h) = (o.w, o.d, STOREY * o.storeys as f32 + 0.25);
    if k.lod == 2 {
        k.block(
            vec3(0.0, h * 0.5 - 1.3, 0.0),
            vec3(w, h * 0.5 + 1.3, d),
            o.wall,
        );
        gable_roof(k, w, d, h, d * 0.85, 0.8, o.tile, o.wall);
        return;
    }
    k.block(vec3(0.0, -0.9, 0.0), vec3(w + 0.22, 1.2, d + 0.22), MASONRY);
    k.block(vec3(0.0, h * 0.5, 0.0), vec3(w, h * 0.5, d), o.wall);
    gable_roof(k, w, d, h, d * 0.85, 0.85, o.tile, o.wall);
    let bays = (w * 2.0 / 1.75).round().max(2.0) as usize;
    let bay = 2.0 * w / bays as f32;
    if k.lod == 0 {
        for i in 0..=bays {
            for s in [-1.0, 1.0] {
                let x = -w + bay * i as f32;
                k.batten(
                    vec3(x, h * 0.5, s * d),
                    vec3(0.085, h * 0.5, 0.07),
                    Vec3::Z * s,
                    TIMBER,
                );
            }
        }
        for floor in 0..=o.storeys {
            let y = 0.3 + (h - 0.4) * floor as f32 / o.storeys as f32;
            for s in [-1.0, 1.0] {
                k.batten(
                    vec3(0.0, y, s * (d + 0.02)),
                    vec3(w + 0.1, 0.085, 0.07),
                    Vec3::Z * s,
                    TIMBER,
                );
                k.batten(
                    vec3(s * (w + 0.02), y, 0.0),
                    vec3(0.07, 0.085, d + 0.1),
                    Vec3::X * s,
                    TIMBER,
                );
            }
        }
    }
    for floor in 0..o.storeys {
        let y = 0.3 + STOREY * floor as f32;
        for i in 0..bays {
            let x = -w + bay * (i as f32 + 0.5);
            for s in [1.0, -1.0] {
                let z = s * (d + 0.04);
                let door = s > 0.0 && floor == 0 && i == (seed as usize) % bays;
                let dark =
                    unit(seed ^ (i + floor * 9) as u32 ^ if s > 0.0 { 0 } else { 64 }) > 0.72;
                let (lo, hi) = if door { (0.05, 2.1) } else { (0.85, 2.0) };
                let hw = bay * if door { 0.36 } else { 0.31 };
                let pane = if door || dark {
                    paint(WOOD, 70, 50, 46, 0.1)
                } else {
                    WINDOW
                };
                let quad = |x0: f32, x1: f32, y0: f32, y1: f32, z: f32| {
                    [
                        vec3(x0, y0, z),
                        vec3(x1, y0, z),
                        vec3(x1, y1, z),
                        vec3(x0, y1, z),
                    ]
                };
                k.poly(&quad(x - hw, x + hw, y + lo, y + hi, z), Vec3::Z * s, pane);
                if k.lod > 0 {
                    continue;
                }
                let bar = z + s * 0.03;
                for j in -1..=1 {
                    let bx = x + hw * 0.5 * j as f32;
                    k.poly(
                        &quad(bx - 0.025, bx + 0.025, y + lo, y + hi, bar),
                        Vec3::Z * s,
                        TIMBER,
                    );
                }
                let mid = y + (lo + hi) * 0.5;
                k.poly(
                    &quad(x - hw, x + hw, mid - 0.025, mid + 0.025, bar),
                    Vec3::Z * s,
                    TIMBER,
                );
                if door {
                    // Indigo noren over the threshold.
                    for j in 0..3 {
                        let x0 = x - hw + hw * 0.667 * j as f32;
                        k.poly(
                            &quad(x0 + 0.02, x0 + hw * 0.64, y + 1.35, y + 2.15, bar + 0.12),
                            Vec3::Z,
                            paint(CLOTH, 52, 74, 128, 0.08),
                        );
                    }
                    lantern(k, vec3(x + hw + 0.28, y + 1.75, d + 0.42), 0.24);
                } else {
                    k.batten(
                        vec3(x, y + lo - 0.06, z),
                        vec3(hw + 0.08, 0.05, 0.1),
                        Vec3::Z * s,
                        TIMBER,
                    );
                }
            }
        }
    }
    if o.chimney {
        k.block(
            vec3(w * 0.55, h + d * 0.75, -d * 0.4),
            vec3(0.34, d * 0.6, 0.34),
            TILE_RUST.shade(0.9),
        );
        k.block(
            vec3(w * 0.55, h + d * 1.36, -d * 0.4),
            vec3(0.42, 0.1, 0.42),
            MASONRY,
        );
    }
}

pub fn pagoda(k: &mut Kit, tiers: usize, base: f32) {
    let mut y = 0.0;
    let deep = k.pick(1.3, 1.8, 3.5);
    k.block(
        vec3(0.0, 0.5 - deep, 0.0),
        vec3(base * 1.35, deep, base * 1.35),
        MASONRY,
    );
    let rise = base * 0.62;
    for i in 0..tiers {
        let w = base * (1.0 - 0.55 * i as f32 / tiers as f32);
        let h = base * if i == 0 { 1.1 } else { 0.78 };
        let lit = w * 0.56;
        // From afar the lit storeys are all that reads.
        let body = if k.lod == 2 {
            WINDOW.glow(0.6)
        } else {
            PLASTER
        };
        k.block(
            vec3(0.0, y + h * 0.5, 0.0),
            vec3(w * 0.84, h * 0.5 + 0.3, w * 0.84),
            body,
        );
        if k.lod < 2 {
            for side in 0..4 {
                k.within(stand(vec3(0.0, y, 0.0), side as f32 * PI * 0.5), |k| {
                    let z = w * 0.85;
                    k.poly(
                        &[
                            vec3(-lit, 0.5, z),
                            vec3(lit, 0.5, z),
                            vec3(lit, h * 0.86, z),
                            vec3(-lit, h * 0.86, z),
                        ],
                        Vec3::Z,
                        WINDOW,
                    );
                    if k.lod == 0 {
                        for j in -2..=2 {
                            let x = j as f32 * w * 0.41;
                            k.batten(
                                vec3(x, h * 0.5, z),
                                vec3(0.075, h * 0.5, 0.075),
                                Vec3::Z,
                                VERMILION,
                            );
                        }
                        let o = w * 1.06;
                        k.batten(vec3(0.0, 0.5, o), vec3(o, 0.05, 0.05), Vec3::Z, VERMILION);
                        k.batten(vec3(0.0, 0.2, o), vec3(o, 0.05, 0.05), Vec3::Z, VERMILION);
                        k.batten(
                            vec3(0.0, h * 0.94, z),
                            vec3(w * 0.95, 0.09, 0.11),
                            Vec3::Z,
                            VERMILION,
                        );
                        lantern(k, vec3(w * 1.2, h * 0.85, w * 1.2), 0.2);
                    }
                });
            }
        }
        let top = if i + 1 == tiers { 0.02 } else { 0.42 };
        hip_roof(
            k,
            w,
            w,
            y + h,
            rise * (1.0 - 0.3 * i as f32 / tiers as f32),
            base * 0.52,
            top,
            TILE_INDIGO,
        );
        y += h + rise * 0.62;
    }
    k.rod(
        vec3(0.0, y, 0.0),
        vec3(0.0, y + base * 1.9, 0.0),
        0.12,
        0.03,
        k.pick(6, 4, 3),
        GOLD,
    );
    if k.lod == 0 {
        for i in 0..6 {
            k.within(shift(0.0, y + base * (0.5 + 0.2 * i as f32), 0.0), |k| {
                k.hoop(
                    base * (0.2 - 0.018 * i as f32),
                    0.04,
                    0.04,
                    [0.0, TAU],
                    10,
                    GOLD,
                )
            });
        }
    }
}

/// Open pavilion used on capes and in small shrines.
pub fn pavilion(k: &mut Kit, w: f32, h: f32, tile: Paint) {
    if k.lod == 2 {
        return;
    }
    k.block(
        vec3(0.0, -0.5, 0.0),
        vec3(w * 1.25, 0.75, w * 1.25),
        MASONRY,
    );
    for x in [-1.0, 1.0] {
        for z in [-1.0, 1.0] {
            k.rod(
                vec3(x * w, 0.2, z * w),
                vec3(x * w, h, z * w),
                0.17,
                0.15,
                k.pick(8, 4, 3),
                VERMILION,
            );
        }
    }
    if k.lod < 2 {
        for side in 0..4 {
            k.within(stand(Vec3::ZERO, side as f32 * PI * 0.5), |k| {
                k.block(vec3(0.0, h - 0.22, w), vec3(w * 1.2, 0.14, 0.1), VERMILION)
            });
        }
        k.block(vec3(0.0, 0.75, 0.0), vec3(w * 0.32, 0.6, w * 0.32), PLASTER);
        lantern(k, vec3(0.0, h - 0.75, 0.0), 0.42);
    }
    hip_roof(k, w, w, h, w * 0.85, w * 0.62, 0.02, tile);
    if k.lod == 0 {
        k.orb(
            vec3(0.0, h + w * 0.95, 0.0),
            vec3(0.2, 0.3, 0.2),
            8,
            5,
            GOLD,
        );
    }
}

/// Plank jetty with piles, bollards and a lamp at the end.
pub fn pier(k: &mut Kit, a: Vec3, b: Vec3, half: f32) {
    let dir = (b - a).normalize();
    let side = dir.cross(Vec3::Y).normalize();
    let length = a.distance(b);
    if k.lod == 2 {
        k.strap(&[a, b], side, half, 0.14, PLANK);
        return;
    }
    if k.lod == 1 {
        k.strap(&[a, b], side, half, 0.12, PLANK);
    } else {
        let n = (length / 0.36) as usize;
        for i in 0..n {
            let wear = unit(i as u32 ^ 0x77) - 0.5;
            let p =
                a.lerp(b, (i as f32 + 0.5) / n as f32) + side * wear * 0.16 + Vec3::Y * wear * 0.03;
            k.slab(p, side * half, Vec3::Y * 0.05, dir * 0.155, PLANK);
        }
        for s in [-0.7, 0.7] {
            let o = side * half * s - Vec3::Y * 0.17;
            k.beam(a + o, b + o, 0.1, 0.12, TIMBER);
        }
    }
    let piles = (length / k.pick(2.4, 4.5, 9.0)).ceil() as usize;
    for i in 0..=piles {
        for s in [-1.0, 1.0] {
            let p = a.lerp(b, i as f32 / piles as f32) + side * s * half * 0.96;
            let tall = if (i + (s > 0.0) as usize).is_multiple_of(2) {
                0.75
            } else {
                0.2
            };
            let pile = paint(WOOD, 92, 80, 66, 0.12);
            k.rod(
                p.with_y(-4.2),
                p + Vec3::Y * tall,
                0.17,
                0.15,
                k.pick(7, 4, 3),
                pile,
            );
            if k.lod == 0 && tall > 0.5 {
                k.rod(p + Vec3::Y * 0.28, p + Vec3::Y * 0.52, 0.2, 0.2, 7, CORD);
            }
        }
    }
    let turn = side.x.atan2(side.z);
    k.within(stand(b - dir * 0.4 - side * half * 0.8, turn), |k| {
        lamp_post(k, 3.0)
    });
}

/// Open boat moored on local Z.
pub fn skiff(k: &mut Kit, length: f32, hull: Paint) {
    if k.place(Piece::Skiff, k.seed(), Fit::Length(length), false, None) {
        return;
    }
    if k.lod == 2 {
        return;
    }
    let n = k.pick(8, 4, 2);
    let rib = |i: usize| {
        let t = i as f32 / n as f32 * 2.0 - 1.0;
        let w = length * 0.19 * (1.0 - t.abs().powf(2.6)).max(0.02);
        let z = t * length * 0.5;
        let sheer = 0.42 + 0.34 * t * t;
        [
            vec3(-w, sheer, z),
            vec3(-w * 0.72, -0.02, z),
            vec3(0.0, -0.26 + 0.3 * t.powi(4), z),
            vec3(w * 0.72, -0.02, z),
            vec3(w, sheer, z),
        ]
    };
    for i in 0..n {
        let (a, b) = (rib(i), rib(i + 1));
        for j in 0..4 {
            let m = (a[j] + a[j + 1] + b[j] + b[j + 1]) * 0.25;
            let p = if j == 0 || j == 3 { hull } else { PLANK };
            k.poly(
                &[a[j], a[j + 1], b[j + 1], b[j]],
                (m - Vec3::Y * 0.3).with_z(0.0),
                p,
            );
        }
        if k.lod == 0 {
            for j in [0, 4] {
                k.beam(a[j], b[j], 0.04, 0.04, PLANK.shade(1.2));
            }
        }
    }
    for z in [-0.2, 0.12] {
        k.block(
            vec3(0.0, 0.26, z * length),
            vec3(length * 0.15, 0.03, 0.13),
            PLANK,
        );
    }
    if k.lod == 0 {
        for s in [-1.0, 1.0] {
            k.rod(
                vec3(s * 0.2, 0.34, -length * 0.3),
                vec3(s * 0.55, 0.46, length * 0.34),
                0.03,
                0.03,
                4,
                PLANK,
            );
        }
    }
}

pub fn barrel(k: &mut Kit, r: f32) {
    if k.place(Piece::Barrel, k.seed(), Fit::Reach(r), true, None) {
        return;
    }
    if k.lod == 0 {
        k.lathe(
            &[
                (r * 0.82, 0.0),
                (r, r * 0.7),
                (r, r * 1.5),
                (r * 0.82, r * 2.2),
                (0.0, r * 2.2),
            ],
            9,
            PLANK,
        );
        for y in [0.5, 1.7] {
            k.within(shift(0.0, r * y, 0.0), |k| {
                k.hoop(
                    r * 0.97,
                    0.035,
                    0.04,
                    [0.0, TAU],
                    9,
                    paint(IRON, 84, 82, 88, 0.05),
                )
            });
        }
    } else if k.lod == 1 {
        k.lathe(&[(r, 0.0), (r, r * 2.2), (0.0, r * 2.2)], 5, PLANK);
    }
}

pub fn crate_box(k: &mut Kit, s: f32) {
    if k.place(Piece::Crate, k.seed(), Fit::Reach(s), true, None) {
        return;
    }
    if k.lod == 2 {
        return;
    }
    k.block(Vec3::Y * s, Vec3::splat(s), PLANK);
    if k.lod == 0 {
        for side in 0..4 {
            k.within(stand(Vec3::Y * s, side as f32 * PI * 0.5), |k| {
                let z = s + 0.02;
                for e in [-1.0, 1.0] {
                    k.block(vec3(0.0, e * s * 0.85, z), vec3(s, s * 0.12, 0.03), TIMBER);
                }
                k.beam(
                    vec3(-s * 0.8, -s * 0.75, z),
                    vec3(s * 0.8, s * 0.75, z),
                    0.03,
                    s * 0.1,
                    TIMBER,
                );
            });
        }
    }
}

/// Dockside derrick with a lantern-hung load.
pub fn crane(k: &mut Kit, h: f32) {
    if k.place(Piece::Crane, k.seed(), Fit::Height(h), false, None) {
        return;
    }
    let tip = vec3(0.0, h, h * 0.62);
    let sides = k.pick(6, 4, 3);
    k.rod(
        vec3(0.0, -0.6, 0.0),
        vec3(0.0, h * 0.95, 0.0),
        0.22,
        0.15,
        sides,
        TIMBER,
    );
    k.rod(vec3(0.0, h * 0.28, 0.1), tip, 0.15, 0.09, sides, TIMBER);
    if k.lod == 2 {
        return;
    }
    k.rod(vec3(0.0, h * 0.93, 0.0), tip, 0.035, 0.035, 3, CORD);
    let low = tip.with_y(h * 0.36);
    k.rod(low + Vec3::Y * 0.7, tip, 0.03, 0.03, 3, CORD);
    k.within(shift(low.x, low.y, low.z), |k| crate_box(k, 0.42));
    if k.lod == 0 {
        k.within(shift(0.0, 0.0, 0.0), |k| {
            k.lathe(&[(0.75, -0.5), (0.75, 0.28), (0.0, 0.28)], 8, MASONRY)
        });
        k.rod(
            vec3(-0.32, h * 0.3, -0.12),
            vec3(0.32, h * 0.3, -0.12),
            0.17,
            0.17,
            7,
            GOLD,
        );
    }
}

/// Plank footbridge strung between two anchor points.
pub fn rope_bridge(k: &mut Kit, a: Vec3, b: Vec3, sag: f32, half: f32) {
    let side = (b - a).cross(Vec3::Y).normalize();
    let length = a.distance(b);
    if k.lod == 2 {
        let line: Vec<_> = (0..=3).map(|i| hang(a, b, sag, i as f32 / 3.0)).collect();
        k.strap(&line, side, half, 0.12, PLANK);
        return;
    }
    let n = (length / k.pick(0.55, 4.0, 9.0)).max(3.0) as usize;
    if k.lod == 0 {
        for i in 0..n {
            let (p, q) = (
                hang(a, b, sag, i as f32 / n as f32),
                hang(a, b, sag, (i as f32 + 0.8) / n as f32),
            );
            let wear = side * (unit(i as u32 ^ 0x91) - 0.5) * 0.2;
            k.slab(
                (p + q) * 0.5 + wear,
                side * half,
                Vec3::Y * 0.04,
                (q - p) * 0.5,
                PLANK,
            );
        }
    } else {
        let line: Vec<_> = (0..=n)
            .map(|i| hang(a, b, sag, i as f32 / n as f32))
            .collect();
        k.strap(&line, side, half, 0.08, PLANK);
    }
    let up = Vec3::Y * 1.15;
    for s in [-1.0, 1.0] {
        let o = side * half * s;
        k.cord(
            a + o + up,
            b + o + up,
            sag * 0.94,
            0.055,
            k.pick(12, 4, 2),
            CORD,
        );
        if k.lod == 0 {
            for i in 1..(length / 2.4) as usize {
                let t = i as f32 / (length / 2.4).floor();
                let p = hang(a, b, sag, t) + o;
                k.rod(p, p + up, 0.025, 0.025, 3, CORD);
                if i % 3 == 1 {
                    lantern(k, p - Vec3::Y * 0.55, 0.24);
                }
            }
        }
        for p in [a, b] {
            k.rod(
                p + o - Vec3::Y * 1.4,
                p + o + up * 1.15,
                0.16,
                0.12,
                k.pick(6, 4, 3),
                TIMBER,
            );
        }
    }
}

/// A standard on a tall pole, flying toward `wind` in the local frame.
pub fn banner(k: &mut Kit, h: f32, wind: Vec3, cloth: Paint) {
    k.rod(
        Vec3::NEG_Y * 0.8,
        Vec3::Y * h,
        0.11,
        0.05,
        k.pick(6, 4, 3),
        TIMBER,
    );
    if k.lod == 2 {
        return;
    }
    let (cols, rows) = (k.pick(8, 3, 1), k.pick(3, 1, 1));
    let (long, tall) = (h * 0.36, h * 0.17);
    let n = wind.cross(Vec3::Y).normalize();
    let mut grid = vec![];
    for r in 0..=rows {
        for c in 0..=cols {
            let (u, v) = (c as f32 / cols as f32, r as f32 / rows as f32);
            let p = Vec3::Y * (h * 0.97 - tall * v * (1.0 - 0.25 * u)) + wind * long * u;
            let stripe = if (r * 2) / rows.max(2) == 1 {
                cloth.rgb * 1.5
            } else {
                cloth.rgb
            };
            grid.push(k.put(p, n, stripe, FLAG, [u, v], 0.0));
        }
    }
    for r in 0..rows {
        for c in 0..cols {
            let i = r * (cols + 1) + c;
            k.mesh
                .quad(grid[i], grid[i + cols + 1], grid[i + cols + 2], grid[i + 1]);
        }
    }
    k.orb(Vec3::Y * h, Vec3::splat(0.14), 6, 4, GOLD);
}

/// Stone or bone ring standing upright in the local XY plane.
pub fn ring_gate(k: &mut Kit, r: f32, w: f32, arc: [f32; 2], stone: Paint) {
    let turn = glam::Affine3A::from_rotation_x(PI * 0.5);
    k.within(shift(0.0, r, 0.0) * turn, |k| {
        let segs = k.pick(26, 12, 8);
        k.hoop(r, w, w * 1.1, arc, segs, stone);
        if k.lod == 0 {
            for i in 0..12 {
                let a = arc[0] + (arc[1] - arc[0]) * (i as f32 + 0.5) / 12.0;
                let p = vec3(a.sin(), 0.0, a.cos()) * r;
                k.within(stand(p, a), |k| {
                    k.block(Vec3::ZERO, vec3(w * 0.3, w * 1.25, w * 1.12), GOLD)
                });
            }
        }
    });
}
