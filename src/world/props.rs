//! Island props from the optional pak, in place of some procedural ones.
//!
//! The pak may carry `prop/<piece>-<variant>-<lod>.mesh` for the pieces of
//! [`atelier::coast::Piece`] (palms, jungle trees, bushes, shore rocks, barrels, crates, the
//! dockside crane and moored boats), in the same format as the ships (see [`super::hulls`]) with
//! the header's optional fields left empty. Each model stands on its origin with +Y up. An island
//! places them where it would build the procedural prop, fitted to the same size, so the terrain,
//! the coastline and everything that sails or collides is the same with or without the pak. A
//! model may leave out a distance, which then keeps the procedural prop.
use super::hulls;
use atelier::coast::{Model, Piece, Stock};
use atelier::{BRASS, CLOTH, GLASS, IRON, LEAF, LIGHT, Mesh, PAINT, ROPE, SAND, STONE, WOOD};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Variants of one piece the game will read.
pub const MOST_VARIANTS: u32 = 8;

/// The piece, variant and distance an entry name stands for.
pub fn slot(name: &str) -> Option<(Piece, u32, u8)> {
    let rest = name.strip_prefix("prop/")?.strip_suffix(".mesh")?;
    let mut parts = rest.split('-');
    let (piece, variant, lod) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    let piece = Piece::from_name(piece)?;
    let variant: u32 = variant
        .parse()
        .ok()
        .filter(|v| (1..=MOST_VARIANTS).contains(v))?;
    let lod: u8 = lod.parse().ok().filter(|l| *l < 3)?;
    (rest.len() < 40).then_some((piece, variant, lod))
}

/// Checks what a prop of this piece may hold beyond the mesh format: only trees and bushes sway.
fn sound(piece: Piece, mesh: &Mesh) -> Result<(), String> {
    // Every vertex is used, so a prop's size follows its triangle budget.
    if mesh.vertices.len() > mesh.indices.len() {
        return Err("more vertices than indices".into());
    }
    // Sails, flags, foam and cargo lanterns move or light in the ship shader; a prop may not use them.
    const SURFACES: [u8; 11] = [
        WOOD, PAINT, BRASS, IRON, ROPE, LIGHT, STONE, LEAF, SAND, GLASS, CLOTH,
    ];
    if let Some(v) = mesh
        .vertices
        .iter()
        .find(|v| !SURFACES.contains(&v.rgba[3]))
    {
        return Err(format!("surface {} is not for props", v.rgba[3]));
    }
    let leafy = matches!(piece, Piece::Palm | Piece::Broad | Piece::Bush);
    if !leafy && mesh.vertices.iter().any(|v| v.rgba[3] == LEAF) {
        return Err("leaves on a prop that does not sway".into());
    }
    // A surface per triangle, as the island shader expects.
    let mixed = mesh.indices.as_chunks::<3>().0.iter().any(|t| {
        let m = t.map(|i| mesh.vertices[i as usize].rgba[3]);
        m[0] != m[1] || m[0] != m[2]
    });
    if mixed {
        return Err("a triangle with more than one surface".into());
    }
    Ok(())
}

