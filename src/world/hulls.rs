//! Ship meshes from the optional pak, in place of the procedural ones.
//!
//! The pak may carry `ship/flagship.mesh`, `ship/friend-<lod>.mesh` and `ship/enemy-<lod>.mesh`,
//! baked ahead of time into the same 32-byte vertices that [`atelier`] builds. Each one that is
//! present, whole and within its triangle budget replaces its procedural model; any other keeps
//! the procedural one. The game adds its own cargo lanterns and masthead streamer where the header
//! asks for them, and moves the crew to the header's deck.
//!
//! ```text
//! offset size  field, little endian
//!      0    8  magic "YOIBIMSH"
//!      8    4  version (2)
//!     12    4  number of vertices
//!     16    4  number of indices, a multiple of three
//!     20   24  bounds, min xyz and max xyz
//!     44   48  centres of the four cargo lanterns, or NaN for none
//!     92   16  where the procedural wheel (atelier::ship::crew::WHEEL) goes, and the crew's
//!              scale, or NaN to leave the crew where the procedural hull has it
//!    108   12  hoist of the masthead streamer, or NaN for none
//!    120   12  eye of the broadside view, x outboard on the side being aimed, or NaN to keep the
//!              procedural one
//!    132    …  vertices, then u32 indices
//! ```
//!
//! A sail vertex (surface 5) whose third attribute is positive reefs towards that height instead
//! of the procedural rig's three fixed heads; see `shaders/ship.wgsl`. Its colour is not a colour
//! but the livery the shader paints from its uv: red is the pattern (1 red with the sun crest,
//! 2 red, 3 ivory hemmed in red, and 4 to 6 the same in the enemy's colours) and green is fifty
//! times the sail's width over its height, so that the crest stays round.
use atelier::{Mesh, Vertex, ship};
use glam::{Mat4, Vec3};

pub const MAGIC: &[u8; 8] = b"YOIBIMSH";
pub const VERSION: u32 = 2;
const HEADER: usize = 132;
/// Triangles allowed for a model of each distance. The fleet exhibit spends its own budget on
/// whatever the models cost, so these only keep one bought ship from swamping a frame.
pub const BUDGETS: [usize; 4] = [64_000, 12_000, 2_000, 500];
/// Triangles allowed for the four at the flagship's wheel, and for a distant four.
pub const CREW_BUDGETS: [usize; 2] = [16_000, 2_000];
/// The highest bone a body from the pak may hang on: the four's own, not the wheel's.
const LAST_BONE: i8 = 28;
const MOST_VERTICES: usize = 1 << 18;

/// A ship from the pak and what the game is to add to it.
#[derive(Debug)]
pub struct Hull {
    pub mesh: Mesh,
    pub lanterns: Option<[Vec3; 4]>,
    pub crew: Option<(Vec3, f32)>,
    pub hoist: Option<Vec3>,
    pub eye: Option<Vec3>,
}

fn floats<const N: usize>(bytes: &[u8], at: usize) -> [f32; N] {
    std::array::from_fn(|k| {
        f32::from_le_bytes(bytes[at + 4 * k..at + 4 * k + 4].try_into().unwrap())
    })
}
fn point(v: [f32; 3]) -> Option<Vec3> {
    v.iter().all(|x| x.is_finite()).then(|| Vec3::from_array(v))
}

