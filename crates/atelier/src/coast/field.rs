//! Signed terrain volume. Cliffs, arches and ledges are sculpted from a few
//! large masses, then weathered by bedding planes, joints and noise. Trees and
//! buildings are placed against this field, so every LOD agrees on positions.
use super::grain::{cells, noise, ramp, rgb, smax, smin, unit};
use crate::{LEAF, SAND, STONE};
use glam::{Vec2, Vec3, Vec3Swizzles, Vec4, Vec4Swizzles, vec2, vec3};

/// A stratified column: foot to crown, optionally thinned into a fin.
pub struct Mass {
    foot: Vec2,
    crown: Vec2,
    r: [f32; 2],
    y: [f32; 2],
    curve: f32,
    thin: f32,
    spin: Vec2,
    blend: f32,
}

impl Mass {
    /// `curve` below one gives a concave, volcanic flank; above one a bluff.
    pub fn curve(&mut self, curve: f32) -> &mut Self {
        self.curve = curve;
        self
    }
    pub fn lean(&mut self, x: f32, z: f32) -> &mut Self {
        self.crown += vec2(x, z);
        self
    }
    /// Squeeze across the axis that `angle` turns away from local X.
    pub fn fin(&mut self, thin: f32, angle: f32) -> &mut Self {
        self.thin = thin;
        self.spin = Vec2::from_angle(angle);
        self
    }
    fn distance(&self, p: Vec3) -> f32 {
        let t = ((p.y - self.y[0]) / (self.y[1] - self.y[0])).clamp(0.0, 1.0);
        let mut q = p.xz() - self.foot.lerp(self.crown, t * (0.6 + 0.4 * t));
        q = vec2(q.dot(self.spin), q.perp_dot(self.spin) * self.thin);
        let swell = if self.curve == 1.0 {
            t
        } else {
            t.powf(self.curve)
        };
        let reach = self.r[0] + (self.r[1] - self.r[0]) * swell;
        let out = q.length();
        let side = (out - reach) * 0.84 / self.thin.sqrt();
        let top = p.y - self.y[1] + (out / reach).min(1.3).powi(2) * reach * 0.1;
        smax(side, top.max(self.y[0] - p.y), 1.4)
    }
}

struct Hole {
    at: Vec3,
    r: Vec3,
}

/// Straight cut-and-fill for a stairway.
pub struct Flight {
    pub a: Vec3,
    pub b: Vec3,
    pub half: f32,
}

pub struct Field {
    pub seed: u32,
    pub radius: f32,
    pub height: f32,
    /// Feature scale: one on a 40 m island.
    pub scale: f32,
    pub soil: f32,
    pub beach: f32,
    pub rough: f32,
    /// Depth of all weathering; lowered when extracting far silhouettes.
    pub relief: f32,
    /// Strength of horizontal bedding and of vertical columnar joints.
    pub bedding: f32,
    pub joints: f32,
    pub palette: [Vec3; 3],
    pub meadow: [Vec3; 2],
    pub flights: Vec<Flight>,
    /// Level building plots: centre at ground height, radius in w.
    pub plots: Vec<Vec4>,
    /// Bearing, half width and depth of bays, all relative.
    pub bays: Vec<[f32; 3]>,
    pub lagoon: f32,
    masses: Vec<Mass>,
    spines: Vec<(Vec<Vec4>, f32)>,
    holes: Vec<Hole>,
}

impl Field {
    pub fn new(seed: u32, radius: f32, height: f32) -> Self {
        Self {
            seed,
            radius,
            height,
            scale: (radius / 40.0).clamp(0.65, 2.4),
            soil: 4.0,
            beach: radius * 0.14,
            rough: 1.0,
            relief: 1.0,
            bedding: 1.0,
            joints: 0.0,
            palette: [rgb(92, 86, 90), rgb(134, 116, 106), rgb(178, 152, 126)],
            meadow: [rgb(78, 108, 58), rgb(140, 142, 72)],
            flights: vec![],
            plots: vec![],
            bays: vec![],
            lagoon: 0.0,
            masses: vec![],
            spines: vec![],
            holes: vec![],
        }
    }

