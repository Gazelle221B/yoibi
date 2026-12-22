//! Hand tools: nested frames plus the few solids all coastal props are cut from.
use super::grain::{noise, unit};
use crate::{Mesh, Vertex};
use glam::{Affine3A, Quat, Vec2, Vec3, vec3};
use std::f32::consts::TAU;

/// Paint for a surface. `vary` is the brightness spread between faces.
#[derive(Clone, Copy)]
pub struct Paint {
    pub rgb: Vec3,
    pub mat: u8,
    pub glow: f32,
    pub vary: f32,
}

pub const fn paint(mat: u8, r: u8, g: u8, b: u8, vary: f32) -> Paint {
    Paint {
        rgb: Vec3::new(r as f32, g as f32, b as f32),
        mat,
        glow: 0.0,
        vary,
    }
}

impl Paint {
    pub const fn glow(self, glow: f32) -> Self {
        Self { glow, ..self }
    }
    pub fn shade(self, k: f32) -> Self {
        Self {
            rgb: self.rgb * k,
            ..self
        }
    }
}

pub fn shift(x: f32, y: f32, z: f32) -> Affine3A {
    Affine3A::from_translation(vec3(x, y, z))
}
/// Stand at `at`, turned so local +Z faces `angle` (0 = +Z, quarter turn = +X).
pub fn stand(at: Vec3, angle: f32) -> Affine3A {
    Affine3A::from_rotation_translation(Quat::from_rotation_y(angle), at)
}

pub struct Kit {
    pub mesh: Mesh,
    pub lod: u8,
    frame: Affine3A,
    count: u32,
    /// Bought models to use in place of some props, see [`super::stock`].
    pub stock: Option<std::sync::Arc<super::stock::Stock>>,
}

impl Kit {
    pub fn new(lod: u8, frame: Affine3A) -> Self {
        Self {
            mesh: Mesh::default(),
            lod,
            frame,
            count: 0,
            stock: None,
        }
    }
    pub fn within<R>(&mut self, t: Affine3A, f: impl FnOnce(&mut Self) -> R) -> R {
        let outer = self.frame;
        self.frame = outer * t;
        let r = f(self);
        self.frame = outer;
        r
    }
    /// A seed for whatever stands at the origin of the current frame, the same at every LOD.
    pub fn seed(&self) -> u32 {
        let p = self.frame.translation * 16.0;
        super::grain::hash(
            p.x as i32 as u32
                ^ (p.y as i32 as u32).rotate_left(11)
                ^ (p.z as i32 as u32).rotate_left(22),
        )
    }
    /// Pick a detail count for this LOD.
    pub fn pick<T: Copy>(&self, near: T, mid: T, far: T) -> T {
        [near, mid, far][self.lod.min(2) as usize]
    }
    pub fn vary(&mut self, p: Paint) -> Vec3 {
        self.count += 1;
        p.rgb * (1.0 + p.vary * (unit(self.count) * 2.0 - 1.0))
    }
    pub fn put(&mut self, p: Vec3, n: Vec3, c: Vec3, mat: u8, uv: [f32; 2], glow: f32) -> u32 {
        let rgb = c.to_array().map(|v| v.clamp(0.0, 255.0) as u8);
        self.mesh.vertex(Vertex::new(
            self.frame.transform_point3(p),
            self.frame.transform_vector3(n),
            rgb,
            mat,
            uv,
            glow,
        ))
    }

    /// Flat convex polygon facing `out`.
    pub fn poly(&mut self, points: &[Vec3], out: Vec3, p: Paint) {
        let n: Vec3 = (1..points.len() - 1)
            .map(|i| (points[i] - points[0]).cross(points[i + 1] - points[0]))
            .sum();
        if n.length_squared() < 1e-9 {
            return;
        }
        let flip = n.dot(out) < 0.0;
        let n = if flip { -n } else { n }.normalize();
        let u = if n.y.abs() > 0.8 {
            Vec3::X
        } else {
            Vec3::Y.cross(n).normalize()
        };
        let v = n.cross(u);
        let c = self.vary(p);
        let ids: Vec<u32> = points
            .iter()
            .map(|q| self.put(*q, n, c, p.mat, [q.dot(u), q.dot(v)], p.glow))
            .collect();
        for i in 1..ids.len() - 1 {
            if flip {
                self.mesh.tri(ids[0], ids[i + 1], ids[i]);
            } else {
                self.mesh.tri(ids[0], ids[i], ids[i + 1]);
            }
        }
    }