/// Reads one mesh entry. Anything out of shape is refused with a reason. Only crew may carry
/// bones in normal.w.
pub fn parse(bytes: &[u8], budget: usize, bones: bool) -> Result<Hull, String> {
    if bytes.len() < HEADER || &bytes[..8] != MAGIC {
        return Err("not a YOIBI mesh".into());
    }
    let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    if word(8) != VERSION {
        return Err(format!(
            "mesh version {}, this game reads {VERSION}",
            word(8)
        ));
    }
    let (nv, ni) = (word(12) as usize, word(16) as usize);
    if nv == 0 || nv > MOST_VERTICES || ni == 0 || !ni.is_multiple_of(3) {
        return Err(format!("{nv} vertices and {ni} indices"));
    }
    if ni / 3 > budget {
        return Err(format!("{} triangles, the budget is {budget}", ni / 3));
    }
    if bytes.len() != HEADER + nv * 32 + ni * 4 {
        return Err("the mesh is cut short or too long".into());
    }
    let vertices: Vec<Vertex> = bytes[HEADER..HEADER + nv * 32]
        .as_chunks::<32>()
        .0
        .iter()
        .map(|c| bytemuck::pod_read_unaligned(c))
        .collect();
    let indices: Vec<u32> = bytes[HEADER + nv * 32..]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| bytemuck::pod_read_unaligned(c))
        .collect();
    let fit = vertices.iter().all(|v| {
        v.pos
            .iter()
            .chain(&v.attr)
            .all(|a| a.is_finite() && a.abs() < 1000.)
            && v.rgba[3] <= 17
            && (v.normal[3] == 0 || bones && (1..=LAST_BONE).contains(&v.normal[3]))
            && v.normal[..3]
                .iter()
                .map(|a| (*a as i32).pow(2))
                .sum::<i32>()
                > 15400
    });
    if !fit {
        return Err("a vertex is out of range".into());
    }
    if indices.iter().any(|&i| i as usize >= nv) {
        return Err("an index points past the vertices".into());
    }
    let lanterns: [f32; 12] = floats(bytes, 44);
    let lanterns: Option<Vec<Vec3>> = lanterns
        .as_chunks::<3>()
        .0
        .iter()
        .map(|p| point(*p))
        .collect();
    let [x, y, z, scale] = floats(bytes, 92);
    let crew = point([x, y, z]).filter(|_| scale.is_finite() && (0.05..=4.).contains(&scale));
    Ok(Hull {
        mesh: Mesh { vertices, indices },
        lanterns: lanterns.map(|l| [l[0], l[1], l[2], l[3]]),
        crew: crew.map(|c| (c, scale)),
        hoist: point(floats(bytes, 108)),
        eye: point(floats(bytes, 120)),
    })
}

/// Slot of [`super::meshes`] that an entry replaces, and the triangles it may spend.
pub fn slot(name: &str) -> Option<(usize, usize)> {
    match name {
        "crew/company.mesh" => return Some((super::COMPANY, CREW_BUDGETS[0])),
        "crew/watch.mesh" => return Some((super::WATCH, CREW_BUDGETS[1])),
        "crew/enemy-watch.mesh" => return Some((super::ENEMY_WATCH, CREW_BUDGETS[1])),
        _ => {}
    }
    let lod = |rest: &str| {
        let rest = rest.strip_suffix(".mesh")?;
        let lod: u8 = rest.parse().ok()?;
        (lod < 4 && rest.len() == 1).then_some(lod)
    };
    if name == "ship/flagship.mesh" {
        return Some((super::FLAGSHIP, BUDGETS[0]));
    }
    if let Some(rest) = name.strip_prefix("ship/friend-") {
        let lod = lod(rest)?;
        return Some((lod as usize, BUDGETS[lod as usize]));
    }
    let lod = lod(name.strip_prefix("ship/enemy-")?)?;
    Some((4 + lod as usize, BUDGETS[lod as usize]))
}

/// Whether a slot holds crew, whose meshes carry bones.
pub fn is_crew(model: usize) -> bool {
    (super::COMPANY..=super::ENEMY_WATCH).contains(&model)
}

/// The ships and crew found in a pak by slot, and the reasons for any refused.
pub type Unpacked = (Vec<(usize, Hull)>, Vec<String>);

/// Every ship of the pak that this game knows a place for, with the reason for any refused.
pub fn unpack(bytes: &[u8]) -> Result<Unpacked, String> {
    let pak = pak::Pak::parse(bytes)?;
    let (mut found, mut refused) = (Vec::new(), Vec::new());
    for entry in pak.entries() {
        let Some((model, budget)) = slot(&entry.name) else {
            continue;
        };
        match pak
            .read(entry)
            .and_then(|bytes| parse(&bytes, budget, is_crew(model)))
        {
            Ok(hull) => found.push((model, hull)),
            Err(e) => refused.push(format!("{}: {e}", entry.name)),
        }
    }
    Ok((found, refused))
}

