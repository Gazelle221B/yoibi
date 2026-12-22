//! Wind-shaped planting. LEAF vertices carry sway in uv.y: 0 rooted, 1 at the tips.
use super::{
    grain::{Dice, ramp, rgb},
    kit::{Kit, Paint, paint, shift},
    stock::{Fit, Piece},
};
use crate::{LEAF, ROPE, WOOD};
use glam::{Vec3, vec3};
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Pine,
    Palm,
    Broad,
    Maple,
    Canopy,
    Bush,
    Grass,
}

#[derive(Clone, Copy)]
pub struct Sprout {
    pub at: Vec3,
    pub kind: Kind,
    pub size: f32,
    pub seed: u32,
}

fn blade(k: &mut Kit, root: [Vec3; 2], tip: Vec3, n: Vec3, c: [Vec3; 2], sway: [f32; 2]) {
    let a = k.put(root[0], n, c[0], LEAF, [0.0, sway[0]], 0.0);
    let b = k.put(root[1], n, c[0], LEAF, [1.0, sway[0]], 0.0);
    let t = k.put(tip, n, c[1], LEAF, [0.5, sway[1]], 0.0);
    k.mesh.tri(a, b, t);
}

/// One mass of foliage: a ragged dome, then loose strokes breaking its outline.
/// `c` runs from shaded underside to sunlit crown.
#[allow(clippy::too_many_arguments)]
pub fn clump(
    k: &mut Kit,
    at: Vec3,
    r: Vec3,
    sides: usize,
    strokes: usize,
    needles: bool,
    c: [Vec3; 2],
    seed: u32,
    sway: f32,
) {
    let mut d = Dice::new(seed);
    let turn = d.span(0.0, TAU);
    let shell = |v: Vec3| (v / (r * r) + Vec3::Y * 0.25 / r.y).normalize_or(Vec3::Y);
    let rows: &[(f32, f32, f32)] = if k.lod == 0 {
        &[(0.6, 0.78, 0.8), (1.0, 0.12, 0.34)]
    } else {
        &[(0.95, 0.16, 0.45)]
    };
    let crown = vec3(
        d.span(-0.15, 0.15) * r.x,
        r.y * d.span(0.92, 1.12),
        d.span(-0.15, 0.15) * r.z,
    );
    let top = k.put(
        at + crown,
        Vec3::Y,
        c[1] * d.span(0.95, 1.08),
        LEAF,
        [0.5, sway],
        0.0,
    );
    let mut prev: Vec<u32> = vec![];
    for (row, (out, up, light)) in rows.iter().enumerate() {
        let ring: Vec<u32> = (0..sides)
            .map(|i| {
                let a =
                    turn + TAU * (i as f32 + 0.5 * row as f32 + d.span(-0.22, 0.22)) / sides as f32;
                let o = out * d.span(0.78, 1.18);
                let v = vec3(a.sin() * o, up + d.span(-0.16, 0.16), a.cos() * o) * r;
                let shade = c[0].lerp(c[1], light + d.span(-0.16, 0.16));
                k.put(at + v, shell(v), shade, LEAF, [0.5, sway], 0.0)
            })
            .collect();
        for i in 0..sides {
            let j = (i + 1) % sides;
            if row == 0 {
                k.mesh.tri(top, ring[i], ring[j]);
            } else {
                k.mesh.tri(prev[i], ring[i], prev[j]);
                k.mesh.tri(prev[j], ring[i], ring[j]);
            }
        }
        prev = ring;
    }
    if k.lod < 2 {
        let belly = k.put(
            at - Vec3::Y * r.y * 0.3,
            -Vec3::Y,
            c[0] * 0.72,
            LEAF,
            [0.5, sway],
            0.0,
        );
        for i in 0..sides {
            k.mesh.tri(belly, prev[(i + 1) % sides], prev[i]);
        }
    }
    let wide = r.x.max(r.z);
    for i in 0..strokes {
        let a = turn + TAU * (i as f32 + d.unit()) * 0.618;
        let light = |l: f32| c[0].lerp(c[1], l.clamp(0.0, 1.1)) * 1.04;
        if needles {
            // Candles stand along the rim and crown of each tier.
            let out = vec3(a.sin(), 0.0, a.cos());
            let reach = d.span(0.35, 1.0).sqrt();
            let root = at
                + vec3(
                    out.x * reach,
                    0.75 * (1.0 - reach * reach) + 0.1,
                    out.z * reach,
                ) * r;
            let long = wide * d.span(0.2, 0.36);
            let tip = root + (out * d.span(0.35, 1.0) + Vec3::Y * d.span(0.35, 0.8)) * long;
            let w = vec3(out.z, 0.0, -out.x) * long * 0.16;
            let l = d.span(0.4, 0.95);
            blade(
                k,
                [root - w, root + w],
                tip,
                shell(root - at),
                [light(l * 0.8), light(l + 0.15)],
                [sway, (sway + 0.3).min(1.0)],
            );
        } else {
            // Overlapping sprays, each a folded leaf lying along the dome.
            let lift = d.span(0.0, 1.35);
            let n = vec3(a.sin() * lift.cos(), lift.sin(), a.cos() * lift.cos());
            let (u, v) = n.any_orthonormal_pair();
            let b = d.span(0.0, TAU);
            let along = (u * b.cos() + v * b.sin() + n * 0.55).normalize();
            let side = along.cross(n).normalize();
            let long = wide * d.span(0.24, 0.4);
            let root = at + n * r * 0.9;
            let mid = root + along * long * 0.5 + n * long * 0.08;
            let tip = root + along * long - Vec3::Y * long * 0.16;
            let l = 0.3 + 0.5 * lift + d.span(-0.15, 0.15);
            for s in [-1.0, 1.0] {
                let hem = mid + side * s * long * 0.3 - n * long * 0.06;
                let m = (shell(n * r) + side * s * 0.35).normalize();
                let v = [(root, 0.8), (hem, 1.0), (tip, 1.1)]
                    .map(|(p, g)| k.put(p, m, light(l) * g, LEAF, [0.5, sway], 0.0));
                k.mesh.tri(v[0], v[1], v[2]);
            }
        }
    }
}