    /// Box with corners given by a centre and three half axes.
    pub fn slab(&mut self, c: Vec3, x: Vec3, y: Vec3, z: Vec3, p: Paint) {
        for (n, u, v) in [(x, y, z), (y, z, x), (z, x, y)] {
            for s in [1.0, -1.0] {
                let m = c + n * s;
                self.poly(&[m - u - v, m + u - v, m + u + v, m - u + v], n * s, p);
            }
        }
    }
    pub fn block(&mut self, c: Vec3, h: Vec3, p: Paint) {
        self.slab(c, Vec3::X * h.x, Vec3::Y * h.y, Vec3::Z * h.z, p);
    }
    /// Batten fixed to a wall: only the face along `out` and its two long sides.
    pub fn batten(&mut self, c: Vec3, h: Vec3, out: Vec3, p: Paint) {
        let across = Vec3::Y.cross(out);
        let tall = h.y > (h * across).length();
        let (long, side) = if tall {
            (Vec3::Y, across)
        } else {
            (across, Vec3::Y)
        };
        let (l, s, o) = (
            long * (h * long).length(),
            side * (h * side).length(),
            out * (h * out).length(),
        );
        self.poly(
            &[c + o - l - s, c + o + l - s, c + o + l + s, c + o - l + s],
            out,
            p,
        );
        for e in [s, -s] {
            self.poly(
                &[c - o + e - l, c - o + e + l, c + o + e + l, c + o + e - l],
                e,
                p,
            );
        }
    }
    /// Timber from `a` to `b`, `w` wide and `h` deep (half sizes).
    pub fn beam(&mut self, a: Vec3, b: Vec3, w: f32, h: f32, p: Paint) {
        let along = (b - a) * 0.5;
        let up = if along.x.abs() + along.z.abs() < 1e-4 {
            Vec3::Z
        } else {
            Vec3::Y
        };
        let side = along.cross(up).normalize_or(Vec3::X);
        let up = side.cross(along).normalize_or(Vec3::Y);
        self.slab((a + b) * 0.5, along, side * w, up * h, p);
    }

    /// Round limb through a polyline with a radius at each point.
    pub fn tube(&mut self, line: &[(Vec3, f32)], sides: usize, p: Paint) {
        let mut side = Vec3::ZERO;
        let mut prev = vec![];
        let mut length = 0.0;
        for i in 0..line.len() {
            let (at, r) = line[i];
            let dir =
                (line[(i + 1).min(line.len() - 1)].0 - line[i.max(1) - 1].0).normalize_or(Vec3::Y);
            side = (side - dir * side.dot(dir)).normalize_or(dir.any_orthonormal_vector());
            let up = dir.cross(side);
            length += if i > 0 {
                at.distance(line[i - 1].0)
            } else {
                0.0
            };
            let c = self.vary(p);
            let ring: Vec<u32> = (0..sides)
                .map(|k| {
                    let a = TAU * k as f32 / sides as f32;
                    let n = side * a.cos() + up * a.sin();
                    let uv = [k as f32 / sides as f32, length];
                    self.put(at + n * r, n, c, p.mat, uv, p.glow)
                })
                .collect();
            if i > 0 {
                self.bridge(&prev, &ring, true);
            }
            prev = ring;
        }
        if line.last().unwrap().1 > 0.08 {
            let (at, r) = *line.last().unwrap();
            let dir = (at - line[line.len() - 2].0).normalize();
            let up = dir.cross(side);
            let cap: Vec<Vec3> = (0..sides)
                .map(|k| {
                    let a = TAU * k as f32 / sides as f32;
                    at + (side * a.cos() + up * a.sin()) * r
                })
                .collect();
            self.poly(&cap, dir, p);
        }
    }
    pub fn rod(&mut self, a: Vec3, b: Vec3, ra: f32, rb: f32, sides: usize, p: Paint) {
        self.tube(&[(a, ra), (b, rb)], sides, p);
    }
    /// Join two vertex rings that run anticlockwise about the direction of travel.
    fn bridge(&mut self, a: &[u32], b: &[u32], closed: bool) {
        let n = a.len();
        for i in 0..if closed { n } else { n - 1 } {
            let j = (i + 1) % n;
            self.mesh.quad(a[i], a[j], b[j], b[i]);
        }
    }