    /// Positions and radii in island radii, top in island heights.
    pub fn mass(&mut self, x: f32, z: f32, r0: f32, r1: f32, top: f32) -> &mut Mass {
        self.slab(x, z, r0, r1, -8.0 / self.height, top)
    }
    pub fn slab(&mut self, x: f32, z: f32, r0: f32, r1: f32, y0: f32, y1: f32) -> &mut Mass {
        let at = vec2(x, z) * self.radius;
        self.masses.push(Mass {
            foot: at,
            crown: at,
            r: [r0 * self.radius, r1 * self.radius],
            y: [y0 * self.height, y1 * self.height],
            curve: 1.0,
            thin: 1.0,
            spin: Vec2::X,
            blend: 2.2 * self.scale,
        });
        self.masses.last_mut().unwrap()
    }
    /// A rounded limb through [x, y, z, radius] in relative units.
    pub fn spine(&mut self, points: &[[f32; 4]], blend: f32) {
        let (r, h) = (self.radius, self.height);
        self.spines.push((
            points
                .iter()
                .map(|[x, y, z, w]| Vec4::new(x * r, y * h, z * r, w * r))
                .collect(),
            blend * self.scale,
        ));
    }
    pub fn hole(&mut self, at: [f32; 3], r: [f32; 3]) {
        let s = vec3(self.radius, self.height, self.radius);
        self.holes.push(Hole {
            at: Vec3::from(at) * s,
            r: Vec3::from(r) * s,
        });
    }
    /// Level ground for a building, in metres.
    pub fn plot(&mut self, x: f32, y: f32, z: f32, r: f32) -> Vec3 {
        self.plots.push(Vec4::new(x, y, z, r));
        vec3(x, y, z)
    }
    pub fn flight(&mut self, a: Vec3, b: Vec3, half: f32) {
        self.flights.push(Flight { a, b, half });
    }

    pub fn shore(&self, angle: f32) -> f32 {
        let d = Vec2::from_angle(angle);
        let s = self.seed as f32 * 3.7;
        let wobble = noise(vec3(d.x * 1.6, s, d.y * 1.6)) * 0.045
            + noise(vec3(d.x * 5.0, s + 9.0, d.y * 5.0)) * 0.018;
        let mut r = 0.885 + wobble;
        for [bearing, width, depth] in &self.bays {
            r -= depth * ramp(*width, 0.0, chart::wrap(angle - bearing).abs());
        }
        r * self.radius
    }

    /// Sand and soil apron, as height above the waterline.
    fn apron(&self, p: Vec2) -> f32 {
        let r = p.length();
        let inland = self.shore(p.x.atan2(p.y)) - r;
        let mut h = if inland < 0.0 {
            // A wading shelf inside the collision radius, then a quick drop.
            (inland * 0.24).max(-1.5) + (self.radius + 0.6 - r).min(0.0) * 1.7
        } else {
            let dunes = noise(vec3(p.x, 3.0, p.y) * 0.075 / self.scale);
            inland.min(self.beach) * 0.13
                + self.soil
                    * ramp(self.beach * 0.75, self.beach + self.radius * 0.28, inland)
                    * (0.85 + 0.4 * dunes)
                + 0.22 * noise(vec3(p.x, 7.0, p.y) * 0.34) * ramp(0.0, 3.0, inland)
        };
        if self.lagoon > 0.0 {
            let basin = self.lagoon * self.radius;
            h += (-2.6 - h) * ramp(basin, basin * 0.62, r + noise(p.extend(5.0) * 0.12) * 2.0);
        }
        h
    }

    /// Hardness of the local bedding plane (-1..1), its overhanging lip, and thickness.
    fn bed(&self, p: Vec3) -> (f32, f32, f32) {
        let thick = (self.height * 0.06).clamp(2.1, 6.2);
        let drift = noise(p * vec3(0.03, 0.012, 0.03) / self.scale) * 1.6;
        let s = (p.y + p.x * 0.07 - p.z * 0.04) / thick + drift + 40.0;
        let i = s.floor();
        let at = |i: f32| unit(i as u32 ^ self.seed.wrapping_mul(977)) * 2.0 - 1.0;
        let f = s - i;
        let edge = ramp(0.86, 1.0, f);
        let lip = (f * (1.0 - edge) - 0.42) * 0.8;
        (at(i) + (at(i + 1.0) - at(i)) * edge, lip, thick)
    }