const NEEDLE: [Vec3; 2] = [Vec3::new(38.0, 66.0, 54.0), Vec3::new(104.0, 132.0, 78.0)];

/// Japanese black pine, combed leeward, with foliage in floating tiers.
pub fn pine(k: &mut Kit, at: Vec3, h: f32, wind: Vec3, seed: u32) {
    let mut d = Dice::new(seed);
    let bend = d.span(0.22, 0.5);
    let s = vec3(d.span(-0.1, 0.1), 0.0, d.span(-0.1, 0.1));
    let kink = d.span(0.0, TAU);
    let trunk = |t: f32| {
        let wave = vec3((t * 5.0 + kink).sin(), 0.0, (t * 4.1 + kink).cos()) * 0.055;
        at + (Vec3::Y * (t * (1.0 - 0.18 * t)) + wind * bend * t * t + (s + wave) * t) * h
    };
    let bark = paint(WOOD, 112, 82, 68, 0.12);
    let segs = k.pick(6, 3, 1);
    let line: Vec<_> = (0..=segs)
        .map(|i| {
            let t = i as f32 / segs as f32;
            let root = if i == 0 { 1.5 } else { 1.0 };
            (
                trunk(t * 0.96) - Vec3::Y * if i == 0 { 0.6 } else { 0.0 },
                h * 0.034 * root * (1.0 - 0.72 * t),
            )
        })
        .collect();
    k.tube(&line, k.pick(6, 4, 3), bark);
    let pads = k.pick(6, 4, 2);
    let warm = d.span(0.0, 1.0);
    let c = [
        NEEDLE[0] * d.span(0.92, 1.1),
        NEEDLE[1].lerp(rgb(134, 140, 78), warm * 0.6),
    ];
    for i in 0..pads {
        // Highest first, so coarser LODs keep the crown.
        let f = i as f32 / (pads - 1).max(1) as f32;
        let t = 1.0 - 0.56 * f;
        let a = kink + i as f32 * 2.4;
        let reach = if i == 0 {
            0.03
        } else {
            h * d.span(0.17, 0.3) * (0.7 + 0.5 * f)
        };
        let dir = (vec3(a.sin(), 0.0, a.cos()) + wind * 0.75).normalize();
        let hold = trunk(t - 0.06);
        let tip = hold + dir * reach + Vec3::Y * h * d.span(0.03, 0.08);
        if i > 0 && k.lod < 2 {
            let mid = hold.lerp(tip, 0.55) + Vec3::Y * h * 0.015;
            let w = h * 0.013;
            if k.lod == 0 {
                k.tube(&[(hold, w), (mid, w * 0.8), (tip, w * 0.4)], 4, bark);
            } else {
                k.rod(hold, tip, w, w * 0.5, 3, bark);
            }
        }
        let wide = h * d.span(0.16, 0.22) * (0.86 + 0.42 * f) * k.pick(1.0, 1.12, 1.5);
        let r = vec3(
            wide,
            h * d.span(0.07, 0.1) * k.pick(1.0, 1.1, 1.5),
            wide * d.span(0.8, 1.0),
        );
        clump(
            k,
            tip,
            r,
            k.pick(7, 6, 4),
            k.pick(14, 0, 0),
            true,
            c,
            d.seed(),
            0.25 + 0.35 * t,
        );
    }
}