/// The stock of props in a pak, and the reasons for any entry refused.
pub fn unpack(bytes: &[u8]) -> Result<(Option<Arc<Stock>>, Vec<String>), String> {
    let pak = pak::Pak::parse(bytes)?;
    let mut refused = Vec::new();
    let mut found: BTreeMap<(usize, u32), [Option<Mesh>; 3]> = BTreeMap::new();
    for entry in pak.entries() {
        let Some((piece, variant, lod)) = slot(&entry.name) else {
            continue;
        };
        let read = pak
            .read(entry)
            .and_then(|bytes| hulls::parse(&bytes, piece.budget(lod), false))
            .and_then(|hull| sound(piece, &hull.mesh).map(|_| hull.mesh));
        match read {
            Ok(mesh) => {
                let index = Piece::ALL.iter().position(|p| *p == piece).unwrap();
                found.entry((index, variant)).or_default()[lod as usize] = Some(mesh);
            }
            Err(e) => refused.push(format!("{}: {e}", entry.name)),
        }
    }
    let mut stock = Stock::default();
    for ((index, _), lods) in found {
        if let Some(model) = Model::new(lods) {
            stock.add(Piece::ALL[index], model);
        }
    }
    Ok(((!stock.is_empty()).then(|| Arc::new(stock)), refused))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_find_their_pieces() {
        assert_eq!(slot("prop/palm-1-0.mesh"), Some((Piece::Palm, 1, 0)));
        assert_eq!(slot("prop/skiff-8-2.mesh"), Some((Piece::Skiff, 8, 2)));
        for name in [
            "prop/palm-0-0.mesh",
            "prop/palm-9-0.mesh",
            "prop/palm-1-3.mesh",
            "prop/palm-1.mesh",
            "prop/palm-1-0-1.mesh",
            "prop/pine-1-0.mesh",
            "ship/friend-1.mesh",
        ] {
            assert_eq!(slot(name), None, "{name}");
        }
    }

    fn entry(mesh: Mesh) -> Vec<u8> {
        hulls::encode(&hulls::Hull {
            mesh,
            lanterns: None,
            crew: None,
            hoist: None,
            eye: None,
        })
    }

    /// A pyramid of `n` stacked tetrahedra, all of one surface.
    pub(crate) fn pile(mat: u8, n: usize) -> Mesh {
        use atelier::Vertex;
        use glam::Vec3;
        let mut m = Mesh::default();
        for i in 0..n {
            let y = i as f32 * 0.1;
            let c = [
                Vec3::new(-0.5, y, -0.4),
                Vec3::new(0.5, y, -0.4),
                Vec3::new(0., y, 0.5),
                Vec3::new(0., y + 1., 0.),
            ];
            for f in [[0, 2, 1], [0, 1, 3], [1, 2, 3], [2, 0, 3]] {
                let [a, b, d] = f.map(|k| c[k]);
                let n = (b - a).cross(d - a);
                let base = m.vertices.len() as u32;
                for p in [a, b, d] {
                    m.vertices
                        .push(Vertex::new(p, n, [120, 110, 100], mat, [0., p.y], 0.));
                }
                m.indices.extend([base, base + 1, base + 2]);
            }
        }
        m
    }

    #[test]
    fn props_may_not_borrow_ship_surfaces_or_carry_loose_vertices() {
        let flag = pile(atelier::FLAG, 2);
        assert!(sound(Piece::Rock, &flag).unwrap_err().contains("surface"));
        let mut loose = pile(atelier::STONE, 2);
        let v = loose.vertices[0];
        loose.vertices.extend(std::iter::repeat_n(v, 64));
        assert!(sound(Piece::Rock, &loose).unwrap_err().contains("vertices"));
        assert!(sound(Piece::Rock, &pile(atelier::STONE, 2)).is_ok());
    }

    #[test]
    fn a_pak_of_props_becomes_a_stock() {
        let leafy = pile(LEAF, 2);
        let files = [
            ("prop/rock-1-0.mesh", entry(leafy.clone())),
            ("prop/bush-1-1.mesh", entry(leafy)),
            ("prop/barrel-2-0.mesh", entry(pile(atelier::WOOD, 2))),
            ("prop/crane-1-0.mesh", entry(pile(atelier::WOOD, 400))),
        ];
        let named: Vec<(&str, &[u8])> = files.iter().map(|(n, b)| (*n, b.as_slice())).collect();
        let pak = pak::build(&named, 7).unwrap();
        let (stock, refused) = unpack(&pak).unwrap();
        let stock = stock.unwrap();
        assert_eq!(refused.len(), 2, "{refused:?}");
        assert!(refused.iter().any(|r| r.contains("sway")));
        assert!(refused.iter().any(|r| r.contains("budget")));
        assert!(stock.has(Piece::Bush) && stock.has(Piece::Barrel));
        assert!(!stock.has(Piece::Rock) && !stock.has(Piece::Crane));
        let bush = stock.pick(Piece::Bush, 3).unwrap();
        assert!(bush.lods[0].is_none() && bush.lods[1].is_some());
    }
}

/// The private pak (YOIBI_EXTRA_PAK) dresses every island within its budget. The public repo has
/// none.
#[cfg(test)]
#[test]
#[ignore = "needs the private yoibi.pak"]
fn the_private_pak_dresses_every_island_within_its_budget() {
    let bytes = crate::extra::read().expect("set YOIBI_EXTRA_PAK");
    let (stock, refused) = unpack(&bytes).unwrap();
    assert!(refused.is_empty(), "{refused:?}");
    let stock = stock.expect("no props in the pak");
    assert!(
        Piece::ALL.iter().all(|p| stock.has(*p)),
        "{:?}",
        stock.counts()
    );
    let m = super::meshes_with(Some(&bytes));
    let isles = chart::ISLANDS.len();
    for j in 0..isles * 3 {
        let (isle, lod) = (j / 3, (j % 3) as u8);
        let span = &m.spans[8 + j];
        let bare = atelier::coast::island(isle, lod).indices.len() / 3;
        let dressed = atelier::coast::island_with(isle, lod, Some(&stock))
            .indices
            .len()
            / 3;
        println!(
            "island {isle:>2} lod {lod}: {} triangles, dressed {dressed} (procedural {bare}, budget {})",
            span.len() / 3,
            atelier::coast::stocked_budget(isle, lod)
        );
    }
    assert_eq!(
        m.stocked,
        isles * 3,
        "an island fell back to the procedural one"
    );
}
