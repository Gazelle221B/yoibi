//! Procedural hard-surface, marine and terrain art. Local positions are metres.
use bytemuck::{Pod, Zeroable};
use glam::Vec3;
pub mod coast;
pub mod ship;
/// Surface ID is an unmodified byte, RGB is sRGB, normal is snorm8.
/// attr=[u,v,emissive intensity]. For SAIL uv=sheet's horizontal, height fraction from top.
/// For FLAGS uv.x along fly grows 0..1. LIGHT markers take instance intensity.
pub const WOOD: u8 = 0;
pub const PAINT: u8 = 1;
pub const BRASS: u8 = 2;
pub const IRON: u8 = 3;
pub const ROPE: u8 = 4;
pub const SAIL: u8 = 5;
pub const FLAG: u8 = 6;
pub const LIGHT: u8 = 7;
pub const STONE: u8 = 8;
pub const LEAF: u8 = 9;
pub const SAND: u8 = 10;
pub const GLASS: u8 = 11;
pub const CLOTH: u8 = 12;
pub const FOAM: u8 = 13;
/// Cargo lanterns 1..4 use 14..17 and light up as cargo is collected.
pub const CARGO: u8 = 14;
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [i8; 4],
    pub rgba: [u8; 4],
    pub attr: [f32; 3],
}
impl Vertex {
    pub fn new(p: Vec3, n: Vec3, rgb: [u8; 3], mat: u8, uv: [f32; 2], emission: f32) -> Self {
        let n = n.try_normalize().unwrap_or(Vec3::Y) * 127.;
        Self {
            pos: p.to_array(),
            normal: [n.x.round() as i8, n.y.round() as i8, n.z.round() as i8, 0],
            rgba: [rgb[0], rgb[1], rgb[2], mat],
            attr: [uv[0], uv[1], emission],
        }
    }
}
#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}
impl Mesh {
    pub fn vertex(&mut self, v: Vertex) -> u32 {
        let i = self.vertices.len() as u32;
        self.vertices.push(v);
        i
    }
    pub fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.indices.extend_from_slice(&[a, b, c]);
    }
    pub fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.indices.extend_from_slice(&[a, b, c, a, c, d]);
    }
    pub fn validate(&self) {
        assert!(
            !self.vertices.is_empty()
                && !self.indices.is_empty()
                && self.indices.len().is_multiple_of(3)
        );
        assert!(self.vertices.iter().all(|v| {
            v.pos.iter().chain(v.attr.iter()).all(|a| a.is_finite())
                && v.rgba[3] <= 17
                && v.normal[0..3]
                    .iter()
                    .map(|a| (*a as i32).pow(2))
                    .sum::<i32>()
                    > 15400
        }));
        assert!(
            self.indices
                .iter()
                .all(|i| (*i as usize) < self.vertices.len())
        );
    }
}