/// Joins `part` onto the end of `mesh`.
fn join(mesh: &mut Mesh, part: Mesh) {
    let base = mesh.vertices.len() as u32;
    mesh.indices
        .extend(part.indices.into_iter().map(|i| i + base));
    mesh.vertices.extend(part.vertices);
}

/// The finished model: the pak's hull with the game's lanterns and streamer.
pub fn finish(hull: &Hull, enemy: bool, lod: u8) -> Mesh {
    let mut mesh = hull.mesh.clone();
    if let Some(at) = hull.lanterns {
        // Lanterns keep to the scale of the crew who tend them.
        let size = hull.crew.map_or(1., |(_, scale)| scale);
        join(&mut mesh, ship::lanterns(enemy, lod, at, size));
    }
    if let Some(hoist) = hull.hoist {
        join(&mut mesh, ship::streamer(enemy, lod, hoist));
    }
    mesh
}

/// The four at the flagship's wheel: bodies from the pak, with the game's wheel, linstocks and
/// lanterns on the same bones.
pub fn company(bodies: &Hull) -> Mesh {
    let mut mesh = bodies.mesh.clone();
    join(&mut mesh, ship::crew::fittings());
    mesh
}

/// Moves and scales the procedural crew, who stand around [`ship::crew::WHEEL`], onto a hull whose
/// header puts the wheel at `at`.
pub fn crew(fit: Option<(Vec3, f32)>) -> Mat4 {
    fit.map_or(Mat4::IDENTITY, |(at, scale)| {
        Mat4::from_translation(at)
            * Mat4::from_scale(Vec3::splat(scale))
            * Mat4::from_translation(-ship::crew::WHEEL)
    })
}