/// Coconut palm with a swept trunk and split, drooping fronds.
pub fn palm(k: &mut Kit, at: Vec3, h: f32, wind: Vec3, seed: u32) {
    let mut d = Dice::new(seed);
    let a = d.span(0.0, TAU);
    let lean = (wind * 0.8 + vec3(a.sin(), 0.0, a.cos()) * 0.6) * d.span(0.2, 0.42);
    let trunk = |t: f32| at + (Vec3::Y * t + lean * t * (1.6 - 0.6 * t) * t.sqrt()) * h;
    let bark = paint(WOOD, 150, 122, 94, 0.16);
    let segs = k.pick(8, 3, 1);
    let line: Vec<_> = (0..=segs)
        .map(|i| {
            let t = i as f32 / segs as f32;
            let foot = if i == 0 { 1.5 } else { 1.0 };
            (
                trunk(t) - Vec3::Y * if i == 0 { 0.5 } else { 0.0 },
                h * 0.026 * foot * (1.0 - 0.45 * t),
            )
        })
        .collect();
    k.tube(&line, k.pick(6, 4, 3), bark);
    let head = trunk(1.0);
    if k.lod == 0 {
        for i in 0..3 {
            let b = a + i as f32 * 2.1;
            let nut = head + vec3(b.sin(), -0.9, b.cos()) * h * 0.028;
            k.orb(
                nut,
                Vec3::splat(h * 0.022),
                5,
                3,
                paint(WOOD, 132, 92, 48, 0.1),
            );
        }
    }
    let fronds = k.pick(12, 8, 5);
    let segs = k.pick(6, 3, 2);
    for i in 0..fronds {
        let b = a + TAU * (i as f32 + d.span(-0.2, 0.2)) / fronds as f32;
        let out = (vec3(b.sin(), 0.0, b.cos()) + wind * 0.45).normalize();
        let rise = if i % 3 == 0 {
            d.span(0.55, 0.85)
        } else {
            d.span(0.1, 0.45)
        };
        let length = h * d.span(0.36, 0.48);
        let spine = |t: f32| {
            head + (out * (t - 0.18 * t * t) + Vec3::Y * (rise * t - (0.55 + rise * 0.75) * t * t))
                * length
        };
        let side = out.cross(Vec3::Y).normalize();
        let tone = d.span(0.0, 1.0);
        let (dark, light) = (
            rgb(62, 104, 52).lerp(rgb(92, 126, 56), tone),
            rgb(134, 164, 78).lerp(rgb(184, 176, 92), tone * 0.7),
        );
        for s in 0..segs {
            let (t0, t1) = (s as f32 / segs as f32, (s + 1) as f32 / segs as f32);
            let (p, q) = (spine(t0), spine(t1));
            let up = side.cross(q - p).normalize_or(Vec3::Y);
            let up = if up.y < 0.0 { -up } else { up };
            let w = length * 0.2 * (ramp(-0.12, 0.3, t1) * ramp(1.35, 0.55, t1) + 0.12);
            for hand in [-1.0, 1.0] {
                // Each leaflet group sweeps forward and hangs a little.
                let tip = p.lerp(q, 1.25) + (side * hand - up * 0.42) * w;
                let n = (up + side * hand * 0.45).normalize();
                let c = dark.lerp(light, 0.25 + 0.75 * t1) * if hand > 0.0 { 1.0 } else { 0.9 };
                blade(
                    k,
                    [p, q],
                    tip,
                    n,
                    [c * 0.86, c * 1.06],
                    [0.35 + 0.4 * t0, 0.5 + 0.5 * t1],
                );
            }
        }
    }
}

