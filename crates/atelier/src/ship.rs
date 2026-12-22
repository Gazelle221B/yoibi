//! Yoibi's two-masted privateer. Local metres, looking down -Z from the gallery.
use crate::{BRASS, CARGO, FLAG, GLASS, IRON, Mesh, PAINT, ROPE, SAIL, Vertex, WOOD};
use glam::{Vec3, vec3};
use std::f32::consts::{PI, TAU};

mod canvas;
pub mod crew;
mod fittings;
mod hull;

type Color = [u8; 3];
#[derive(Clone, Copy)]
struct Finish(Color, u8, f32);
const fn paint(c: Color, m: u8) -> Finish {
    Finish(c, m, 0.)
}
const EBONY: Finish = paint([48, 31, 30], WOOD);
const TAR: Finish = paint([24, 21, 29], IRON);
const BLACK: Finish = paint([11, 12, 20], IRON);
const HEMP: Finish = paint([170, 122, 74], ROPE);
const STAY: Finish = paint([66, 46, 39], ROPE);
const COPPER: Finish = paint([174, 83, 43], BRASS);
const STEEL: Finish = paint([58, 63, 72], IRON);
const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;
const SIDES: [f32; 2] = [-1., 1.];

struct Yard {
    mesh: Mesh,
    lod: usize,
    enemy: bool,
    moving_wheel: bool,
    blue: Finish,
    teak: Finish,
    gold: Finish,
    red: Color,
    ivory: Color,
}

/// Build once per distance and faction. In untransformed coordinates the sail
/// head is 8.48 m for z < -1, otherwise 11.42 m for y > 9.4 and 9.22 m below.
/// Reef by interpolating y towards that head. Keep the top row and flag hoist fixed.
pub fn ship(enemy: bool, lod: u8) -> Mesh {
    build(enemy, lod, false)
}
/// Player hull with the rotating wheel supplied by the company mesh.
pub fn flagship() -> Mesh {
    build(false, 0, true)
}
/// Cargo lanterns for a hull that was not built here, at the centres `at` and `size` times
/// as large as on the procedural stern. As there, friends' lanterns use the CARGO surfaces and
/// enemies' stay dark iron.
pub fn lanterns(enemy: bool, lod: u8, at: [Vec3; 4], size: f32) -> Mesh {
    let mut yard = yard(enemy, lod, false);
    for (i, p) in at.into_iter().enumerate() {
        let first = yard.mesh.vertices.len();
        yard.lantern(p, i as u8);
        for v in &mut yard.mesh.vertices[first..] {
            v.pos = (p + (Vec3::from_array(v.pos) - p) * size).to_array();
        }
    }
    yard.mesh
}
/// The masthead streamer for a hull that was not built here, its hoist moved to `hoist`.
pub fn streamer(enemy: bool, lod: u8, hoist: Vec3) -> Mesh {
    let mut yard = yard(enemy, lod, false);
    yard.streamer();
    let shift = hoist - HOIST;
    for v in &mut yard.mesh.vertices {
        v.pos = (Vec3::from_array(v.pos) + shift).to_array();
    }
    yard.mesh
}
/// Middle of the streamer's hoist on the procedural main truck.
pub const HOIST: Vec3 = vec3(0., 11.965, 0.32);
fn build(enemy: bool, lod: u8, moving_wheel: bool) -> Mesh {
    let mut yard = yard(enemy, lod, moving_wheel);
    yard.hull();
    yard.fittings();
    yard.rig();
    yard.mesh
}
fn yard(enemy: bool, lod: u8, moving_wheel: bool) -> Yard {
    Yard {
        mesh: Mesh::default(),
        lod: lod.min(3) as usize,
        enemy,
        moving_wheel,
        blue: paint(if enemy { [34, 28, 43] } else { [30, 58, 83] }, PAINT),
        teak: paint(if enemy { [87, 57, 50] } else { [161, 87, 45] }, WOOD),
        gold: paint(if enemy { [149, 94, 60] } else { [238, 171, 76] }, BRASS),
        red: if enemy { [104, 33, 48] } else { [184, 33, 39] },
        ivory: if enemy { [69, 56, 67] } else { [255, 233, 184] },
    }
}