/// Writes a mesh entry. The game never needs this; it is the format's one definition, which the
/// tests and the private builder are held to.
pub fn encode(hull: &Hull) -> Vec<u8> {
    let m = &hull.mesh;
    let mut out = MAGIC.to_vec();
    out.extend(VERSION.to_le_bytes());
    out.extend((m.vertices.len() as u32).to_le_bytes());
    out.extend((m.indices.len() as u32).to_le_bytes());
    let (mut min, mut max) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    for v in &m.vertices {
        min = min.min(Vec3::from_array(v.pos));
        max = max.max(Vec3::from_array(v.pos));
    }
    let nan = Vec3::NAN;
    let mut put = |v: &[f32]| v.iter().for_each(|x| out.extend(x.to_le_bytes()));
    put(&min.to_array());
    put(&max.to_array());
    for p in hull.lanterns.unwrap_or([nan; 4]) {
        put(&p.to_array());
    }
    let (at, scale) = hull.crew.unwrap_or((nan, f32::NAN));
    put(&at.extend(scale).to_array());
    put(&hull.hoist.unwrap_or(nan).to_array());
    put(&hull.eye.unwrap_or(nan).to_array());
    out.extend_from_slice(bytemuck::cast_slice(&m.vertices));
    out.extend_from_slice(bytemuck::cast_slice(&m.indices));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hull() -> Hull {
        Hull {
            mesh: ship::ship(false, 2),
            lanterns: Some([Vec3::new(1., 4., 6.); 4]),
            crew: Some((Vec3::new(0., 3., 4.), 0.5)),
            hoist: Some(Vec3::new(0., 10., 0.)),
            eye: Some(Vec3::new(2., 4.5, 4.)),
        }
    }

    #[test]
    fn what_is_encoded_is_read_back() {
        let a = hull();
        let b = parse(&encode(&a), 2_000, false).unwrap();
        assert_eq!(b.mesh.indices, a.mesh.indices);
        assert_eq!(
            bytemuck::cast_slice::<_, u8>(&b.mesh.vertices),
            bytemuck::cast_slice::<_, u8>(&a.mesh.vertices)
        );
        assert_eq!(b.lanterns, a.lanterns);
        assert_eq!(b.crew, a.crew);
        assert_eq!(b.hoist, a.hoist);
        assert_eq!(b.eye, a.eye);
        let bare = Hull {
            lanterns: None,
            crew: None,
            hoist: None,
            eye: None,
            ..hull()
        };
        let c = parse(&encode(&bare), 2_000, false).unwrap();
        assert!(c.lanterns.is_none() && c.crew.is_none() && c.hoist.is_none() && c.eye.is_none());
    }

    #[test]
    fn damage_and_excess_are_refused() {
        let good = encode(&hull());
        assert!(parse(&good, 100, false).unwrap_err().contains("budget"));
        assert!(parse(&good[..good.len() - 1], 2_000, false).is_err());
        assert!(parse(b"YOIBIMSH", 2_000, false).is_err());
        let mut bad = good.clone();
        bad[8] = 1;
        assert!(parse(&bad, 2_000, false).unwrap_err().contains("version"));
        let mut bad = good.clone();
        bad[HEADER + 19] = 18;
        assert!(parse(&bad, 2_000, false).is_err(), "surface past the last");
        let mut bad = good.clone();
        let last = bad.len() - 4;
        bad[last..].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(
            parse(&bad, 2_000, false).is_err(),
            "index past the vertices"
        );
        let mut bad = good;
        bad[HEADER..HEADER + 4].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(parse(&bad, 2_000, false).is_err(), "position not finite");
        let mut boned = encode(&hull());
        boned[HEADER + 15] = 5;
        assert!(parse(&boned, 2_000, false).is_err(), "bones on a ship");
        assert!(parse(&boned, 2_000, true).is_ok(), "bones on the crew");
        boned[HEADER + 15] = 29;
        assert!(parse(&boned, 2_000, true).is_err(), "the wheel's bone");
    }

    #[test]
    fn entries_find_their_models() {
        assert_eq!(
            slot("ship/flagship.mesh"),
            Some((super::super::FLAGSHIP, BUDGETS[0]))
        );
        assert_eq!(slot("ship/friend-0.mesh"), Some((0, BUDGETS[0])));
        assert_eq!(slot("ship/friend-3.mesh"), Some((3, BUDGETS[3])));
        assert_eq!(slot("ship/enemy-2.mesh"), Some((6, BUDGETS[2])));
        assert_eq!(
            slot("crew/company.mesh"),
            Some((super::super::COMPANY, CREW_BUDGETS[0]))
        );
        assert!(is_crew(slot("crew/enemy-watch.mesh").unwrap().0));
        assert!(!is_crew(slot("ship/enemy-0.mesh").unwrap().0));
        for name in [
            "ship/enemy-4.mesh",
            "ship/friend-12.mesh",
            "ship/friend-1",
            "sfx/x-01.ogg",
        ] {
            assert_eq!(slot(name), None, "{name}");
        }
    }

    #[test]
    fn the_crew_keeps_the_wheel_at_its_new_place() {
        let at = Vec3::new(0.2, 3.8, 4.9);
        let m = crew(Some((at, 0.6)));
        assert!(m.transform_point3(ship::crew::WHEEL).distance(at) < 1e-5);
        assert_eq!(crew(None), Mat4::IDENTITY);
    }

    /// The private pak (YOIBI_EXTRA_PAK) brings every ship within its budget. The public repo has none.
    #[test]
    #[ignore = "needs the private yoibi.pak"]
    fn the_private_pak_fits_every_ship_in_its_budget() {
        let bytes = crate::extra::read().expect("set YOIBI_EXTRA_PAK");
        let (found, refused) = unpack(&bytes).unwrap();
        assert!(refused.is_empty(), "{refused:?}");
        let mut slots: Vec<usize> = found.iter().map(|(i, _)| *i).collect();
        slots.sort();
        use super::super::{COMPANY, ENEMY_WATCH, FLAGSHIP, WATCH};
        assert_eq!(
            slots,
            [1, 2, 3, 4, 5, 6, 7, FLAGSHIP, COMPANY, WATCH, ENEMY_WATCH]
        );
    }
}