/// Round-headed jungle tree, or a maple in its autumn colours.
pub fn broad(k: &mut Kit, at: Vec3, h: f32, wind: Vec3, seed: u32, maple: bool) {
    let mut d = Dice::new(seed);
    let c = if maple {
        let t = d.unit();
        [
            rgb(126, 44, 34).lerp(rgb(150, 66, 34), t),
            rgb(214, 88, 44).lerp(rgb(232, 148, 62), t),
        ]
    } else {
        let t = d.unit();
        [
            rgb(44, 78, 50).lerp(rgb(58, 90, 48), t),
            rgb(108, 142, 70).lerp(rgb(150, 160, 78), t),
        ]
    };
    let top = at + Vec3::Y * h * 0.62 + wind * h * 0.12;
    let bark = paint(WOOD, 104, 78, 62, 0.12);
    k.tube(
        &[
            (at - Vec3::Y * 0.6, h * 0.05),
            (at.lerp(top, 0.55) + wind * h * 0.02, h * 0.032),
            (top, h * 0.018),
        ],
        k.pick(5, 3, 3),
        bark,
    );
    let n = k.pick(4, 2, 1);
    let turn = d.span(0.0, TAU);
    for i in 0..n {
        let a = turn + i as f32 * 2.2;
        let off = if i == 0 {
            Vec3::Y * 0.1
        } else {
            vec3(a.sin() * 0.25, d.span(-0.16, 0.0), a.cos() * 0.25)
        };
        let r = h * d.span(0.2, 0.27) * k.pick(1.0, 1.2, 1.6);
        let to = top + (off + wind * 0.08) * h;
        if i > 0 && k.lod == 0 {
            k.rod(at.lerp(top, 0.6), to, h * 0.018, h * 0.008, 3, bark);
        }
        clump(
            k,
            to,
            vec3(r, r * 0.72, r),
            k.pick(7, 6, 4),
            k.pick(7, 0, 0),
            false,
            c,
            d.seed(),
            0.5,
        );
    }
}

pub fn vine(k: &mut Kit, at: Vec3, length: f32, seed: u32) {
    let mut d = Dice::new(seed);
    let a = d.span(0.0, TAU);
    let across = vec3(a.cos(), 0.0, -a.sin());
    let sway = vec3(d.span(-0.1, 0.1), 0.0, d.span(-0.1, 0.1)) * length;
    let end = at - Vec3::Y * length + sway;
    k.tube(
        &[
            (at, 0.05),
            (at.lerp(end, 0.5) + sway * 0.3, 0.04),
            (end, 0.02),
        ],
        3,
        paint(ROPE, 88, 96, 58, 0.1),
    );
    for i in 0..(length * 2.0) as usize {
        let t = d.unit();
        let p = at.lerp(end, t);
        let s = if i % 2 == 0 { across } else { -across };
        let c = rgb(64, 102, 52).lerp(rgb(138, 156, 74), d.unit());
        let r = d.span(0.35, 0.75);
        blade(
            k,
            [p, p - Vec3::Y * r * 0.6],
            p + s * r - Vec3::Y * r * 0.7,
            (s.cross(Vec3::Y) + Vec3::Y * 0.5).normalize(),
            [c * 0.85, c],
            [t * 0.6, t],
        );
    }
}

