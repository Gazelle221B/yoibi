//! Islands, the harbour light and the drifting lamps.
//!
//! Everything is built around its waterline origin in metres. LEAF vertices carry
//! a sway weight in uv.y (0 rooted, 1 at the tips; turf is always 0), FLAG carries
//! the fly fraction in uv.x, and other materials use metres for uv. Each triangle
//! keeps one material across its three corners.
mod armillary;
mod field;
mod flora;
mod grain;
mod islands;
mod kit;
mod lighthouse;
#[cfg(test)]
mod preview;
pub mod stock;
mod surface;
mod village;

use crate::Mesh;
use glam::{Affine3A, Vec3};
use kit::Kit;
use std::sync::Arc;
pub use stock::{Model, Piece, Stock};

/// Island `index` of `chart::ISLANDS`; `lod` 0 near, 1 middle distance, 2 far.
pub fn island(index: usize, lod: u8) -> Mesh {
    island_with(index, lod, None)
}

/// The same island with some props taken from `stock` (see [`stock`]). The terrain, and with it
/// the coastline, beaches and every collision and lantern position, is the same either way.
pub fn island_with(index: usize, lod: u8, stock: Option<&Arc<Stock>>) -> Mesh {
    let mut plan = islands::plan(index);
    let mut kit = Kit::new(lod.min(2), plan.frame());
    kit.stock = stock.filter(|s| !s.is_empty()).cloned();
    let cell = plan.f.radius * kit.pick(0.0185, 0.03, 0.038);
    let budget = kit.pick(plan.budget, 2300, 360);
    // Ledges and joints are finer than a far triangle and only confuse its silhouette.
    plan.f.relief = kit.pick(1.0, 1.0, 0.2);
    surface::extract(&plan.f, cell, kit.pick(2, 1, 1))
        .simplify(budget)
        .clothe(&plan.f, &mut kit);
    plan.f.relief = 1.0;
    islands::dress(&mut kit, &plan);
    kit.mesh
}

/// Triangles island `index` may spend at `lod`, procedural or stocked.
pub fn budget(index: usize, lod: u8) -> usize {
    let most = match index {
        0 => [48_000, 8_000, 1_000],
        _ => [28_000, 6_000, 800],
    };
    most[lod.min(2) as usize]
}

/// Triangles an island dressed from a stock may spend: 8 % over [`budget`], for bought trees
/// that are a little heavier than the procedural ones they replace.
pub fn stocked_budget(index: usize, lod: u8) -> usize {
    budget(index, lod) * 27 / 25
}

/// Centre of the harbour light's lens, relative to island 0.
pub fn beacon() -> Vec3 {
    islands::beacon()
}