fn tint(c: Color, k: f32) -> Color {
    c.map(|v| (v as f32 * k).round() as u8)
}
fn fraction(i: usize, n: usize) -> f32 {
    i as f32 / n as f32
}
impl Yard {
    fn v(&mut self, p: Vec3, n: Vec3, f: Finish) -> u32 {
        self.mesh.vertex(Vertex::new(p, n, f.0, f.1, [0.; 2], f.2))
    }
    fn face(&mut self, [a, b, c, d]: [Vec3; 4], f: Finish) {
        let n = (b - a).cross(d - a);
        let [a, b, c, d] = [a, b, c, d].map(|p| self.v(p, n, f));
        self.mesh.quad(a, b, c, d);
    }
    fn triangle(&mut self, a: Vec3, b: Vec3, c: Vec3, f: Finish) {
        let n = (b - a).cross(c - a);
        let [a, b, c] = [a, b, c].map(|p| self.v(p, n, f));
        self.mesh.tri(a, b, c);
    }
    // Turned stock. Each (axial distance, radius, finish) starts a new
    // frustum; equal distances cut a flat annulus for lips and muzzle bores.
    fn turn(&mut self, origin: Vec3, dir: Vec3, n: usize, profile: &[(f32, f32, Finish)]) {
        let w = dir.normalize();
        let u = w.any_orthonormal_vector();
        let v = w.cross(u);
        let spokes: Vec<_> = (0..n)
            .map(|i| {
                let (s, c) = (TAU * fraction(i, n)).sin_cos();
                u * c + v * s
            })
            .collect();
        for pair in profile.windows(2) {
            let [(a, ra, f), (b, rb, _)] = [pair[0], pair[1]];
            let start = self.mesh.vertices.len() as u32;
            for &d in &spokes {
                let normal = d * (b - a) + w * (ra - rb);
                self.v(origin + w * a + d * ra, normal, f);
                self.v(origin + w * b + d * rb, normal, f);
            }
            for i in 0..n {
                let j = start + 2 * i as u32;
                let k = start + 2 * ((i + 1) % n) as u32;
                if ra > 0. {
                    self.mesh.tri(j, k, k + 1)
                }
                if rb > 0. {
                    self.mesh.tri(j, k + 1, j + 1)
                }
            }
        }
    }
    fn spar(&mut self, a: Vec3, b: Vec3, r: f32, t: f32, n: usize, f: Finish) {
        let h = a.distance(b);
        self.turn(
            a,
            b - a,
            n,
            &[(0., 0., f), (0., r, f), (h, t, f), (h, 0., f)],
        );
    }
    fn line(&mut self, a: Vec3, b: Vec3, r: f32, f: Finish) {
        let n = [5, 3, 0, 0][self.lod];
        if n == 0 {
            let d = (b - a)
                .normalize()
                .cross(vec3(0.22, 0.22, 1.))
                .normalize_or_zero()
                * r;
            self.face([a - d, b - d, b + d, a + d], f);
        } else {
            self.turn(a, b - a, n, &[(0., r, f), (a.distance(b), r, f)]);
        }
    }
    fn path(&mut self, points: &[Vec3], r: f32, f: Finish) {
        for pair in points.windows(2) {
            self.line(pair[0], pair[1], r, f)
        }
    }
    fn block(&mut self, p: Vec3, size: Vec3, f: Finish) {
        let [x, y, z] = [X * size.x * 0.5, Y * size.y * 0.5, Z * size.z * 0.5];
        for (a, b, c) in [(x, y, z), (y, z, x), (z, x, y)] {
            for s in SIDES {
                let o = p + s * a;
                self.face(
                    [o - b - s * c, o + b - s * c, o + b + s * c, o - b + s * c],
                    f,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parts_for_other_hulls() {
        let at = [
            vec3(-1., 4., 6.),
            vec3(1., 4., 6.),
            vec3(-0.4, 4., 6.),
            vec3(0.4, 4., 6.),
        ];
        for lod in 0..4 {
            let lit = lanterns(false, lod, at, 0.6);
            lit.validate();
            let mut cargo = [false; 4];
            for v in &lit.vertices {
                if (CARGO..=17).contains(&v.rgba[3]) {
                    cargo[(v.rgba[3] - CARGO) as usize] = true;
                }
            }
            assert_eq!(cargo, [true; 4]);
            assert!(
                lanterns(true, lod, at, 1.)
                    .vertices
                    .iter()
                    .all(|v| v.rgba[3] < CARGO)
            );
            let hoist = vec3(0., 9., 1.);
            let flag = streamer(false, lod, hoist);
            flag.validate();
            assert!(flag.vertices.iter().all(|v| v.rgba[3] == FLAG));
            let root = flag
                .vertices
                .iter()
                .filter(|v| v.attr[0] == 0.)
                .map(|v| Vec3::from_array(v.pos))
                .collect::<Vec<_>>();
            assert!(!root.is_empty());
            assert!(root.iter().all(|p| (p.x - hoist.x).abs() < 1e-4
                && (p.z - hoist.z).abs() < 1e-4
                && (p.y - hoist.y).abs() < 0.4));
        }
    }
    #[test]
    fn ship_all_distances() {
        for enemy in [false, true] {
            for (lod, budget) in [50000, 9000, 999, 159].into_iter().enumerate() {
                let mesh = ship(enemy, lod as u8);
                mesh.validate();
                let tris = mesh.indices.len() / 3;
                println!(
                    "enemy={enemy} LOD{lod} {tris} triangles {} vertices",
                    mesh.vertices.len()
                );
                assert!(tris <= budget, "LOD{lod}: {tris} > {budget}");
                let mut cargo = [false; 4];
                let mut sheets = [false; 3];
                let mut flag_ends = [false; 2];
                let mut min = Vec3::splat(f32::INFINITY);
                let mut max = -min;
                for v in &mesh.vertices {
                    let p = Vec3::from_array(v.pos);
                    min = min.min(p);
                    max = max.max(p);
                    match v.rgba[3] {
                        SAIL | FLAG => {
                            assert!(v.attr[..2].iter().all(|a| (0.0..=1.).contains(a)));
                            let v_is_flag = v.rgba[3] == FLAG;
                            let [u, v, _] = v.attr;
                            if v_is_flag {
                                if u == 0. {
                                    assert!(p.x.abs() < 1e-5 && (p.z - 0.32).abs() < 1e-5);
                                    flag_ends[0] = true;
                                }
                                if u == 1. {
                                    flag_ends[1] = true;
                                }
                            } else {
                                let sheet = if p.z < -1. {
                                    0
                                } else if p.y > 9.4 {
                                    1
                                } else {
                                    2
                                };
                                sheets[sheet] = true;
                                let (head, drop) =
                                    [(8.48, 4.87), (11.42, 1.88), (9.22, 5.24)][sheet];
                                // A head row must stay fixed, even on the edge of the crest.
                                assert!((head - p.y - v * drop).abs() <= 0.1 * v * drop + 1e-5);
                            }
                        }
                        CARGO..=17 => cargo[(v.rgba[3] - CARGO) as usize] = true,
                        _ => {}
                    }
                    if enemy {
                        assert_eq!(v.attr[2], 0.)
                    }
                }
                assert!(min.y >= -2.1 && min.y < -1.7 && max.y <= 12.5 && max.y > 11.9);
                assert!(min.z <= -6.8 && max.z >= 6.1 && max.z - min.z < 15.5);
                assert_eq!(cargo, [!enemy; 4]);
                assert!(sheets.into_iter().all(|b| b) && flag_ends.into_iter().all(|b| b));
                for t in mesh.indices.as_chunks::<3>().0 {
                    let [a, b, c] = t.map(|i| Vec3::from_array(mesh.vertices[i as usize].pos));
                    let normals = t
                        .iter()
                        .map(|&i| {
                            let n = mesh.vertices[i as usize].normal;
                            vec3(n[0] as f32, n[1] as f32, n[2] as f32)
                        })
                        .sum::<Vec3>();
                    assert!(
                        (b - a).cross(c - a).dot(normals) > 0.,
                        "LOD{lod} reversed face {} {a} {b} {c}",
                        mesh.vertices[t[0] as usize].rgba[3]
                    );
                    assert!(
                        (b - a).cross(c - a).length_squared() > 1e-16,
                        "LOD{lod} degenerate {a} {b} {c}"
                    );
                }
            }
        }
    }
}