    /// Turn a (radius, height) profile about local Y. Hard edges at each ring.
    pub fn lathe(&mut self, profile: &[(f32, f32)], sides: usize, p: Paint) {
        self.turn(profile, sides, 0.0, |_, _| p);
    }
    /// As `lathe`, choosing paint per course and side; varied paint is laid as tiles.
    pub fn turn(
        &mut self,
        profile: &[(f32, f32)],
        sides: usize,
        phase: f32,
        paint: impl Fn(usize, usize) -> Paint,
    ) {
        let around = |k: usize| TAU * (k as f32 + phase) / sides as f32;
        for (row, w) in profile.windows(2).enumerate() {
            let ((r0, y0), (r1, y1)) = (w[0], w[1]);
            let slope = Vec2::new(y1 - y0, r0 - r1).normalize_or(Vec2::X);
            for k in 0..sides {
                let p = paint(row, k);
                let c = self.vary(p);
                let v = [(k, r0, y0), (k + 1, r0, y0), (k + 1, r1, y1), (k, r1, y1)].map(
                    |(k, r, y)| {
                        let (s, o) = around(k).sin_cos();
                        let n = vec3(s * slope.x, slope.y, o * slope.x);
                        self.put(
                            vec3(s * r, y, o * r),
                            n,
                            c,
                            p.mat,
                            [around(k) * r0.max(r1), y],
                            p.glow,
                        )
                    },
                );
                if r0 > 1e-4 {
                    self.mesh.tri(v[0], v[1], v[2]);
                }
                if r1 > 1e-4 {
                    self.mesh.tri(v[0], v[2], v[3]);
                }
            }
        }
    }

    /// Flat metal band around local Y: mean radius, radial and axial half widths.
    pub fn hoop(&mut self, r: f32, w: f32, h: f32, arc: [f32; 2], segs: usize, p: Paint) {
        let point = |a: f32, r: f32, y: f32| vec3(a.sin() * r, y, a.cos() * r);
        let whole = (arc[1] - arc[0]).abs() > TAU - 1e-3;
        let faces = [
            (r + w, r + w, -h, h, 1.0, 0.0),
            (r - w, r - w, h, -h, -1.0, 0.0),
            (r + w, r - w, h, h, 0.0, 1.0),
            (r - w, r + w, -h, -h, 0.0, -1.0),
        ];
        for (ra, rb, ya, yb, out, up) in faces {
            if self.lod == 2 && (out < 0.0 || up < 0.0) {
                continue;
            }
            let mut prev = None;
            for i in 0..=segs {
                let a = arc[0] + (arc[1] - arc[0]) * i as f32 / segs as f32;
                let n = point(a, out, 0.0) + Vec3::Y * up;
                let c = self.vary(p);
                let uv = a * r;
                let v0 = self.put(point(a, ra, ya), n, c, p.mat, [uv, 0.0], p.glow);
                let v1 = self.put(point(a, rb, yb), n, c, p.mat, [uv, 1.0], p.glow);
                if let Some((u0, u1)) = prev {
                    self.mesh.quad(u0, v0, v1, u1);
                }
                prev = Some((v0, v1));
            }
        }
        if !whole && self.lod < 2 {
            for (a, s) in [(arc[0], -1.0), (arc[1], 1.0)] {
                let ring = [(r - w, -h), (r + w, -h), (r + w, h), (r - w, h)];
                let out = vec3(a.cos(), 0.0, -a.sin()) * s;
                self.poly(&ring.map(|(r, y)| point(a, r, y)), out, p);
            }
        }
    }

    /// Rectangular section drawn along a polyline, `side` fixed.
    pub fn strap(&mut self, line: &[Vec3], side: Vec3, hw: f32, hh: f32, p: Paint) {
        let up = |i: usize| {
            let d = line[(i + 1).min(line.len() - 1)] - line[i.max(1) - 1];
            let u = side.cross(d).normalize_or(Vec3::Y);
            if u.y < 0.0 { -u } else { u }
        };
        for i in 1..line.len() {
            let (a, b, ua, ub) = (line[i - 1], line[i], up(i - 1) * hh, up(i) * hh);
            let s = side * hw;
            self.poly(&[a - s + ua, a + s + ua, b + s + ub, b - s + ub], ua, p);
            self.poly(&[a - s - ua, a + s - ua, b + s - ub, b - s - ub], -ua, p);
            self.poly(&[a + s - ua, a + s + ua, b + s + ub, b + s - ub], s, p);
            self.poly(&[a - s - ua, a - s + ua, b - s + ub, b - s - ub], -s, p);
        }
        for (i, j) in [(0, 1), (line.len() - 1, line.len() - 2)] {
            let (a, u, s) = (line[i], up(i) * hh, side * hw);
            self.poly(
                &[a - s - u, a + s - u, a + s + u, a - s + u],
                a - line[j],
                p,
            );
        }
    }

    /// Sagging cord between two points.
    pub fn cord(&mut self, a: Vec3, b: Vec3, sag: f32, r: f32, segs: usize, p: Paint) {
        let line: Vec<_> = (0..=segs)
            .map(|i| (hang(a, b, sag, i as f32 / segs as f32), r))
            .collect();
        self.tube(&line, 3, p);
    }

