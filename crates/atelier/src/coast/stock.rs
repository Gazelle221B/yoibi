//! Bought models that stand in for some of the procedural props.
//!
//! The game may hand [`super::island_with`] a [`Stock`] of meshes in this crate's vertex format,
//! baked ahead of time from purchased models. Where a prop of a stocked [`Piece`] would be built,
//! the island takes one of its models instead, fitted to the same place and size. Pieces that are
//! not stocked, or a stocked model with no mesh for the distance being built, keep the
//! procedural prop. The terrain, the landmarks, the lighthouse and everything that lights up are
//! always procedural.
use super::kit::Kit;
use crate::Mesh;
use glam::{Affine3A, Quat, Vec3};

/// What a stocked model stands in for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Piece {
    /// Coconut palms. Fitted to the tree's height.
    Palm,
    /// Round-headed jungle trees (not the autumn maples). Fitted to the tree's height.
    Broad,
    /// Undergrowth and low canopy. Fitted to the clump's radius.
    Bush,
    /// Shore boulders. Fitted to the boulder's radius and tinted to the island's own stone.
    Rock,
    /// Barrels on the quay. Fitted to the barrel's radius.
    Barrel,
    /// Crates on the quay. Fitted to the crate's half width.
    Crate,
    /// The dockside derrick. Fitted to its height, arm along +Z.
    Crane,
    /// Moored boats. Fitted to the boat's length along Z.
    Skiff,
}

impl Piece {
    pub const ALL: [Piece; 8] = [
        Piece::Palm,
        Piece::Broad,
        Piece::Bush,
        Piece::Rock,
        Piece::Barrel,
        Piece::Crate,
        Piece::Crane,
        Piece::Skiff,
    ];
    /// The name of the piece in pak entries, `prop/<name>-<variant>-<lod>.mesh`.
    pub fn name(self) -> &'static str {
        match self {
            Piece::Palm => "palm",
            Piece::Broad => "broad",
            Piece::Bush => "bush",
            Piece::Rock => "rock",
            Piece::Barrel => "barrel",
            Piece::Crate => "crate",
            Piece::Crane => "crane",
            Piece::Skiff => "skiff",
        }
    }
    pub fn from_name(name: &str) -> Option<Piece> {
        Piece::ALL.into_iter().find(|p| p.name() == name)
    }
    /// Triangles one model of this piece may spend at each distance. Islands carry dozens of
    /// trees and bushes, so these are far below a ship's.
    pub fn budget(self, lod: u8) -> usize {
        let [near, mid, far] = match self {
            Piece::Palm | Piece::Broad => [900, 220, 48],
            Piece::Bush => [260, 80, 24],
            Piece::Rock => [240, 60, 16],
            Piece::Barrel | Piece::Crate => [160, 40, 12],
            Piece::Crane | Piece::Skiff => [1400, 300, 60],
        };
        [near, mid, far][lod.min(2) as usize]
    }
    fn index(self) -> usize {
        Piece::ALL.iter().position(|p| *p == self).unwrap()
    }
}

/// One bought model at up to three distances, with the bounds of its nearest mesh. Its origin is
/// the middle of its footing, +Y up.
#[derive(Clone, Debug, Default)]
pub struct Model {
    pub lods: [Option<Mesh>; 3],
    pub low: Vec3,
    pub high: Vec3,
}

impl Model {
    /// A model from its meshes. The bounds come from the nearest mesh present.
    pub fn new(lods: [Option<Mesh>; 3]) -> Option<Model> {
        let first = lods.iter().flatten().next()?;
        let (low, high) = first
            .vertices
            .iter()
            .map(|v| Vec3::from(v.pos))
            .fold((Vec3::MAX, Vec3::MIN), |(l, h), p| (l.min(p), h.max(p)));
        (low.cmple(high).all()).then_some(Model { lods, low, high })
    }
    /// Half the larger horizontal extent.
    pub fn reach(&self) -> f32 {
        let e = self.high - self.low;
        (e.x.max(e.z) * 0.5).max(1e-3)
    }
}

/// Every bought model by piece, in variants picked by each prop's seed.
#[derive(Clone, Debug, Default)]
pub struct Stock {
    models: [Vec<Model>; 8],
}

impl Stock {
    pub fn add(&mut self, piece: Piece, model: Model) {
        self.models[piece.index()].push(model);
    }
    pub fn has(&self, piece: Piece) -> bool {
        !self.models[piece.index()].is_empty()
    }
    pub fn is_empty(&self) -> bool {
        self.models.iter().all(Vec::is_empty)
    }
    /// How many models each piece has.
    pub fn counts(&self) -> [usize; 8] {
        std::array::from_fn(|i| self.models[i].len())
    }
    pub fn pick(&self, piece: Piece, seed: u32) -> Option<&Model> {
        let all = &self.models[piece.index()];
        (!all.is_empty()).then(|| &all[super::grain::hash(seed) as usize % all.len()])
    }
}

/// How a model is fitted to the prop it replaces.
pub enum Fit {
    /// Scaled so its top is this high above its footing.
    Height(f32),
    /// Scaled so its larger horizontal half extent is this.
    Reach(f32),
    /// Scaled so its length along Z is this.
    Length(f32),
}

impl Kit {
    /// Builds a stocked model of `piece` at the origin of the current frame, turned by a seeded
    /// angle about +Y when `turn` is set. Says false, building nothing, if there is no model for
    /// this distance, so the caller builds its own. `tint` sees each vertex's position and normal
    /// in the caller's frame and its baked colour, and returns the colour to use.
    pub fn place(
        &mut self,
        piece: Piece,
        seed: u32,
        fit: Fit,
        turn: bool,
        tint: Option<&dyn Fn(Vec3, Vec3, Vec3) -> Vec3>,
    ) -> bool {
        let Some(stock) = self.stock.clone() else {
            return false;
        };
        let Some(model) = stock.pick(piece, seed) else {
            return false;
        };
        let Some(mesh) = &model.lods[self.lod.min(2) as usize] else {
            return false;
        };
        let size = model.high - model.low;
        // A model flat along the measured axis would be stretched without bound: build our own.
        let (want, have) = match fit {
            Fit::Height(h) => (h, model.high.y),
            Fit::Reach(r) => (r, model.reach()),
            Fit::Length(l) => (l, size.z),
        };
        let scale = want / have;
        if !(have >= 0.05 && scale.is_finite() && scale > 0.0 && scale < 1e3) {
            return false;
        }
        let angle = if turn {
            super::grain::unit(seed ^ 0x7e11) * std::f32::consts::TAU
        } else {
            0.0
        };
        let t = Affine3A::from_scale_rotation_translation(
            Vec3::splat(scale),
            Quat::from_rotation_y(angle),
            Vec3::ZERO,
        );
        self.within(t, |k| {
            let base = k.mesh.vertices.len() as u32;
            for v in &mesh.vertices {
                let p = Vec3::from(v.pos);
                let n = Vec3::new(v.normal[0] as f32, v.normal[1] as f32, v.normal[2] as f32);
                let rgb = Vec3::new(v.rgba[0] as f32, v.rgba[1] as f32, v.rgba[2] as f32);
                let c = match tint {
                    Some(f) => f(
                        t.transform_point3(p),
                        t.transform_vector3(n).normalize_or(Vec3::Y),
                        rgb,
                    ),
                    None => rgb,
                };
                k.put(p, n, c, v.rgba[3], [v.attr[0], v.attr[1]], v.attr[2]);
            }
            k.mesh.indices.extend(mesh.indices.iter().map(|i| i + base));
        });
        true
    }
}