/// The armillary shared by all four stations. Its core shines at (0, 5, 0).
pub fn station(lod: u8) -> Mesh {
    let mut kit = Kit::new(lod.min(2), Affine3A::IDENTITY);
    armillary::build(&mut kit);
    kit.mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LIGHT, SAND};
    use chart::ISLANDS;
    use glam::{Vec2, vec3};
    use std::sync::OnceLock;

    /// Every model once, built in parallel: [island or 22 = station][lod].
    fn fleet() -> &'static Vec<[Mesh; 3]> {
        static FLEET: OnceLock<Vec<[Mesh; 3]>> = OnceLock::new();
        FLEET.get_or_init(|| {
            std::thread::scope(|s| {
                let jobs: Vec<_> = (0..=ISLANDS.len())
                    .map(|i| {
                        [0, 1, 2].map(|lod| {
                            s.spawn(move || {
                                if i < ISLANDS.len() {
                                    island(i, lod)
                                } else {
                                    station(lod)
                                }
                            })
                        })
                    })
                    .collect();
                jobs.into_iter()
                    .map(|j| j.map(|h| h.join().unwrap()))
                    .collect()
            })
        })
    }
    fn triangles(m: &Mesh) -> impl Iterator<Item = [crate::Vertex; 3]> + '_ {
        m.indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| [0, 1, 2].map(|i| m.vertices[t[i] as usize]))
    }
    fn at(v: &crate::Vertex) -> Vec3 {
        Vec3::from(v.pos)
    }
    /// Distance along a ray to the mesh, if it strikes.
    fn strike(m: &Mesh, eye: Vec3, dir: Vec3) -> Option<f32> {
        triangles(m)
            .filter_map(|t| {
                let [a, b, c] = [at(&t[0]), at(&t[1]), at(&t[2])];
                let (u, v) = (b - a, c - a);
                let p = dir.cross(v);
                let det = u.dot(p);
                if det.abs() < 1e-9 {
                    return None;
                }
                let s = (eye - a) / det;
                let x = s.dot(p);
                let q = s.cross(u);
                let y = dir.dot(q);
                let d = v.dot(q);
                (x >= 0.0 && y >= 0.0 && x + y <= 1.0 && d > 0.0).then_some(d)
            })
            .min_by(f32::total_cmp)
    }

    /// Single-threaded build times, the figure that matters on the web.
    #[test]
    #[ignore = "prints timings; run in release"]
    fn pace() {
        let mut sum = [0.0; 3];
        for i in 0..=ISLANDS.len() {
            let ms = [0, 1, 2].map(|lod| {
                let start = std::time::Instant::now();
                std::hint::black_box(if i < ISLANDS.len() {
                    island(i, lod)
                } else {
                    station(lod)
                });
                start.elapsed().as_secs_f64() * 1e3
            });
            println!("{i:>2}: {ms:.0?} ms");
            sum.iter_mut().zip(ms).for_each(|(s, t)| *s += t);
        }
        println!("sum {sum:.0?} ms");
    }

    #[test]
    fn meshes_are_sound_and_within_budget() {
        let count = |m: &Mesh| m.indices.len() / 3;
        for (i, lods) in fleet().iter().enumerate() {
            println!(
                "{i:>2}: {:?} triangles, {:?} vertices",
                lods.each_ref().map(count),
                lods.each_ref().map(|m| m.vertices.len())
            );
        }
        for (i, lods) in fleet().iter().enumerate() {
            let counts = lods.each_ref().map(count);
            for m in lods {
                m.validate();
                for t in triangles(m) {
                    assert!(t[0].rgba[3] == t[1].rgba[3] && t[0].rgba[3] == t[2].rgba[3]);
                }
                let slivers = triangles(m)
                    .filter(|t| {
                        let (u, v) = (at(&t[1]) - at(&t[0]), at(&t[2]) - at(&t[0]));
                        u.cross(v).length() < 1e-7
                    })
                    .count();
                assert!(
                    slivers * 200 < m.indices.len() / 3,
                    "{i}: {slivers} slivers"
                );
            }
            let most = match i {
                22 => [22_000, 3_000, 500],
                // Written out, so a raised budget fails here rather than moving with it.
                0 => [48_000, 8_000, 1_000],
                _ => [28_000, 6_000, 800],
            };
            let least = if i == 22 { 250 } else { 300 };
            assert!(counts[2] >= least, "{i}: {counts:?}");
            for (n, limit) in counts.iter().zip(most) {
                assert!(*n <= limit, "{i}: {counts:?}");
            }
        }
    }

    #[test]
    fn islands_respect_their_chart() {
        for (i, isle) in ISLANDS.iter().enumerate() {
            for (lod, m) in fleet()[i].iter().enumerate() {
                let mut top = 0.0f32;
                for v in &m.vertices {
                    let (p, r) = (at(v), Vec2::new(v.pos[0], v.pos[2]).length());
                    top = top.max(p.y);
                    // A hull held at the collision radius must not touch what it sees.
                    let reach = if p.y < -1.2 { 1.17 } else { 1.04 };
                    assert!(r < isle.radius * reach + 0.5, "{i}/{lod}: {p} at {r}");
                }
                let tall = if i == 0 {
                    42.0
                } else {
                    isle.height * 1.3 + 14.0
                };
                assert!(
                    top > isle.height * 0.85 && top < tall,
                    "{i}/{lod}: top {top}"
                );
            }
            let beach = fleet()[i][0]
                .vertices
                .iter()
                .filter(|v| v.rgba[3] == SAND && v.pos[1].abs() < 0.6)
                .count();
            assert!(beach > 12, "{i}: no beach at the waterline ({beach})");
        }
    }

    #[test]
    fn lights_burn_where_promised() {
        let glow = |m: &Mesh, c: Vec3, r: f32| {
            let lit: Vec<Vec3> = m
                .vertices
                .iter()
                .filter(|v| v.rgba[3] == LIGHT && at(v).distance(c) < r)
                .map(at)
                .collect();
            assert!(lit.len() >= 8, "no lamp at {c}");
            let (lo, hi) = lit
                .iter()
                .fold((Vec3::MAX, Vec3::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
            ((lo + hi) * 0.5).distance(c)
        };
        for lod in 0..3 {
            assert!(glow(&fleet()[22][lod], vec3(0.0, 5.0, 0.0), 1.5) < 0.1);
            let reach = if lod == 2 { 3.0 } else { 1.8 };
            assert!(glow(&fleet()[0][lod], beacon(), reach) < 0.6, "lod {lod}");
        }
        // Nothing but its own lantern may stand between the light and the harbour.
        let to = chart::xyz(chart::PORT - ISLANDS[0].pos, 6.0);
        let dir = (to - beacon()).normalize();
        assert_eq!(strike(&fleet()[0][0], beacon() + dir * 4.5, dir), None);
    }

    #[test]
    fn the_dawn_gate_frames_the_sky() {
        let eye = vec3(4.0, 6.2, -5.0) - chart::xyz(ISLANDS[1].pos, 0.0);
        let turn = islands::plan(1).frame();
        for (lod, m) in fleet()[1].iter().enumerate() {
            let clear = [[-6.0, 18.0], [-3.5, 22.0], [-1.0, 26.0], [-3.5, 28.0]]
                .iter()
                .filter(|[x, y]| {
                    let aim = turn.transform_point3(vec3(*x, *y, 0.0));
                    strike(m, eye, (aim - eye).normalize()).is_none()
                })
                .count();
            assert!(
                clear >= 3,
                "lod {lod}: only {clear} of 4 sight lines are open"
            );
            let crown = turn.transform_point3(vec3(-2.0, 38.5, 0.0));
            assert!(
                strike(m, eye, (crown - eye).normalize()).is_some(),
                "lod {lod}: no span"
            );
            // Dry land under the arch: it must never read as a channel.
            let sill = turn.transform_point3(vec3(-3.4, 60.0, 0.0));
            let ground = [20.0, 12.0]
                .iter()
                .filter_map(|y| strike(m, sill.with_y(*y), Vec3::NEG_Y).map(|d| y - d))
                .fold(0.0, f32::max);
            assert!(ground > 2.0, "lod {lod}: sill at {ground}");
        }
    }

    /// A stand-in for bought models: a spire of one surface, as tall as it is wide.
    fn spire(mat: u8, tall: f32) -> Mesh {
        let mut k = Kit::new(0, Affine3A::IDENTITY);
        let p = kit::paint(mat, 120, 110, 90, 0.0);
        k.poly(
            &[
                vec3(-0.5, 0.0, -0.5),
                vec3(0.5, 0.0, -0.5),
                vec3(0.0, tall, 0.0),
            ],
            Vec3::NEG_Z,
            p,
        );
        k.poly(
            &[
                vec3(0.5, 0.0, -0.5),
                vec3(0.0, 0.0, 0.5),
                vec3(0.0, tall, 0.0),
            ],
            Vec3::X,
            p,
        );
        k.poly(
            &[
                vec3(0.0, 0.0, 0.5),
                vec3(-0.5, 0.0, -0.5),
                vec3(0.0, tall, 0.0),
            ],
            Vec3::NEG_X,
            p,
        );
        k.mesh
    }
    fn stock() -> Arc<Stock> {
        let mut s = Stock::default();
        for piece in Piece::ALL {
            let (mat, tall) = match piece {
                Piece::Palm | Piece::Broad | Piece::Bush => (crate::LEAF, 2.0),
                Piece::Rock => (crate::STONE, 0.8),
                _ => (crate::WOOD, 1.0),
            };
            // The far rock is left out: that distance keeps the procedural boulder.
            let far = (piece != Piece::Rock).then(|| spire(mat, tall));
            s.add(
                piece,
                Model::new([Some(spire(mat, tall)), Some(spire(mat, tall)), far]).unwrap(),
            );
        }
        Arc::new(s)
    }

    #[test]
    fn stocked_islands_keep_their_shore_and_budget() {
        let stock = stock();
        for i in [0, 4, 9] {
            for lod in 0..3 {
                let m = island_with(i, lod, Some(&stock));
                m.validate();
                assert!(m.indices.len() / 3 <= stocked_budget(i, lod), "{i}/{lod}");
                for t in triangles(&m) {
                    assert!(t[0].rgba[3] == t[1].rgba[3] && t[0].rgba[3] == t[2].rgba[3]);
                }
                let isle = ISLANDS[i];
                for v in &m.vertices {
                    let (p, r) = (at(v), Vec2::new(v.pos[0], v.pos[2]).length());
                    let reach = if p.y < -1.2 { 1.17 } else { 1.04 };
                    assert!(r < isle.radius * reach + 0.5, "{i}/{lod}: {p} at {r}");
                }
                // Only the dressing changes: the same terrain and landmarks come first.
                let bare = &fleet()[i][lod as usize];
                assert_ne!(
                    m.indices.len(),
                    bare.indices.len(),
                    "{i}/{lod}: nothing was stocked"
                );
            }
        }
        let a = island_with(4, 1, Some(&stock));
        let b = island_with(4, 1, Some(&stock));
        assert_eq!(a.indices, b.indices);
        // An empty stock builds the procedural island.
        let none = island_with(4, 1, Some(&Arc::new(Stock::default())));
        assert_eq!(none.indices, fleet()[4][1].indices);
    }

    #[test]
    fn building_is_repeatable() {
        let bytes = |m: &Mesh| bytemuck::cast_slice::<_, u8>(&m.vertices).to_vec();
        for i in [0, 4] {
            let again = island(i, 1);
            assert_eq!(bytes(&again), bytes(&fleet()[i][1]));
            assert_eq!(again.indices, fleet()[i][1].indices);
        }
    }

    /// Contact sheets for art review:
    /// `$env:COAST_PREVIEW='dir'; cargo test -p atelier coast::tests::sheets -- --ignored`
    #[test]
    #[ignore = "writes images"]
    fn sheets() {
        let dir = std::env::var("COAST_PREVIEW").expect("set COAST_PREVIEW to a directory");
        preview::sheets(std::path::Path::new(&dir), fleet());
    }
}