    pub fn at(&self, p: Vec3) -> f32 {
        let s = self.scale;
        let f = p * 0.047 / s;
        let o = self.seed as f32 * 1.37;
        let q = p + vec3(
            noise(f + vec3(o, 0.0, 0.0)),
            0.35 * noise(f * 1.3 + vec3(0.0, o, 5.0)),
            noise(f + vec3(3.0, 11.0, o)),
        ) * (3.0 * s * self.rough);
        let mut d = 1e5f32;
        for m in &self.masses {
            d = smin(d, m.distance(q), m.blend);
        }
        for (line, blend) in &self.spines {
            let mut near = 1e5f32;
            for w in line.windows(2) {
                let (a, b) = (w[0].xyz(), w[1].xyz());
                let ab = b - a;
                let t = ((q - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
                near = near.min(q.distance(a + ab * t) - (w[0].w + (w[1].w - w[0].w) * t));
            }
            d = smin(d, near, *blend);
        }
        for h in &self.holes {
            let v = (q - h.at) / h.r;
            d = smax(d, (1.0 - v.length()) * h.r.min_element(), 1.6 * s);
        }
        if d.abs() < 7.0 * s {
            let (layer, lip, thick) = self.bed(p);
            let mut cut = (layer + lip) * thick * 0.27 * self.bedding;
            // Buttresses and gullies run down the face, fractures across it.
            let g = noise(p * vec3(0.16, 0.035, 0.16) / s + Vec3::splat(o));
            cut += (0.5 - g.abs() * 1.5) * 1.5 * s * self.rough;
            cut += noise(p * vec3(0.42, 0.62, 0.42) / s.sqrt()) * 0.42 * s * self.rough;
            if self.joints > 0.0 {
                let (gap, id) = cells(p.xz() / (2.6 * s), self.seed);
                let lift = unit(id ^ 5) - 0.45;
                cut -= (0.5 - (gap * 2.2).min(1.0) + lift * 0.7) * 1.15 * s * self.joints;
            }
            d -= cut * self.relief;
        }
        d = smax(d, p.xz().length() - self.radius * 0.955, 2.0 * s);
        // Blends only act within their width, so distant terms are left out. The
        // apron never rises above this crest; plots and stairs reach 3 m sideways.
        let crest = self.beach * 0.13 + self.soil * 1.25 + 0.22;
        if (p.y - crest) * 0.86 < d + 1.3 * s + 0.01 {
            d = smin(d, (p.y - self.apron(p.xz())) * 0.86, 1.3 * s);
        }
        let idle = |gap: f32, d: f32| gap > d + 3.9 && gap > 0.6 - d;
        for plot in &self.plots {
            let r = p.xz().distance(vec2(plot.x, plot.z)) - plot.w;
            if idle(r, d) {
                continue;
            }
            let y = p.y - plot.y;
            // Footings reach a storey or two down, never through an arch to the sea.
            let deep = y.max(-y - 2.0 - plot.w * 1.1);
            d = smin(d, smax(r - (-y * 0.35).clamp(0.0, 3.0), deep, 0.5), 0.8);
            d = smax(d, -smax(smax(r, 0.0 - y, 0.5), y - 7.0, 0.5), 0.5);
        }
        for w in &self.flights {
            let (a, b) = (w.a.xz(), w.b.xz());
            let (run, v) = (b - a, p.xz() - a);
            let t = v.dot(run) / run.length_squared();
            let end = ((t - 0.5).abs() - 0.5) * run.length();
            let off = (v - run * t).length() - w.half;
            if idle(off.max(end), d) {
                continue;
            }
            let y = p.y - (w.a.y + (w.b.y - w.a.y) * t.clamp(0.0, 1.0));
            let wall = smax(off, end, 0.6);
            d = smin(
                d,
                smax(wall - (-y * 0.3).clamp(0.0, 2.0), y * 0.85, 0.5),
                0.8,
            );
            d = smax(d, -smax(smax(wall, -y * 0.85, 0.5), y - 5.0, 0.5), 0.5);
        }
        d
    }

    pub fn gradient(&self, p: Vec3, e: f32) -> Vec3 {
        let k = [
            vec3(1.0, -1.0, -1.0),
            vec3(-1.0, -1.0, 1.0),
            vec3(-1.0, 1.0, -1.0),
            Vec3::ONE,
        ];
        k.into_iter().map(|k| k * self.at(p + k * e)).sum::<Vec3>() / (4.0 * e)
    }

    /// First surface below (x, from, z), with its normal.
    pub fn drop(&self, x: f32, z: f32, from: f32) -> Option<(Vec3, Vec3)> {
        let mut p = vec3(x, from, z);
        let mut d = self.at(p);
        if d < 0.3 {
            return None;
        }
        while p.y > -3.0 {
            p.y -= (d * 0.7).max(0.06);
            d = self.at(p);
            if d < 0.03 {
                let n = self.gradient(p, 0.5).normalize_or(Vec3::Y);
                return Some((p, n));
            }
        }
        None
    }
    /// Ground height seen from above, or the waterline.
    pub fn ground(&self, x: f32, z: f32) -> Vec3 {
        self.drop(x, z, self.height * 1.3)
            .map_or(vec3(x, 0.0, z), |(p, _)| p)
    }

    /// Distance to the nearest plot or stair, in plan.
    pub fn clearance(&self, p: Vec2) -> f32 {
        let plots = self.plots.iter().map(|w| p.distance(vec2(w.x, w.z)) - w.w);
        let stairs = self.flights.iter().map(|w| {
            let (a, run) = (w.a.xz(), w.b.xz() - w.a.xz());
            let t = ((p - a).dot(run) / run.length_squared()).clamp(0.0, 1.0);
            p.distance(a + run * t) - w.half
        });
        plots.chain(stairs).fold(1e5, f32::min)
    }

    /// Whether the apron shows here, how high its dunes climb, and how well turf holds.
    fn zone(&self, p: Vec3, n: Vec3, broad: f32, fine: f32) -> (bool, f32, f32) {
        (
            n.y > 0.72 && (p.y - self.apron(p.xz())).abs() < 0.9,
            2.5 + broad * 1.1,
            ramp(0.6, 0.82, n.y + fine * 0.05) * ramp(1.8, 3.2, p.y + broad),
        )
    }
    /// The material `paint` would choose.
    pub fn cover(&self, p: Vec3, n: Vec3) -> u8 {
        let broad = noise(p * 0.085 + Vec3::splat(self.seed as f32));
        let (shore, dune, turf) = self.zone(p, n, broad, noise(p * 0.55));
        match (shore && p.y < dune, turf > 0.5) {
            (true, _) => SAND,
            (_, true) => LEAF,
            _ => STONE,
        }
    }

    /// Surface material and sRGB paint for a point with this normal.
    pub fn paint(&self, p: Vec3, n: Vec3) -> (u8, Vec3) {
        let broad = noise(p * 0.085 + Vec3::splat(self.seed as f32));
        let fine = noise(p * 0.55);
        let (layer, lip, _) = self.bed(p);
        let mut tone = layer * 0.5 + 0.5 + lip * 0.25;
        if self.joints > 0.0 {
            let (_, id) = cells(p.xz() / (2.6 * self.scale), self.seed);
            tone = tone * 0.35 + unit(id ^ 91) * 0.65;
        }
        let [dark, mid, pale] = self.palette;
        let mut rock = dark
            .lerp(mid, ramp(0.1, 0.55, tone + broad * 0.22))
            .lerp(pale, ramp(0.62, 1.0, tone + broad * 0.2 + n.y * 0.12))
            * (1.0 + fine * 0.09);
        // Rust weeping from bedding planes, moss and lichen on anything damp and level.
        rock = rock.lerp(
            rgb(146, 88, 58),
            0.4 * ramp(0.35, 0.75, noise(p * vec3(0.3, 0.07, 0.3))),
        );
        // Damp and soil gather wherever the rock folds in on itself.
        let reach = 1.5 * self.scale;
        let fold = ramp(0.9, 0.35, self.at(p + n * reach) / reach);
        rock = rock.lerp(rock * vec3(0.66, 0.72, 0.72), fold * 0.6);
        let moss = ramp(0.2, 0.72, n.y + broad * 0.35) * ramp(2.5, 8.0, p.y);
        rock = rock.lerp(rgb(96, 112, 62), moss * 0.62);
        let tide = p.y + fine * 0.5;
        rock = rock.lerp(
            rgb(196, 186, 162),
            0.28 * ramp(1.3, 1.8, tide) * ramp(3.0, 2.1, tide),
        );
        rock = rock.lerp(rock * 0.58 + rgb(8, 20, 18), ramp(1.6, 0.5, tide));

        let grass = self.meadow[0]
            .lerp(self.meadow[1], ramp(-0.45, 0.6, broad + fine * 0.35))
            .lerp(
                rgb(172, 152, 88),
                0.5 * ramp(0.3, 0.8, noise(p * 0.19 + Vec3::splat(8.0))),
            )
            * (1.0 + fine * 0.07);
        let (shore, dune, turf) = self.zone(p, n, broad, fine);
        let dry = rgb(232, 206, 162).lerp(rgb(222, 178, 140), 0.5 + 0.5 * broad);
        let sand =
            rgb(148, 120, 96).lerp(dry, ramp(0.25, 1.25, p.y + fine * 0.2)) * (1.0 + 0.05 * fine);
        if shore && p.y < dune {
            return (SAND, sand.lerp(grass, 0.6 * ramp(dune - 0.9, dune, p.y)));
        }
        if turf > 0.5 {
            let edge = if shore {
                ramp(dune + 1.4, dune, p.y)
            } else {
                0.0
            };
            let c = rock
                .lerp(grass, ramp(0.35, 0.9, turf))
                .lerp(sand, edge * 0.45);
            return (LEAF, c);
        }
        (STONE, rock.lerp(grass, turf * 0.7))
    }
}