pub fn plant(k: &mut Kit, s: &Sprout, wind: Vec3) {
    // A bought model where the stock has one: rooted a little below the ground it stands on.
    let bought = match s.kind {
        Kind::Palm => Some((Piece::Palm, Fit::Height(s.size), 0.25)),
        Kind::Broad => Some((Piece::Broad, Fit::Height(s.size), 0.3)),
        Kind::Canopy | Kind::Bush => Some((Piece::Bush, Fit::Reach(s.size), 0.12)),
        _ => None,
    };
    if let Some((piece, fit, sink)) = bought
        && k.within(shift(s.at.x, s.at.y - sink, s.at.z), |k| {
            k.place(piece, s.seed, fit, true, None)
        })
    {
        return;
    }
    let mut d = Dice::new(s.seed ^ 0x51);
    match s.kind {
        Kind::Pine => pine(k, s.at, s.size, wind, s.seed),
        Kind::Palm => palm(k, s.at, s.size, wind, s.seed),
        Kind::Broad => broad(k, s.at, s.size, wind, s.seed, false),
        Kind::Maple => broad(k, s.at, s.size, wind, s.seed, true),
        Kind::Canopy | Kind::Bush => {
            let t = d.unit();
            let c = [
                rgb(42, 76, 50).lerp(rgb(66, 88, 46), t),
                rgb(96, 132, 66).lerp(rgb(156, 156, 80), t * t),
            ];
            let r = vec3(
                s.size,
                s.size * d.span(0.55, 0.85),
                s.size * d.span(0.8, 1.1),
            );
            let at = s.at + Vec3::Y * r.y * 0.1;
            let sprays = k.pick(if s.kind == Kind::Bush { 5 } else { 4 }, 0, 0);
            clump(k, at, r, k.pick(7, 5, 4), sprays, false, c, s.seed, 0.12);
            if s.kind == Kind::Canopy && k.lod == 0 {
                let a = d.span(0.0, TAU);
                let off = vec3(a.sin(), d.span(0.0, 0.35), a.cos()) * r * 0.75;
                clump(
                    k,
                    at + off,
                    r * d.span(0.55, 0.75),
                    6,
                    2,
                    false,
                    [c[0], c[1] * 1.05],
                    s.seed ^ 9,
                    0.14,
                );
            }
        }
        Kind::Grass => {
            let c = rgb(122, 132, 64).lerp(rgb(206, 182, 104), d.unit());
            for _ in 0..k.pick(6, 2, 1) {
                let a = d.span(0.0, TAU);
                let out = vec3(a.sin(), 0.0, a.cos());
                let w = vec3(out.z, 0.0, -out.x) * s.size * 0.09;
                let root = s.at + out * s.size * 0.12 - Vec3::Y * 0.12;
                let tip = root + (Vec3::Y + out * 0.5 + wind * 0.4) * s.size * d.span(0.7, 1.1);
                blade(
                    k,
                    [root - w, root + w],
                    tip,
                    (Vec3::Y + out).normalize(),
                    [c * 0.7, c * 1.08],
                    [0.0, 1.0],
                );
            }
        }
    }
}

/// Cloth or paper hung from a line.
pub fn pennants(k: &mut Kit, a: Vec3, b: Vec3, sag: f32, count: usize, colours: &[Paint]) {
    let side = (b - a).with_y(0.0).normalize_or(Vec3::X);
    let n = side.cross(Vec3::Y);
    for i in 0..count {
        let p = super::kit::hang(a, b, sag, (i as f32 + 0.5) / count as f32);
        let w = side * 0.26;
        k.poly(
            &[p - w, p + w, p - Vec3::Y * 0.75 + n * 0.08],
            n,
            colours[i % colours.len()],
        );
    }
}
