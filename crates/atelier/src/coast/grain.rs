//! Deterministic randomness, value noise and blending used by every coastal model.
use glam::{Vec2, Vec3, vec3};

pub fn hash(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

/// Uniform in 0..1 from any integer.
pub fn unit(x: u32) -> f32 {
    (hash(x) >> 8) as f32 / 16_777_216.0
}

#[derive(Clone)]
pub struct Dice(u32);

impl Dice {
    pub fn new(seed: u32) -> Self {
        Self(hash(seed ^ 0x9e37_79b9))
    }
    pub fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9);
        unit(self.0)
    }
    pub fn span(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.unit()
    }
    pub fn seed(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9);
        hash(self.0)
    }
}

/// Smooth value noise in -1..1. Every island costs millions of these, so the
/// eight corners are hashed side by side where the compiler can vectorise them.
pub fn noise(p: Vec3) -> f32 {
    let floor = |v: f32| v as i32 - (v < v as i32 as f32) as i32;
    let (x, y, z) = (floor(p.x), floor(p.y), floor(p.z));
    let f = p - vec3(x as f32, y as f32, z as f32);
    let w = f * f * (Vec3::splat(3.0) - 2.0 * f);
    let pair = |v: i32, prime: u32| {
        let a = (v as u32).wrapping_mul(prime);
        [a, a.wrapping_add(prime)]
    };
    let (x, y, z) = (
        pair(x, 0x8da6_b343),
        pair(y, 0xd816_3841),
        pair(z, 0xcb1a_b31f),
    );
    let corner: [u32; 8] = std::array::from_fn(|i| x[i & 1] ^ y[i >> 1 & 1] ^ z[i >> 2]);
    let v = corner.map(|n| (hash(n) >> 8) as i32 as f32 / 8_388_608.0 - 1.0);
    let row = |i: usize| v[i] + (v[i + 1] - v[i]) * w.x;
    let (a, b, c, d) = (row(0), row(2), row(4), row(6));
    let (e, f) = (a + (b - a) * w.y, c + (d - c) * w.y);
    e + (f - e) * w.z
}

/// Planar cells: distance to the nearest joint (0 at an edge) and the cell's identity.
pub fn cells(p: Vec2, seed: u32) -> (f32, u32) {
    let c = p.floor();
    let (mut near, mut next, mut id) = (9.0f32, 9.0f32, 0);
    for dz in -1..=1 {
        for dx in -1..=1 {
            let (x, z) = (c.x as i32 + dx, c.y as i32 + dz);
            let h = hash(
                (x as u32).wrapping_mul(0x8da6_b343) ^ (z as u32).wrapping_mul(0xcb1a_b31f) ^ seed,
            );
            let site = Vec2::new(
                x as f32 + 0.15 + 0.7 * unit(h),
                z as f32 + 0.15 + 0.7 * unit(h ^ 77),
            );
            let d = site.distance(p);
            if d < near {
                (next, near, id) = (near, d, h);
            } else if d < next {
                next = d;
            }
        }
    }
    (next - near, id)
}

pub fn ramp(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

pub fn smax(a: f32, b: f32, k: f32) -> f32 {
    -smin(-a, -b, k)
}

pub fn rgb(r: u8, g: u8, b: u8) -> Vec3 {
    vec3(r as f32, g as f32, b as f32)
}