    /// Ellipsoid about local Y.
    pub fn orb(&mut self, c: Vec3, r: Vec3, sides: usize, rings: usize, p: Paint) {
        let mut prev: Vec<u32> = vec![];
        for j in 0..=rings {
            let (s, o) = (std::f32::consts::PI * j as f32 / rings as f32).sin_cos();
            let colour = self.vary(p);
            let row: Vec<u32> = (0..=sides)
                .map(|k| {
                    let (x, z) = (TAU * k as f32 / sides as f32).sin_cos();
                    let n = vec3(x * s, -o, z * s);
                    let uv = [k as f32 / sides as f32, j as f32 / rings as f32];
                    self.put(c + n * r, n / r, colour, p.mat, uv, p.glow)
                })
                .collect();
            if j > 0 {
                for k in 0..sides {
                    if j > 1 {
                        self.mesh.tri(prev[k], prev[k + 1], row[k + 1]);
                    }
                    if j < rings {
                        self.mesh.tri(prev[k], row[k + 1], row[k]);
                    }
                }
            }
            prev = row;
        }
    }

    /// Faceted boulder; `colour` sees each facet's centre and normal in the outer frame.
    pub fn boulder(
        &mut self,
        c: Vec3,
        r: Vec3,
        seed: u32,
        fine: bool,
        colour: impl Fn(Vec3, Vec3) -> (u8, Vec3),
    ) {
        let t = 0.618_034;
        let base: [Vec3; 12] = [
            vec3(-t, 1.0, 0.0),
            vec3(t, 1.0, 0.0),
            vec3(-t, -1.0, 0.0),
            vec3(t, -1.0, 0.0),
            vec3(0.0, -t, 1.0),
            vec3(0.0, t, 1.0),
            vec3(0.0, -t, -1.0),
            vec3(0.0, t, -1.0),
            vec3(1.0, 0.0, -t),
            vec3(1.0, 0.0, t),
            vec3(-1.0, 0.0, -t),
            vec3(-1.0, 0.0, t),
        ];
        const FACES: [[usize; 3]; 20] = [
            [0, 11, 5],
            [0, 5, 1],
            [0, 1, 7],
            [0, 7, 10],
            [0, 10, 11],
            [1, 5, 9],
            [5, 11, 4],
            [11, 10, 2],
            [10, 7, 6],
            [7, 1, 8],
            [3, 9, 4],
            [3, 4, 2],
            [3, 2, 6],
            [3, 6, 8],
            [3, 8, 9],
            [4, 9, 5],
            [2, 4, 11],
            [6, 2, 10],
            [8, 6, 7],
            [9, 8, 1],
        ];
        let o = (seed % 997) as f32 * 1.7;
        let warp = |v: Vec3| {
            let n = v.normalize();
            let bump = 0.9
                + 0.34 * noise(n * 1.4 + Vec3::splat(o))
                + 0.12 * noise(n * 3.7 + Vec3::splat(o));
            // Chisel a few planes so the stone has shoulders.
            let cut = (n * bump).clamp(Vec3::splat(-0.86), vec3(0.86, 0.72, 0.86));
            c + cut * r
        };
        let mut facet = |t: [Vec3; 3]| {
            let w = t.map(warp);
            let mut n = (w[1] - w[0]).cross(w[2] - w[0]).normalize_or(t[0]);
            let m = (w[0] + w[1] + w[2]) / 3.0;
            if n.dot(m - c) < 0.0 {
                n = -n;
            }
            let (mat, rgb) = colour(m, n);
            self.poly(
                &w,
                n,
                Paint {
                    rgb,
                    mat,
                    glow: 0.0,
                    vary: 0.06,
                },
            );
        };
        for f in FACES {
            let [a, b, c] = f.map(|i| base[i]);
            if fine {
                let (ab, bc, ca) = ((a + b) * 0.5, (b + c) * 0.5, (c + a) * 0.5);
                let l = a.length();
                let [ab, bc, ca] = [ab, bc, ca].map(|v| v.normalize() * l);
                for t in [[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]] {
                    facet(t);
                }
            } else {
                facet([a, b, c]);
            }
        }
    }
}

pub fn hang(a: Vec3, b: Vec3, sag: f32, t: f32) -> Vec3 {
    a.lerp(b, t) - Vec3::Y * (sag * 4.0 * t * (1.0 - t))
}

/// Smooth curve through every point, resampled into `n` steps.
pub fn flow(points: &[Vec3], n: usize) -> Vec<Vec3> {
    let last = points.len() - 1;
    (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32 * last as f32;
            let j = (t as usize).min(last - 1);
            let f = t - j as f32;
            let (a, b) = (points[j], points[j + 1]);
            let (p, q) = (points[j.max(1) - 1], points[(j + 2).min(last)]);
            let (u, v) = ((b - p) * 0.5, (q - a) * 0.5);
            let (f2, f3) = (f * f, f * f * f);
            a * (2.0 * f3 - 3.0 * f2 + 1.0)
                + u * (f3 - 2.0 * f2 + f)
                + b * (3.0 * f2 - 2.0 * f3)
                + v * (f3 - f2)
        })
        .collect()
}
