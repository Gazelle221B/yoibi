//! The archipelago's layouts. Each is drawn in its own frame: +Z faces the
//! water most voyages see it from, +X is right as seen from there.
use super::{
    field::Field,
    flora::{Kind, Sprout, pennants, pine, plant, vine},
    grain::{Dice, rgb, unit},
    kit::{Kit, Paint, hang, paint, shift, stand},
    lighthouse,
    stock::{Fit, Piece},
    village::*,
};
use crate::{CLOTH, STONE};
use chart::ISLANDS;
use glam::{Affine3A, Vec2, Vec3, vec2, vec3};
use std::f32::consts::{PI, TAU};

type Prop = Box<dyn Fn(&mut Kit, &Field)>;

struct Basalt {
    at: Vec2,
    r: Vec2,
    height: f32,
    pitch: f32,
}

pub struct Plan {
    pub f: Field,
    /// Terrain triangles at LOD 0.
    pub budget: usize,
    front: Vec2,
    props: Vec<Prop>,
    flora: Vec<(Kind, usize)>,
    rocks: usize,
    basalt: Vec<Basalt>,
}

/// Footing of the harbour light in island 0's own frame.
const TOWER: Vec3 = Vec3::new(8.2, 12.8, -4.6);

const FRONTS: [[f32; 2]; 22] = [
    [0.595, 0.804],
    [-0.614, 0.789],
    [0.96, 0.29],
    [1.0, 0.1],
    [-0.81, 0.58],
    [0.26, 0.96],
    [-0.87, -0.5],
    [0.58, 0.81],
    [-0.5, 0.87],
    [0.2, 0.98],
    [0.71, 0.71],
    [0.7, -0.7],
    [-0.94, -0.34],
    [-0.97, -0.2],
    [0.52, -0.85],
    [0.8, -0.6],
    [-0.84, 0.54],
    [0.95, 0.3],
    [0.6, -0.8],
    [-0.1, -1.0],
    [-0.8, -0.58],
    [-0.2, 0.98],
];

impl Plan {
    pub fn frame(&self) -> Affine3A {
        Affine3A::from_rotation_y(self.front.x.atan2(self.front.y))
    }
    /// Prevailing wind (north-east) in the island's own frame.
    fn wind(&self) -> Vec3 {
        let w = chart::xyz(chart::forward(0.85), 0.0);
        self.frame().inverse().transform_vector3(w)
    }
    fn set(&mut self, at: Vec3, angle: f32, build: impl Fn(&mut Kit) + 'static) {
        self.props.push(Box::new(move |k, _| {
            k.within(stand(at, angle), |k| build(k));
        }));
    }
    fn free(&mut self, build: impl Fn(&mut Kit, &Field) + 'static) {
        self.props.push(Box::new(build));
    }
    /// Cut a stair into the terrain and lay its treads.
    fn climb(&mut self, a: [f32; 3], b: [f32; 3], half: f32) {
        let (a, b) = (Vec3::from(a), Vec3::from(b));
        self.f.flight(a, b, half + 0.5);
        self.free(move |k, _| stairs(k, a, b, half, true));
    }
    fn gate(&mut self, at: [f32; 3], angle: f32, h: f32) {
        self.set(at.into(), angle, move |k| torii(k, h));
    }
    /// Level a plot and build on it.
    fn home(&mut self, at: [f32; 3], angle: f32, o: House) {
        let at = self.f.plot(at[0], at[1], at[2], o.w.max(o.d) + 0.7);
        let seed = self.props.len() as u32 * 31 + self.f.seed;
        self.set(at, angle, move |k| house(k, o, seed));
    }
    fn raise(&mut self, at: [f32; 3], r: f32, angle: f32, build: impl Fn(&mut Kit) + 'static) {
        let at = self.f.plot(at[0], at[1], at[2], r);
        self.set(at, angle, build);
    }
    /// Lamps standing on whatever ground they are given.
    fn lamps(&mut self, spots: &'static [[f32; 3]]) {
        self.free(move |k, f| {
            for [x, z, a] in spots {
                let at = f.ground(*x, *z);
                k.within(stand(at, *a), |k| lamp_post(k, 2.9));
            }
        });
    }
    /// Creepers beneath an overhang spanning two points of the opening.
    fn creepers(&mut self, a: [f32; 3], b: [f32; 3], depth: f32, count: usize) {
        self.free(move |k, f| {
            let mut d = Dice::new(f.seed ^ 0xc4ee);
            for i in 0..k.pick(count, count / 3, 0) {
                let p = Vec3::from(a).lerp(b.into(), d.unit()) + Vec3::Z * d.span(-depth, depth);
                let length = d.span(2.5, 8.0) * f.scale;
                let mut y = p.y;
                while y < f.height * 1.1 && f.at(p.with_y(y)) > 0.12 {
                    y += (f.at(p.with_y(y)) * 0.6).max(0.1);
                }
                if y < f.height * 1.1 {
                    vine(k, p.with_y(y + 0.4), length, i as u32 * 7 + f.seed);
                }
            }
        });
    }
}

const fn home(w: f32, d: f32, storeys: usize, tile: Paint) -> House {
    House {
        w,
        d,
        storeys,
        tile,
        wall: PLASTER,
        chimney: false,
    }
}

pub fn beacon() -> Vec3 {
    let front = Vec2::from(FRONTS[0]);
    let turn = Affine3A::from_rotation_y(front.x.atan2(front.y));
    turn.transform_point3(TOWER + Vec3::Y * lighthouse::FOCUS)
}

pub fn plan(index: usize) -> Plan {
    let isle = ISLANDS[index];
    let mut f = Field::new(index as u32 * 13 + 5, isle.radius, isle.height);
    let mut flora = vec![];
    match isle.style {
        1 => {
            f.palette = [rgb(116, 84, 80), rgb(164, 118, 94), rgb(212, 170, 126)];
            flora.extend([
                (Kind::Pine, 11),
                (Kind::Broad, 5),
                (Kind::Canopy, 26),
                (Kind::Palm, 4),
            ]);
        }
        2 => {
            f.palette = [rgb(98, 94, 98), rgb(138, 124, 114), rgb(182, 160, 134)];
            flora.extend([
                (Kind::Broad, 8),
                (Kind::Canopy, 44),
                (Kind::Pine, 7),
                (Kind::Palm, 4),
            ]);
        }
        3 => {
            f.palette = [rgb(86, 90, 106), rgb(114, 116, 130), rgb(158, 152, 152)];
            f.meadow = [rgb(82, 104, 64), rgb(134, 132, 78)];
            f.joints = 0.8;
            flora.extend([(Kind::Pine, 12), (Kind::Canopy, 26), (Kind::Broad, 3)]);
        }
        4 => {
            f.palette = [rgb(138, 124, 116), rgb(184, 166, 144), rgb(222, 206, 176)];
            f.meadow = [rgb(92, 122, 62), rgb(158, 158, 82)];
            flora.extend([
                (Kind::Palm, 9),
                (Kind::Broad, 4),
                (Kind::Canopy, 24),
                (Kind::Pine, 3),
            ]);
        }
        _ => {
            f.palette = [rgb(116, 106, 108), rgb(158, 140, 128), rgb(206, 182, 154)];
            flora.extend([
                (Kind::Pine, 10),
                (Kind::Palm, 5),
                (Kind::Broad, 4),
                (Kind::Canopy, 14),
            ]);
        }
    }
    flora.extend([(Kind::Bush, 28), (Kind::Grass, 60)]);
    let mut p = Plan {
        f,
        budget: 8000 + (isle.radius - 40.0).max(0.0) as usize * 35,
        front: Vec2::from(FRONTS[index]).normalize(),
        props: vec![],
        flora,
        rocks: 26,
        basalt: vec![],
    };
    match index {
        0 => harbour(&mut p),
        // The dawn gate: a rose arch with a torii standing on its land bridge.
        1 => {
            let f = &mut p.f;
            f.soil = 4.2;
            f.mass(0.52, -0.06, 0.4, 0.25, 0.86);
            f.mass(0.66, 0.2, 0.28, 0.22, 0.44);
            f.mass(0.42, -0.34, 0.32, 0.2, 0.62);
            f.mass(-0.6, -0.02, 0.28, 0.16, 0.6).lean(0.06, 0.0);
            f.mass(-0.66, 0.26, 0.17, 0.11, 0.24);
            f.mass(-0.36, 0.56, 0.1, 0.05, 0.3);
            f.spine(
                &[
                    [-0.56, 0.48, 0.0, 0.15],
                    [-0.43, 0.72, 0.0, 0.125],
                    [-0.2, 0.86, 0.0, 0.105],
                    [0.05, 0.9, 0.0, 0.1],
                    [0.28, 0.85, 0.0, 0.13],
                    [0.48, 0.7, 0.0, 0.2],
                ],
                2.4,
            );
            f.plot(-3.4, 5.4, 2.0, 5.2);
            p.budget = 14000;
            p.climb([-4.2, 1.7, 25.0], [-3.6, 5.4, 7.6], 1.7);
            p.gate([-3.5, 5.4, 4.6], 0.0, 9.0);
            p.gate([-4.2, 1.6, 26.0], 0.0, 5.4);
            p.raise([23.5, 20.0, 9.0], 3.6, -0.5, |k| {
                pavilion(k, 1.7, 3.1, TILE_TEAL)
            });
            p.set(vec3(-7.0, 5.4, 4.0), 0.4, |k| stone_lantern(k, 2.2));
            p.set(vec3(0.2, 5.4, 4.0), -0.4, |k| stone_lantern(k, 2.2));
            p.creepers([-11.0, 22.0, 0.0], [6.0, 22.0, 0.0], 3.0, 16);
        }
        // Leaning shelves climbed by a zigzag of stairs to a three-tier pagoda.
        2 => {
            let f = &mut p.f;
            f.bedding = 1.5;
            f.mass(-0.34, 0.24, 0.52, 0.48, 0.27);
            f.mass(0.1, 0.0, 0.58, 0.52, 0.5);
            f.mass(0.2, -0.22, 0.42, 0.36, 0.76);
            f.mass(0.32, -0.36, 0.25, 0.18, 1.02);
            p.climb([0.0, 1.8, 33.5], [-7.0, 12.4, 20.0], 1.5);
            p.f.plot(-9.0, 12.4, 16.0, 4.5);
            p.climb([-7.0, 12.4, 12.5], [3.0, 23.0, 5.0], 1.4);
            p.gate([-0.2, 1.8, 34.2], 0.2, 6.0);
            p.gate([-7.4, 12.4, 13.4], -0.6, 4.8);
            p.home([-19.0, 12.6, 11.0], 0.2, home(3.2, 2.4, 1, TILE_TEAL));
            p.raise([15.5, 23.0, 10.5], 4.6, 0.1, |k| pagoda(k, 3, 3.1));
            p.creepers([-20.0, 6.0, 27.0], [16.0, 14.0, 22.0], 2.0, 10);
        }
        // Twin horns joined by a lantern bridge.
        3 => {
            let f = &mut p.f;
            f.mass(0.0, 0.0, 0.7, 0.58, 0.18);
            f.mass(-0.3, -0.02, 0.4, 0.07, 1.03)
                .lean(-0.2, -0.04)
                .curve(0.78);
            f.mass(0.36, 0.06, 0.34, 0.07, 0.8)
                .lean(0.14, 0.04)
                .curve(0.78);
            f.mass(-0.05, -0.3, 0.3, 0.12, 0.45);
            f.plot(-10.0, 31.0, 1.0, 2.6);
            f.plot(16.2, 31.0, 4.4, 2.6);
            p.free(|k, _| rope_bridge(k, vec3(-8.2, 31.1, 1.2), vec3(14.6, 31.1, 4.2), 3.4, 0.9));
            p.climb([2.0, 1.8, 47.0], [2.0, 12.0, 31.0], 1.6);
            p.gate([2.0, 1.7, 48.0], 0.0, 7.0);
            p.home([-9.0, 12.2, 25.0], 0.3, home(3.4, 2.5, 1, TILE_INDIGO));
            p.home([12.0, 12.2, 24.0], -0.3, home(2.8, 2.3, 2, TILE_RUST));
            p.basalt = vec![
                cluster(-34.0, 24.0, 13.0, 8.0, 12.0, 2.0),
                cluster(33.0, 26.0, 11.0, 8.0, 15.0, 2.0),
            ];
        }
        // A crescent bay: lantern village, palms and a torii in the shallows.
        4 => {
            let f = &mut p.f;
            f.soil = 2.6;
            f.bays.push([0.0, 1.0, 0.24]);
            f.spine(
                &[
                    [-0.74, 0.16, 0.18, 0.15],
                    [-0.62, 0.45, -0.22, 0.19],
                    [-0.26, 0.72, -0.5, 0.22],
                    [0.2, 0.84, -0.5, 0.2],
                    [0.56, 0.55, -0.28, 0.2],
                    [0.74, 0.24, 0.12, 0.14],
                ],
                3.0,
            );
            for (at, a, o) in [
                ([-18.5, 3.6, 1.0], 0.9, home(3.2, 2.4, 1, TILE_TEAL)),
                ([-11.0, 4.2, -7.0], 0.5, home(3.6, 2.6, 2, TILE_INDIGO)),
                ([0.5, 4.4, -9.5], 0.0, home(4.2, 2.8, 2, TILE_RUST)),
                ([12.0, 4.2, -6.5], -0.5, home(3.4, 2.5, 1, TILE_INDIGO)),
                ([19.5, 3.6, 2.0], -0.9, home(3.0, 2.4, 2, TILE_TEAL)),
                ([-7.0, 3.2, 4.5], 0.2, home(2.6, 2.1, 1, TILE_RUST)),
                ([9.0, 3.2, 5.5], -0.3, home(2.8, 2.1, 1, TILE_TEAL)),
            ] {
                p.home(at, a, o);
            }
            p.gate([-9.0, -0.6, 32.5], 0.15, 9.5);
            p.free(|k, _| pier(k, vec3(6.0, 2.1, 21.0), vec3(7.0, 2.1, 37.5), 1.2));
            p.set(vec3(9.4, 0.15, 33.0), 0.05, |k| skiff(k, 5.6, INDIGO));
            p.set(vec3(3.4, 0.15, 30.0), 0.2, |k| skiff(k, 4.8, VERMILION));
            p.set(vec3(-15.0, 1.6, 20.0), 1.0, |k| {
                skiff(k, 4.8, VERMILION.shade(0.8))
            });
            p.lamps(&[
                [-12.0, 13.0, 0.3],
                [-3.0, 12.0, 0.1],
                [3.5, 14.0, 0.0],
                [13.0, 13.0, -0.4],
            ]);
            p.free(|k, f| {
                let posts = [[-14.0, 8.0], [-4.0, 10.0], [4.0, 9.5], [14.5, 9.0]]
                    .map(|[x, z]| f.ground(x, z) + Vec3::Y * 4.6);
                for w in posts.windows(2) {
                    string(k, w[0], w[1], 5);
                }
                for p in posts {
                    k.rod(
                        p - Vec3::Y * 5.4,
                        p + Vec3::Y * 0.2,
                        0.1,
                        0.07,
                        k.pick(5, 3, 3),
                        TIMBER,
                    );
                }
            });
        }
        // The lone pine: one colossal tree on an overhanging table.
        5 => {
            let f = &mut p.f;
            f.bedding = 1.3;
            f.mass(0.0, 0.0, 0.62, 0.36, 0.7).curve(0.85);
            f.slab(0.02, 0.0, 0.42, 0.5, 0.62, 0.9);
            f.mass(-0.34, 0.36, 0.38, 0.33, 0.2);
            f.mass(0.5, 0.1, 0.22, 0.13, 0.42);
            f.plot(2.0, 48.6, 4.0, 5.0);
            let wind = p.wind();
            p.free(move |k, f| {
                pine(
                    k,
                    f.ground(1.0, -1.0),
                    25.0,
                    (wind + Vec3::X * 0.6).normalize(),
                    15,
                )
            });
            p.gate([-2.6, 48.6, 7.8], -0.1, 5.2);
            p.raise([-15.0, 10.6, 17.0], 3.8, -0.2, |k| {
                pavilion(k, 1.9, 3.2, TILE_INDIGO)
            });
            p.climb([-7.0, 1.7, 36.0], [-12.0, 10.6, 22.5], 1.4);
            p.gate([-6.9, 1.6, 36.8], -0.3, 5.6);
            p.flora = vec![
                (Kind::Pine, 5),
                (Kind::Broad, 7),
                (Kind::Canopy, 44),
                (Kind::Palm, 5),
                (Kind::Bush, 30),
                (Kind::Grass, 60),
            ];
            p.creepers([-18.0, 24.0, 17.0], [18.0, 24.0, 17.0], 3.0, 16);
        }
        // A leviathan's bones across a black reef.
        6 => {
            let f = &mut p.f;
            f.soil = 2.4;
            f.mass(0.42, -0.42, 0.36, 0.2, 1.0);
            f.mass(0.1, -0.55, 0.3, 0.2, 0.55);
            f.mass(-0.62, -0.28, 0.2, 0.12, 0.42);
            p.free(leviathan);
            p.basalt = vec![
                cluster(16.0, -2.0, 7.0, 6.0, 8.0, 1.25),
                cluster(-17.0, -9.0, 6.0, 6.0, 6.0, 1.25),
                cluster(-9.0, 18.0, 6.0, 3.0, 2.4, 1.2),
            ];
            p.flora = vec![
                (Kind::Pine, 4),
                (Kind::Palm, 4),
                (Kind::Canopy, 12),
                (Kind::Bush, 26),
                (Kind::Grass, 90),
            ];
        }
        // A crescent horn curling over a hanging lantern.
        7 => {
            let f = &mut p.f;
            f.bedding = 1.2;
            f.mass(0.08, -0.04, 0.66, 0.5, 0.17);
            f.mass(0.44, -0.12, 0.28, 0.16, 0.36);
            f.spine(
                &[
                    [-0.08, 0.02, 0.0, 0.4],
                    [-0.32, 0.28, 0.0, 0.31],
                    [-0.4, 0.52, 0.0, 0.225],
                    [-0.3, 0.74, 0.0, 0.155],
                    [-0.08, 0.89, 0.0, 0.1],
                    [0.16, 0.95, 0.0, 0.055],
                    [0.27, 0.93, 0.0, 0.025],
                ],
                3.0,
            );
            p.free(|k, f| {
                let top = vec3(0.17, 0.9, 0.0) * vec3(f.radius, f.height, f.radius);
                let low = top - Vec3::Y * f.height * 0.2;
                k.rod(
                    low + Vec3::Y * 2.4,
                    top + Vec3::Y * 2.0,
                    0.09,
                    0.09,
                    3,
                    CORD,
                );
                great_lantern(k, low, 2.0);
            });
            p.climb([8.0, 1.8, 40.0], [8.0, 13.4, 24.0], 1.6);
            p.gate([8.0, 1.7, 41.0], 0.0, 6.8);
            p.home([0.0, 13.4, 17.0], 0.1, home(3.6, 2.6, 2, TILE_RUST));
            p.home([17.0, 13.4, 13.0], -0.3, home(3.0, 2.3, 1, TILE_TEAL));
        }
        // Starfall cape: a raked prow with a broken ring at its tip.
        8 => {
            let f = &mut p.f;
            f.bedding = 1.3;
            f.mass(0.28, -0.2, 0.52, 0.42, 0.36);
            f.spine(
                &[
                    [0.4, 0.28, -0.16, 0.36],
                    [0.12, 0.5, -0.08, 0.29],
                    [-0.2, 0.7, 0.02, 0.2],
                    [-0.54, 0.86, 0.12, 0.12],
                ],
                3.0,
            );
            f.plot(-13.5, 41.0, 2.6, 4.2);
            f.plot(-1.0, 35.0, -0.5, 3.6);
            p.set(vec3(-13.8, 40.4, 2.6), 0.25, |k| {
                ring_gate(k, 4.6, 0.42, [0.5, TAU - 0.35], PLASTER.shade(0.88));
                star(k, vec3(0.0, 4.6, 0.0), 1.5);
            });
            p.climb([-10.0, 41.0, 1.8], [-4.0, 35.0, 0.2], 1.2);
            p.set(vec3(-1.0, 35.0, -0.5), 0.2, |k| {
                pavilion(k, 1.8, 3.1, TILE_INDIGO)
            });
            p.climb([6.0, 1.6, 28.5], [10.0, 14.6, 13.0], 1.3);
            p.gate([5.8, 1.6, 29.2], -0.2, 5.4);
            p.creepers([-16.0, 20.0, 4.0], [-6.0, 16.0, 4.0], 2.6, 10);
        }
        // The needle's eye: a wall pierced twice.
        9 => {
            let f = &mut p.f;
            f.mass(0.0, 0.0, 0.84, 0.62, 0.1);
            f.mass(0.02, 0.0, 0.78, 0.26, 1.0)
                .fin(2.1, 0.06)
                .curve(1.25);
            f.mass(0.62, 0.12, 0.24, 0.12, 0.5);
            f.mass(-0.56, -0.3, 0.26, 0.15, 0.34);
            f.hole([-0.14, 0.2, 0.0], [0.2, 0.24, 1.4]);
            f.hole([0.06, 0.66, 0.0], [0.115, 0.14, 1.4]);
            f.plot(-8.6, 11.0, 7.0, 6.0);
            p.gate([-8.6, 11.0, 8.0], 0.0, 13.0);
            p.climb([-8.6, 1.8, 50.0], [-8.6, 11.0, 14.0], 2.2);
            p.gate([-8.6, 1.7, 51.0], 0.0, 7.5);
            p.creepers([-18.0, 30.0, 0.0], [2.0, 30.0, 0.0], 5.0, 14);
        }
        // Shrine of the calm: the great stair, three gates and a pagoda.
        10 => {
            let f = &mut p.f;
            f.joints = 1.0;
            f.mass(0.0, 0.16, 0.6, 0.54, 0.17);
            f.mass(0.0, -0.14, 0.58, 0.48, 0.37);
            f.mass(-0.24, -0.44, 0.38, 0.12, 1.02).lean(-0.04, 0.0);
            f.mass(0.36, -0.36, 0.34, 0.17, 0.78);
            f.mass(0.04, -0.5, 0.3, 0.2, 0.6);
            p.climb([0.0, 1.7, 41.0], [0.0, 12.0, 25.0], 2.4);
            p.f.plot(0.0, 12.0, 20.0, 5.0);
            p.climb([0.0, 12.0, 16.5], [0.0, 26.0, -0.5], 2.0);
            p.raise([-9.5, 26.0, -5.5], 5.6, 0.2, |k| pagoda(k, 5, 3.5));
            p.raise([8.5, 26.0, -6.0], 6.2, -0.15, |k| hall(k, 5.0, 3.6));
            p.gate([0.0, 1.5, 42.0], 0.0, 11.0);
            p.gate([0.0, 12.0, 19.0], 0.0, 7.6);
            p.gate([0.0, 26.0, -2.0], 0.0, 6.2);
            for (x, z) in [(-4.0, 21.0), (4.0, 21.0), (-4.2, 17.6), (4.2, 17.6)] {
                p.set(vec3(x, 12.0, z), 0.0, |k| stone_lantern(k, 2.3));
            }
            p.basalt = vec![
                cluster(-27.0, 26.0, 11.0, 7.0, 9.0, 1.9),
                cluster(28.0, 24.0, 10.0, 7.0, 11.0, 1.9),
            ];
        }
        // A breached caldera with a shrine islet inside.
        11 => {
            let f = &mut p.f;
            f.lagoon = 0.46;
            f.soil = 3.0;
            f.bays.push([0.0, 0.55, 0.5]);
            let wall: Vec<[f32; 4]> = (0..=12)
                .map(|i| {
                    let t = i as f32 / 12.0;
                    let a = 0.85 + t * (TAU - 1.75);
                    let y =
                        0.18 + 0.66 * (t * PI).sin().max(0.0).powf(0.8) + 0.12 * (t * 11.0).sin();
                    [a.sin() * 0.67, y, a.cos() * 0.67, 0.185]
                })
                .collect();
            f.spine(&wall, 3.0);
            for w in wall.windows(2) {
                let m = [(w[0][0] + w[1][0]) * 0.5, (w[0][2] + w[1][2]) * 0.5];
                f.mass(m[0], m[1], 0.2, 0.15, (w[0][1] + w[1][1]) * 0.5);
            }
            f.mass(0.0, 0.0, 0.16, 0.11, 0.2);
            p.raise([0.0, 8.4, 0.0], 3.4, 0.0, |k| {
                pavilion(k, 1.8, 3.2, TILE_RUST)
            });
            p.gate([0.0, -0.8, 11.0], 0.0, 7.0);
            p.free(|k, _| rope_bridge(k, vec3(-24.5, 13.0, -3.0), vec3(-3.4, 8.6, 0.0), 2.4, 0.8));
            p.f.plot(-26.5, 13.0, -3.2, 2.4);
        }
        // The terraced mountain, red with maples.
        12 => {
            let f = &mut p.f;
            f.bedding = 0.8;
            for (i, (r, y)) in [
                (0.82, 0.08),
                (0.7, 0.2),
                (0.57, 0.35),
                (0.45, 0.51),
                (0.33, 0.68),
                (0.21, 0.85),
                (0.11, 1.02),
            ]
            .into_iter()
            .enumerate()
            {
                let t = i as f32;
                f.mass(
                    0.085 * (t * 1.7).sin() + 0.02 * t,
                    -0.05 - 0.034 * t,
                    r,
                    r * 0.9,
                    y,
                );
            }
            f.mass(-0.62, 0.3, 0.24, 0.14, 0.3);
            p.climb([0.0, 1.8, 79.0], [0.0, 9.2, 67.0], 2.6);
            p.climb([-2.0, 9.2, 62.0], [-9.0, 23.0, 46.5], 2.2);
            p.gate([0.0, 1.7, 80.0], 0.0, 10.0);
            p.gate([-2.0, 9.2, 63.0], 0.3, 7.0);
            p.raise([8.0, 23.2, 47.0], 6.4, 0.1, |k| pagoda(k, 5, 4.6));
            for (x, z, a, n) in [
                (-22.0, 59.0, 0.3, 2),
                (-33.0, 52.0, 0.6, 1),
                (14.0, 62.0, -0.1, 1),
                (25.0, 58.0, -0.4, 2),
                (36.0, 50.0, -0.6, 1),
            ] {
                let tile =
                    [TILE_INDIGO, TILE_RUST, TILE_TEAL][(x as i32).unsigned_abs() as usize % 3];
                p.home([x, 9.2, z], a, home(4.0, 2.9, n, tile));
            }
            p.flora = vec![
                (Kind::Maple, 16),
                (Kind::Pine, 4),
                (Kind::Canopy, 28),
                (Kind::Bush, 8),
                (Kind::Grass, 30),
            ];
        }
        // Three karst towers roped together above a stilt village.
        13 => {
            let f = &mut p.f;
            f.soil = 3.4;
            f.mass(-0.46, 0.08, 0.31, 0.17, 0.82).curve(2.0);
            f.mass(0.04, -0.34, 0.34, 0.16, 1.02).curve(2.2);
            f.mass(0.46, 0.1, 0.28, 0.16, 0.62).curve(2.0);
            f.mass(-0.1, 0.36, 0.14, 0.06, 0.26);
            f.plot(-13.6, 27.0, 7.0, 2.6);
            f.plot(15.4, 27.0, 8.0, 2.6);
            p.free(|k, _| rope_bridge(k, vec3(-12.0, 27.1, 7.0), vec3(13.8, 27.1, 8.0), 4.2, 0.9));
            p.home([2.0, 4.4, 18.0], 0.0, home(3.8, 2.7, 2, TILE_TEAL));
            p.home([-8.0, 4.0, 29.0], 0.4, home(3.2, 2.4, 1, TILE_RUST));
            p.home([13.0, 4.0, 28.0], -0.4, home(3.2, 2.4, 1, TILE_INDIGO));
            p.free(|k, _| pier(k, vec3(3.0, 2.2, 44.0), vec3(3.0, 2.2, 58.0), 1.3));
            p.flora = vec![
                (Kind::Palm, 12),
                (Kind::Canopy, 56),
                (Kind::Broad, 5),
                (Kind::Bush, 26),
                (Kind::Grass, 50),
            ];
            p.creepers([-36.0, 22.0, 24.0], [38.0, 22.0, 24.0], 5.0, 10);
        }
        // The dragon's back: three great plates raked like breaking waves.
        14 => {
            let f = &mut p.f;
            f.spine(
                &[
                    [-0.78, 0.08, 0.1, 0.12],
                    [-0.3, 0.13, 0.0, 0.26],
                    [0.3, 0.16, -0.04, 0.3],
                    [0.7, 0.1, 0.0, 0.18],
                ],
                3.0,
            );
            f.bedding = 0.8;
            for (x, z, r, y) in [
                (-0.54, 0.06, 0.36, 0.44),
                (-0.12, 0.0, 0.54, 0.74),
                (0.38, -0.06, 0.64, 1.08),
            ] {
                f.mass(x, z, r, 0.01, y)
                    .lean(-0.36, 0.0)
                    .fin(2.6, 0.06)
                    .curve(0.95);
            }
            p.climb([-5.0, 1.8, 45.0], [-5.0, 11.0, 24.0], 1.5);
            p.gate([-5.0, 1.7, 45.8], 0.0, 6.6);
            p.home([6.0, 11.0, 16.0], -0.1, home(3.6, 2.6, 1, TILE_RUST));
        }
        // The old volcano.
        15 => {
            let f = &mut p.f;
            f.joints = 0.25;
            f.bedding = 0.7;
            f.palette = [rgb(86, 78, 88), rgb(122, 98, 94), rgb(170, 112, 86)];
            f.rough = 0.65;
            f.mass(0.0, -0.04, 0.95, 0.2, 0.93).curve(0.6);
            f.mass(-0.58, 0.24, 0.28, 0.16, 0.2);
            f.mass(0.52, 0.34, 0.26, 0.15, 0.16);
            f.hole([0.0, 0.96, -0.04], [0.15, 0.13, 0.15]);
            f.hole([0.03, 0.95, 0.13], [0.09, 0.1, 0.15]);
            p.climb([6.0, 1.8, 64.0], [4.0, 12.0, 49.5], 1.8);
            p.gate([6.0, 1.7, 64.0], 0.0, 8.0);
            p.raise([4.0, 12.2, 43.5], 5.4, 0.0, |k| hall(k, 4.2, 3.0));
            p.basalt = vec![
                cluster(-38.0, 42.0, 14.0, 9.0, 10.0, 2.5),
                cluster(40.0, 40.0, 13.0, 9.0, 8.0, 2.5),
            ];
            p.flora = vec![
                (Kind::Pine, 15),
                (Kind::Canopy, 46),
                (Kind::Bush, 20),
                (Kind::Grass, 40),
            ];
        }
        // The elephant: a mountain drinking from the sea.
        16 => {
            let f = &mut p.f;
            f.mass(0.34, -0.06, 0.5, 0.24, 0.97).curve(1.3);
            f.mass(0.52, 0.24, 0.36, 0.25, 0.48);
            f.mass(0.2, -0.34, 0.36, 0.2, 0.6);
            f.spine(
                &[
                    [0.2, 0.74, 0.0, 0.2],
                    [-0.08, 0.78, 0.02, 0.14],
                    [-0.34, 0.68, 0.04, 0.115],
                    [-0.53, 0.46, 0.05, 0.1],
                    [-0.62, 0.2, 0.05, 0.11],
                    [-0.65, -0.06, 0.05, 0.15],
                ],
                3.0,
            );
            f.plot(-16.0, 7.0, 10.0, 8.0);
            p.gate([-16.0, 7.0, 11.0], 0.0, 14.0);
            p.climb([-16.0, 1.8, 66.0], [-16.0, 7.0, 19.0], 2.2);
            p.raise([38.0, 50.0, 27.0], 5.2, -0.5, |k| pagoda(k, 3, 3.8));
            p.creepers([-40.0, 44.0, 3.0], [-6.0, 60.0, 2.0], 6.0, 18);
        }
        // A stepped temple drowned in jungle between two cliffs.
        17 => {
            let f = &mut p.f;
            f.mass(0.0, -0.06, 0.74, 0.66, 0.29);
            f.mass(-0.52, -0.36, 0.32, 0.17, 1.02).curve(1.6);
            f.mass(0.54, -0.4, 0.28, 0.14, 0.8).curve(1.6);
            f.mass(0.1, -0.62, 0.28, 0.14, 0.56);
            p.raise([0.0, 30.6, -2.0], 25.0, 0.0, ziggurat);
            p.climb([0.0, 1.8, 80.0], [0.0, 30.6, 33.0], 3.2);
            p.gate([0.0, 1.7, 81.0], 0.0, 11.0);
            p.flora = vec![
                (Kind::Palm, 12),
                (Kind::Broad, 10),
                (Kind::Canopy, 58),
                (Kind::Bush, 16),
                (Kind::Grass, 30),
            ];
        }
        // Organ rock: a cathedral of basalt pipes.
        18 => {
            let f = &mut p.f;
            f.joints = 1.5;
            f.bedding = 0.3;
            f.mass(0.0, 0.0, 0.74, 0.62, 0.1);
            f.mass(0.0, -0.1, 0.5, 0.36, 0.72).curve(0.8);
            f.mass(-0.05, -0.14, 0.34, 0.24, 1.02).curve(0.8);
            f.mass(0.42, -0.12, 0.24, 0.15, 0.46);
            p.basalt = vec![
                cluster(0.0, 2.0, 41.0, 38.0, 74.0, 3.4),
                cluster(-44.0, 36.0, 12.0, 8.0, 9.0, 1.9),
                cluster(42.0, 36.0, 12.0, 8.0, 12.0, 1.9),
            ];
            p.climb([0.0, 1.8, 62.0], [0.0, 9.8, 48.0], 2.0);
            p.gate([0.0, 1.7, 63.0], 0.0, 9.0);
        }
        // Two peaks and the pagoda that hangs between them.
        19 => {
            let f = &mut p.f;
            f.mass(-0.5, 0.0, 0.42, 0.14, 1.02).curve(0.9);
            f.mass(0.5, 0.04, 0.4, 0.16, 0.84).curve(0.9);
            f.mass(0.0, -0.1, 0.5, 0.4, 0.08);
            f.spine(
                &[
                    [-0.46, 0.46, 0.0, 0.17],
                    [-0.22, 0.54, 0.0, 0.105],
                    [0.02, 0.565, 0.0, 0.1],
                    [0.26, 0.53, 0.0, 0.105],
                    [0.48, 0.44, 0.02, 0.17],
                ],
                3.0,
            );
            p.raise([1.5, 72.0, 0.0], 5.0, 0.0, |k| pagoda(k, 4, 3.6));
            f_gate(&mut p, [1.0, 10.0, 22.0], 8.0, 13.0);
            p.climb([1.0, 1.8, 68.0], [1.0, 10.0, 31.0], 2.2);
            p.gate([1.0, 1.7, 69.0], 0.0, 8.0);
            p.creepers([-18.0, 40.0, 0.0], [20.0, 40.0, 0.0], 5.0, 14);
            p.free(|k, _| {
                for i in 0..5 {
                    let x = -12.0 + i as f32 * 6.4;
                    let y = 46.0 - (i as f32 * 2.1).sin() * 5.0;
                    k.rod(
                        vec3(x, y + 2.0, 2.0),
                        vec3(x, 58.0, 2.0),
                        0.07,
                        0.07,
                        3,
                        CORD,
                    );
                    great_lantern(k, vec3(x, y, 2.0), 1.4);
                }
            });
        }
        // The cloven mountain with a gate in its cleft.
        20 => {
            let f = &mut p.f;
            f.soil = 6.0;
            f.mass(-0.38, 0.02, 0.5, 0.36, 0.84).curve(2.2);
            f.mass(0.4, -0.04, 0.48, 0.33, 1.02).curve(2.2);
            f.mass(-0.3, 0.5, 0.26, 0.16, 0.24);
            f.mass(0.44, 0.5, 0.24, 0.15, 0.32);
            f.hole([0.02, 0.6, 0.0], [0.085, 0.75, 4.0]);
            p.climb([2.0, 1.9, 90.0], [2.0, 9.0, 62.0], 3.0);
            f_gate(&mut p, [2.0, 9.0, 52.0], 9.0, 17.0);
            p.home([-14.0, 9.0, 66.0], 0.3, home(4.2, 3.0, 2, TILE_INDIGO));
            p.home([18.0, 9.0, 66.0], -0.3, home(4.0, 2.8, 1, TILE_RUST));
            p.free(|k, _| {
                rope_bridge(k, vec3(-12.0, 62.0, 20.0), vec3(16.0, 62.0, 18.0), 4.5, 1.1)
            });
            p.f.plot(-14.0, 62.0, 20.0, 3.0);
            p.f.plot(18.0, 62.0, 18.0, 3.0);
            p.flora = vec![
                (Kind::Broad, 9),
                (Kind::Canopy, 58),
                (Kind::Pine, 8),
                (Kind::Palm, 6),
                (Kind::Bush, 16),
                (Kind::Grass, 30),
            ];
        }
        // World's end: the harbour light's ruined twin.
        _ => {
            let f = &mut p.f;
            f.mass(0.1, 0.04, 0.66, 0.52, 0.22);
            f.mass(0.2, -0.1, 0.46, 0.32, 0.6).curve(1.4);
            f.mass(-0.26, -0.3, 0.38, 0.1, 1.02).lean(-0.06, 0.0);
            f.mass(0.6, 0.2, 0.18, 0.08, 0.4);
            p.raise([16.0, 60.0, -2.0], 7.0, -0.2, ruin);
            p.climb([-4.0, 1.8, 58.0], [0.0, 22.0, 33.0], 1.8);
            p.gate([-4.2, 1.7, 59.0], -0.1, 7.6);
            p.basalt = vec![
                cluster(-36.0, 34.0, 13.0, 9.0, 16.0, 2.4),
                cluster(38.0, 36.0, 12.0, 8.0, 12.0, 2.4),
            ];
        }
    }
    p
}

fn f_gate(p: &mut Plan, at: [f32; 3], r: f32, h: f32) {
    p.raise(at, r, 0.0, move |k| torii(k, h));
}

fn cluster(x: f32, z: f32, rx: f32, rz: f32, height: f32, pitch: f32) -> Basalt {
    Basalt {
        at: vec2(x, z),
        r: vec2(rx, rz),
        height,
        pitch,
    }
}

fn harbour(p: &mut Plan) {
    let f = &mut p.f;
    f.scale = 0.8;
    f.bedding = 1.5;
    f.soil = 2.4;
    f.beach = 3.4;
    f.bays.push([0.0, 0.8, 0.2]);
    f.mass(0.28, -0.3, 0.56, 0.45, 0.95);
    f.mass(0.5, -0.42, 0.4, 0.3, 0.78);
    f.mass(-0.36, -0.2, 0.46, 0.38, 0.52);
    f.mass(-0.5, -0.46, 0.24, 0.12, 1.12);
    f.mass(0.74, 0.08, 0.16, 0.09, 0.5);
    for (x, z, r) in [(-7.5, 10.0, 4.2), (0.0, 11.0, 5.6), (7.0, 10.4, 5.0)] {
        f.plot(x, 2.4, z, r);
    }
    f.plot(TOWER.x, TOWER.y, TOWER.z, 6.6);
    f.plot(-8.4, 7.2, -1.0, 2.8);
    p.budget = 14500;
    p.rocks = 40;
    p.set(TOWER, 0.0, |k| {
        lighthouse::tower(k);
        lighthouse::parapet(k, 6.7, [-2.2, 2.0]);
    });
    p.climb([-4.4, 2.4, 7.6], [-8.4, 7.2, 0.8], 1.3);
    p.climb([-6.4, 7.2, -2.0], [0.8, 12.8, -4.6], 1.2);
    p.gate([-4.1, 2.4, 8.3], -0.5, 5.4);
    p.gate([1.6, 12.8, -4.7], 1.4, 4.2);
    let lodge = House {
        chimney: true,
        ..home(2.7, 2.1, 1, TILE_INDIGO)
    };
    p.home([0.8, 12.8, -10.0], 0.5, lodge);
    let store = House {
        chimney: true,
        ..home(2.9, 2.1, 2, TILE_INDIGO)
    };
    p.home([0.6, 2.4, 8.9], 0.0, store);
    p.home([7.6, 2.4, 8.6], -0.12, home(2.4, 1.9, 1, TILE_RUST));
    p.home([-9.8, 2.4, 9.4], 0.35, home(2.3, 1.8, 2, TILE_TEAL));
    p.home([-12.6, 7.2, -4.6], 0.5, home(2.6, 2.0, 2, TILE_RUST));
    p.home([-9.0, 7.2, -9.6], 0.2, home(2.2, 1.8, 1, TILE_INDIGO));
    // Dressed quay, jetty and everything a busy landing collects.
    p.free(|k, _| {
        let edge = [
            vec3(-11.0, 1.0, 12.6),
            vec3(-5.5, 1.0, 14.8),
            vec3(1.0, 1.0, 16.0),
            vec3(8.0, 1.0, 15.0),
            vec3(12.0, 1.0, 12.4),
        ];
        for w in edge.windows(2) {
            let n = k.pick(4, 1, 1);
            for i in 0..n {
                let (a, b) = (
                    w[0].lerp(w[1], i as f32 / n as f32),
                    w[0].lerp(w[1], (i as f32 + 0.96) / n as f32),
                );
                k.beam(a, b, 0.55, 1.62, MASONRY);
                if k.lod == 0 {
                    k.beam(
                        a + Vec3::Y * 1.66,
                        b + Vec3::Y * 1.66,
                        0.66,
                        0.09,
                        MASONRY.shade(1.14),
                    );
                }
            }
        }
        pier(k, vec3(2.0, 2.45, 14.8), vec3(2.0, 2.45, 25.0), 1.25);
        pier(k, vec3(0.8, 2.4, 23.8), vec3(-7.0, 2.4, 23.4), 0.95);
    });
    p.set(vec3(4.7, 0.15, 20.6), 0.06, |k| skiff(k, 5.4, INDIGO));
    p.set(vec3(-3.0, 0.15, 20.8), 1.45, |k| skiff(k, 4.6, VERMILION));
    p.set(vec3(-9.6, 0.9, 17.2), 0.7, |k| skiff(k, 4.2, PLASTER));
    p.set(vec3(7.6, 2.4, 13.6), 0.25, |k| crane(k, 6.4));
    p.free(|k, _| {
        for (i, (x, z)) in [
            (4.6, 13.8),
            (5.4, 13.2),
            (4.9, 12.6),
            (-2.4, 13.4),
            (-3.0, 12.8),
            (10.2, 11.6),
        ]
        .into_iter()
        .enumerate()
        {
            k.within(stand(vec3(x, 2.42, z), i as f32), |k| {
                if i % 2 == 0 {
                    barrel(k, 0.36)
                } else {
                    crate_box(k, 0.4)
                }
            });
        }
        for (x, z, a) in [
            (-6.0, 13.6, 0.2),
            (-0.6, 14.8, 0.0),
            (9.6, 13.0, -0.4),
            (-11.0, 11.4, 0.5),
        ] {
            k.within(stand(vec3(x, 2.4, z), a), |k| lamp_post(k, 2.9));
        }
        for (x, z) in [(3.6, -1.2), (12.6, -0.4)] {
            k.within(shift(x, 12.8, z), |k| stone_lantern(k, 1.9));
        }
    });
    let wind = p.wind();
    p.set(vec3(-7.2, 2.4, 12.6), 0.0, move |k| {
        banner(k, 10.5, wind, INDIGO)
    });
    p.set(vec3(13.6, 12.6, -3.0), 0.0, move |k| {
        banner(k, 8.0, wind, VERMILION)
    });
    p.free(|k, _| {
        if k.lod > 0 {
            return;
        }
        let top = TOWER + vec3(0.0, 18.9, 0.0);
        let colours = [VERMILION, PLASTER, INDIGO, GOLD].map(|p| Paint { mat: CLOTH, ..p });
        let (a, end) = (top + vec3(-2.4, 0.0, 2.7), vec3(-7.2, 11.6, 12.6));
        k.cord(a, end, 2.4, 0.03, 14, CORD);
        pennants(k, a, end, 2.4, 24, &colours);
    });
    p.lamps(&[[-13.4, 1.0, 0.4]]);
}

/// Lanterns on a festival line.
fn string(k: &mut Kit, a: Vec3, b: Vec3, count: usize) {
    if k.lod == 2 {
        return;
    }
    k.cord(a, b, 0.9, 0.025, k.pick(8, 3, 2), CORD);
    for i in 0..count {
        let p = hang(a, b, 0.9, (i as f32 + 0.5) / count as f32);
        lantern(k, p - Vec3::Y * 0.34, 0.22);
    }
}

fn great_lantern(k: &mut Kit, at: Vec3, r: f32) {
    k.within(shift(at.x, at.y, at.z), |k| {
        let sides = k.pick(10, 6, 4);
        let body: &[(f32, f32)] = if k.lod == 0 {
            &[
                (0.62, -1.25),
                (0.9, -0.8),
                (1.0, -0.25),
                (1.0, 0.25),
                (0.9, 0.8),
                (0.62, 1.25),
            ]
        } else {
            &[(0.66, -1.2), (1.0, 0.0), (0.66, 1.2)]
        };
        let scaled = |v: &[(f32, f32)]| -> Vec<(f32, f32)> {
            v.iter().map(|(x, y)| (x * r, y * r)).collect()
        };
        k.lathe(&scaled(body), sides, GLOW);
        if k.lod < 2 {
            k.lathe(
                &scaled(&[(0.0, -1.5), (0.5, -1.45), (0.66, -1.2)]),
                sides,
                DARK,
            );
            k.lathe(
                &scaled(&[(0.66, 1.2), (0.72, 1.35), (0.0, 1.62)]),
                sides,
                DARK,
            );
            k.rod(
                Vec3::Y * -r * 2.3,
                Vec3::Y * -r * 1.4,
                0.04 * r,
                0.12 * r,
                5,
                VERMILION,
            );
        }
        if k.lod == 0 {
            for y in [-0.25, 0.25] {
                k.within(shift(0.0, y * r, 0.0), |k| {
                    k.hoop(1.01 * r, 0.02 * r, 0.025 * r, [0.0, TAU], 10, TIMBER)
                });
            }
        }
    });
}

fn star(k: &mut Kit, c: Vec3, r: f32) {
    for i in 0..8 {
        let a = TAU * i as f32 / 8.0;
        let (d, e) = (
            vec3(a.sin(), a.cos(), 0.0),
            vec3((a + PI / 8.0).sin(), (a + PI / 8.0).cos(), 0.0),
        );
        let long = if i % 2 == 0 { r } else { r * 0.62 };
        for s in [-1.0, 1.0] {
            let hub = c + Vec3::Z * s * r * 0.16;
            k.poly(&[hub, c + e * r * 0.3, c + d * long], Vec3::Z * s, GOLD);
            let e = vec3((a - PI / 8.0).sin(), (a - PI / 8.0).cos(), 0.0);
            k.poly(
                &[hub, c + e * r * 0.3, c + d * long],
                Vec3::Z * s,
                GOLD.shade(0.86),
            );
        }
    }
    for x in [-1.0, 1.0] {
        k.rod(
            c + vec3(x * 0.6, 0.8, 0.0) * r,
            c + vec3(x * 1.5, 2.55, 0.0) * r,
            0.03,
            0.03,
            3,
            CORD,
        );
    }
}

/// Open-fronted worship hall.
fn hall(k: &mut Kit, w: f32, d: f32) {
    k.block(vec3(0.0, -0.5, 0.0), vec3(w * 1.14, 1.3, d * 1.16), MASONRY);
    k.block(
        vec3(0.0, 2.4, -d * 0.2),
        vec3(w * 0.86, 1.8, d * 0.66),
        PLASTER,
    );
    if k.lod < 2 {
        for i in 0..5 {
            let x = (i as f32 / 4.0 * 2.0 - 1.0) * w * 0.94;
            k.rod(
                vec3(x, 0.7, d * 0.9),
                vec3(x, 4.2, d * 0.9),
                0.17,
                0.15,
                k.pick(8, 4, 3),
                VERMILION,
            );
            if i < 4 {
                let m = x + w * 0.235;
                let (a, b, z) = (m - w * 0.17, m + w * 0.17, d * 0.47);
                k.poly(
                    &[
                        vec3(a, 1.0, z),
                        vec3(b, 1.0, z),
                        vec3(b, 3.5, z),
                        vec3(a, 3.5, z),
                    ],
                    Vec3::Z,
                    WINDOW,
                );
            }
        }
        k.block(vec3(0.0, 4.05, d * 0.9), vec3(w, 0.17, 0.14), VERMILION);
        great_lantern(k, vec3(0.0, 3.0, d * 1.05), 0.55);
        stairs(
            k,
            vec3(0.0, 0.0, d * 1.75),
            vec3(0.0, 0.75, d * 1.16),
            w * 0.3,
            false,
        );
    }
    hip_roof(k, w, d, 4.2, d * 1.0, 1.5, 0.3, TILE_INDIGO);
    k.within(shift(0.0, d * 0.86, 0.0), |k| {
        gable_roof(
            k,
            w * 0.34,
            d * 0.42,
            4.0,
            d * 0.5,
            0.4,
            TILE_INDIGO,
            PLASTER,
        )
    });
}

fn ziggurat(k: &mut Kit) {
    const TIERS: usize = 6;
    let stone = paint(STONE, 162, 150, 126, 0.12);
    for i in 0..TIERS {
        let t = i as f32;
        let (w, y) = (20.0 - t * 2.9, t * 4.6);
        let h = Vec3::Y * 4.6;
        let low = if i == 0 { Vec3::Y * -2.0 } else { Vec3::ZERO };
        for side in 0..4 {
            k.within(stand(Vec3::Y * y, side as f32 * PI * 0.5), |k| {
                let n = k.pick(8, 3, 1);
                let batter = 0.55;
                for j in 0..n {
                    let x = |j: usize| (j as f32 / n as f32 * 2.0 - 1.0) * w;
                    let (a, b) = (x(j), x(j + 1));
                    let inset = 1.0 - batter / w;
                    k.poly(
                        &[
                            vec3(a, 0.0, w) + low,
                            vec3(b, 0.0, w) + low,
                            vec3(b * inset, 0.0, w - batter) + h,
                            vec3(a * inset, 0.0, w - batter) + h,
                        ],
                        Vec3::Z,
                        stone,
                    );
                    let moss = paint(STONE, 118, 128, 82, 0.14);
                    let s = (w - 4.0) / w;
                    k.poly(
                        &[
                            vec3(a * inset, 0.0, w - batter) + h,
                            vec3(b * inset, 0.0, w - batter) + h,
                            vec3(b * s, 0.0, w - 4.0) + h,
                            vec3(a * s, 0.0, w - 4.0) + h,
                        ],
                        Vec3::Y,
                        moss,
                    );
                }
                if k.lod == 0 {
                    k.block(
                        vec3(0.0, 4.5, w - 0.36),
                        vec3(w - 0.4, 0.26, 0.4),
                        stone.shade(1.14),
                    );
                    for j in 0..5 {
                        let x = (j as f32 / 4.0 * 2.0 - 1.0) * w * 0.82;
                        if x.abs() > 3.0 {
                            k.batten(
                                vec3(x, 2.2, w - 0.1),
                                vec3(0.7, 1.2, 0.3),
                                Vec3::Z,
                                stone.shade(0.72),
                            );
                        }
                    }
                }
            });
        }
    }
    let top = TIERS as f32 * 4.6;
    stairs(k, vec3(0.0, 0.0, 26.0), vec3(0.0, top, 4.6), 2.5, false);
    k.within(shift(0.0, top, 0.0), |k| pavilion(k, 2.9, 4.6, TILE_RUST));
}

fn ruin(k: &mut Kit) {
    let sides = k.pick(22, 11, 6);
    let rows = k.pick(16, 5, 2);
    let stone = paint(STONE, 116, 112, 122, 0.16);
    let scar = [rgb(150, 74, 60), rgb(76, 84, 116)];
    k.turn(
        &[
            (6.4, k.pick(-3.0, -3.0, -8.0)),
            (6.4, 0.5),
            (5.6, 0.5),
            (5.6, 1.0),
            (4.4, 1.0),
        ],
        8,
        0.5,
        |_, _| stone,
    );
    let r = |y: f32| 4.5 - 1.5 * (y / 24.0).powf(0.6);
    // The seaward wall has fallen away in a ragged spiral.
    let top = |i: usize| {
        let a = TAU * i as f32 / sides as f32;
        24.0 * (0.84 + 0.14 * (a - 1.5).cos()) + 2.6 * (unit(i as u32 ^ 0x2b) - 0.5)
    };
    for i in 0..sides {
        let dir = |i: usize| {
            let a = TAU * i as f32 / sides as f32;
            vec3(a.sin(), 0.0, a.cos())
        };
        let (a, b) = (dir(i), dir(i + 1));
        let (ta, tb) = (top(i), top((i + 1) % sides));
        for j in 0..rows {
            let (s, t) = (j as f32 / rows as f32, (j + 1) as f32 / rows as f32);
            let at = |d: Vec3, top: f32, t: f32, inner: f32| {
                let y = 1.0 + (top - 1.0) * t;
                d * (r(y) - inner) + Vec3::Y * y
            };
            let band = ((s * ta) / 4.4) as usize;
            let mut p = stone;
            if band % 2 == 1 && unit((i * 31 + j) as u32) > 0.3 {
                p.rgb = p.rgb.lerp(scar[band / 2 % 2], 0.55);
            }
            k.poly(
                &[
                    at(a, ta, s, 0.0),
                    at(b, tb, s, 0.0),
                    at(b, tb, t, 0.0),
                    at(a, ta, t, 0.0),
                ],
                a + b,
                p,
            );
            if k.lod == 0 && t > 0.45 {
                k.poly(
                    &[
                        at(a, ta, s, 0.6),
                        at(b, tb, s, 0.6),
                        at(b, tb, t, 0.6),
                        at(a, ta, t, 0.6),
                    ],
                    -(a + b),
                    stone.shade(0.7),
                );
            }
            if j + 1 == rows && k.lod < 2 {
                k.poly(
                    &[
                        at(a, ta, t, 0.0),
                        at(b, tb, t, 0.0),
                        at(b, tb, t, 0.6),
                        at(a, ta, t, 0.6),
                    ],
                    Vec3::Y,
                    stone.shade(1.15),
                );
            }
        }
    }
    if k.lod < 2 {
        let cage = vec3(0.0, 23.0, 0.0);
        for i in 0..7 {
            let a = TAU * i as f32 / 12.0 - 0.6;
            let d = vec3(a.sin(), 0.0, a.cos());
            k.tube(
                &[
                    (cage + d * 2.3, 0.1),
                    (cage + d * 2.1 + Vec3::Y * 2.6, 0.08),
                    (cage + d * 0.9 + Vec3::Y * 4.6, 0.06),
                ],
                k.pick(5, 3, 3),
                GOLD.shade(0.62),
            );
        }
        for (i, (x, z, s)) in [
            (-5.5, 3.0, 1.0),
            (-6.8, 0.8, 0.7),
            (-3.6, 5.6, 0.8),
            (5.4, 4.2, 0.6),
        ]
        .into_iter()
        .enumerate()
        {
            k.boulder(
                vec3(x, 0.4, z),
                vec3(1.2, 0.8, 0.9) * s,
                i as u32 + 9,
                false,
                move |_, n| (STONE, rgb(122, 116, 124) * (0.9 + 0.2 * n.y)),
            );
        }
        lantern(k, vec3(0.0, 2.2, 4.4), 0.3);
    }
}

/// Skull, spine and ribs arching high enough to walk beneath.
fn leviathan(k: &mut Kit, f: &Field) {
    let bone = paint(STONE, 226, 214, 188, 0.07);
    let sides = k.pick(7, 4, 3);
    let back = |t: f32| {
        let x = -19.0 + 36.0 * t;
        let z = 7.0 + 3.4 * (t * 3.0).sin();
        let g = f.ground(x, z).y;
        vec3(x, g + 1.6 + 9.6 * (t * 2.4).sin().max(0.0) * t.powf(0.4), z)
    };
    let n = k.pick(22, 8, 4);
    let spine: Vec<_> = (0..=n)
        .map(|i| {
            (
                back(i as f32 / n as f32),
                0.34 + 0.42 * (i as f32 / n as f32),
            )
        })
        .collect();
    k.tube(&spine, sides, bone);
    if k.lod == 0 {
        for (p, r) in &spine[1..n] {
            k.beam(*p, *p + vec3(-0.5, 1.5 * r + 0.6, 0.0), 0.12, 0.3, bone);
        }
    }
    for i in 0..k.pick(9, 9, 4) {
        let t = 0.24 + 0.066 * i as f32 * k.pick(1.0, 1.0, 2.0);
        let p = back(t);
        let wide = 3.2 + 3.4 * ((t - 0.1) * 3.3).sin().max(0.0);
        for s in [-1.0, 1.0] {
            if s > 0.0 && i == 3 {
                continue;
            }
            let foot = f.ground(p.x - 0.8, p.z + s * wide * 0.8).y - 0.8;
            let arc: Vec<_> = (0..=k.pick(8, 4, 2))
                .map(|j| {
                    let q = j as f32 / k.pick(8, 4, 2) as f32;
                    let z = p.z + s * wide * (q * 2.5).sin() * 1.04;
                    (
                        vec3(p.x - q * q * 1.3, p.y + (foot - p.y) * q.powf(1.35), z),
                        0.31 * (1.0 - 0.62 * q),
                    )
                })
                .collect();
            k.tube(&arc, sides, bone);
        }
    }
    // Skull, jaws resting on the sand.
    let head = back(1.0);
    let g = f.ground(head.x + 3.0, head.z).y;
    k.within(stand(vec3(head.x + 1.5, g, head.z), PI * 0.5 - 0.25), |k| {
        for s in [-1.0, 1.0] {
            let jaw = [
                (vec3(s * 1.9, 2.2, -0.6), 0.5),
                (vec3(s * 2.1, 0.7, 2.0), 0.42),
                (vec3(s * 1.5, 0.4, 5.0), 0.34),
                (vec3(s * 0.3, 0.9, 7.2), 0.2),
            ];
            k.tube(&jaw, sides, bone);
            let brow = [
                (vec3(s * 1.4, 4.0, -0.8), 0.7),
                (vec3(s * 1.7, 3.7, 1.4), 0.62),
                (vec3(s * 1.0, 2.6, 4.4), 0.5),
                (vec3(s * 0.3, 1.9, 7.0), 0.24),
            ];
            k.tube(&brow, sides, bone);
            if k.lod == 0 {
                for i in 0..7 {
                    let t = i as f32 / 7.0;
                    let p = vec3(s * (2.1 - 1.5 * t * t), 0.9, 2.0 + 4.6 * t);
                    k.rod(p, p + Vec3::Y * 0.75, 0.13, 0.03, 4, bone.shade(1.08));
                }
            }
        }
        k.orb(
            vec3(0.0, 4.1, -0.6),
            vec3(1.9, 1.3, 2.0),
            k.pick(10, 6, 4),
            k.pick(6, 4, 3),
            bone,
        );
        lantern(k, vec3(0.0, 2.2, 3.0), 0.42);
    });
}

fn columns(k: &mut Kit, f: &Field, b: &Basalt) {
    if k.lod == 2 && b.height < 20.0 {
        return;
    }
    let pitch = b.pitch * k.pick(1.0, 1.9, 4.4);
    let half = (b.r / pitch).ceil().as_ivec2();
    let mut pose = Dice::new(f.seed ^ b.at.x.to_bits());
    for j in -half.y..=half.y {
        for i in -half.x..=half.x {
            let (lift, hue, lean) = (pose.unit(), pose.unit(), pose.span(-0.03, 0.03));
            let off = vec2(i as f32 + 0.5 * (j & 1) as f32, j as f32 * 0.866) * pitch;
            let d = (off / b.r).length();
            let at = b.at + off;
            if d > 1.0 || at.length() > f.radius * 0.97 || f.clearance(at) < pitch * 0.6 {
                continue;
            }
            let Some((ground, _)) = f.drop(at.x, at.y, f.height * 1.3) else {
                continue;
            };
            // Stepped like organ pipes, tallest at the heart of the cluster.
            let step = pitch * 0.45;
            let want = b.height * (1.0 - d * d).powf(0.8) * (0.72 + 0.4 * lift);
            let top = (want / step).round() * step + 0.4;
            if top < ground.y + 0.25 {
                continue;
            }
            let foot = f.ground(at.x * 1.04, at.y * 1.04).y.min(ground.y) - 2.5;
            let [dark, mid, pale] = f.palette;
            let c = dark.lerp(mid, hue).lerp(pale, (hue * 3.0).fract() * 0.3);
            let r = pitch * 0.565;
            let corner = |s: usize, y: f32| {
                let a = TAU * (s as f32 + 0.5) / 6.0;
                vec3(
                    at.x + a.sin() * r + lean * (y - foot),
                    y,
                    at.y + a.cos() * r,
                )
            };
            let cap = top + r * 0.12 * (lift - 0.5);
            for s in 0..6 {
                let out = (corner(s, 0.0) + corner(s + 1, 0.0)) * 0.5 - vec3(at.x, 0.0, at.y);
                // A quarter turn inland is never seen.
                if out
                    .normalize()
                    .dot(vec3(at.x, 0.0, at.y).normalize_or_zero())
                    < -0.75
                {
                    continue;
                }
                let wet = if foot < 0.0 && top < 2.0 { 0.72 } else { 1.0 };
                let p = Paint {
                    rgb: c * wet,
                    mat: STONE,
                    glow: 0.0,
                    vary: 0.09,
                };
                k.poly(
                    &[
                        corner(s, foot),
                        corner(s + 1, foot),
                        corner(s + 1, cap),
                        corner(s, cap),
                    ],
                    out,
                    p,
                );
            }
            let lid: [Vec3; 6] = std::array::from_fn(|s| corner(s, cap));
            let moss = if top > 5.0 && lift > 0.45 {
                rgb(112, 122, 76)
            } else {
                c * 1.24
            };
            k.poly(
                &lid,
                Vec3::Y,
                Paint {
                    rgb: moss,
                    mat: STONE,
                    glow: 0.0,
                    vary: 0.08,
                },
            );
        }
    }
}

fn boulders(k: &mut Kit, p: &Plan) {
    let f = &p.f;
    let mut d = Dice::new(f.seed ^ 0xb01d);
    for i in 0..p.rocks {
        let (a, out, size, seed) = (
            d.span(0.0, TAU),
            d.span(0.82, 1.05),
            d.span(0.35, 1.0),
            d.seed(),
        );
        let size = size * size * 2.6 * f.scale.sqrt();
        let r = (f.shore(a) * out).min(f.radius * 0.97 - size);
        let at = vec2(a.sin(), a.cos()) * r;
        if k.lod == 2 || k.lod == 1 && (size < 1.1 || i % 2 == 1) || f.clearance(at) < size + 0.6 {
            continue;
        }
        let Some((c, _)) = f.drop(at.x, at.y, 9.0) else {
            continue;
        };
        // A bought rock takes the island's own stone colour, shaded by its baked colour.
        let foot = c - Vec3::Y * size * 0.3;
        let tint = |p: Vec3, _: Vec3, baked: Vec3| {
            let (_, c) = f.paint(foot + p, vec3(0.95, 0.3, 0.0));
            c * (baked.element_sum() / 380.0).clamp(0.55, 1.45)
        };
        if k.within(shift(foot.x, foot.y, foot.z), |k| {
            k.place(Piece::Rock, seed, Fit::Reach(size), true, Some(&tint))
        }) {
            continue;
        }
        let r = vec3(size, size * 0.72, size * 0.86);
        k.boulder(
            c + Vec3::Y * size * 0.12,
            r,
            seed,
            k.lod == 0 && size > 0.8,
            |p, n| {
                let (_, c) = f.paint(p, vec3(0.95, 0.3, 0.0));
                (STONE, c * (0.92 + 0.16 * n.y))
            },
        );
    }
}

/// Planting sites. Independent of LOD so nothing moves between them.
fn scatter(p: &Plan) -> Vec<Sprout> {
    let f = &p.f;
    let big = (f.radius / 46.0).clamp(0.8, 1.7);
    let mut all: Vec<Sprout> = vec![];
    for (kind, count) in &p.flora {
        let mut d = Dice::new(f.seed ^ (*kind as u32 * 7919 + 3));
        let (gap, margin) = match kind {
            Kind::Pine | Kind::Palm | Kind::Broad | Kind::Maple => (3.4 * big, 1.6),
            Kind::Canopy => (2.3 * big, 2.0 * big),
            Kind::Bush => (1.1, 0.9),
            Kind::Grass => (0.5, 0.3),
        };
        let mut left = *count;
        for _ in 0..count * 16 {
            if left == 0 {
                break;
            }
            let (a, r) = (d.span(0.0, TAU), d.unit().sqrt() * f.radius * 0.93);
            let (keep, level, size, seed) = (d.unit(), d.unit(), d.unit(), d.seed());
            let at = vec2(a.sin(), a.cos()) * r;
            // Favour the faces people sail past.
            if at.y < -0.2 * f.radius && keep < 0.5 || f.clearance(at) < margin {
                continue;
            }
            let from = f.height * if level < 0.25 { 0.36 } else { 1.3 };
            let Some((pos, n)) = f.drop(at.x, at.y, from) else {
                continue;
            };
            let (ok, size) = match kind {
                Kind::Palm => (
                    pos.y > 1.5 && pos.y < 7.0 && n.y > 0.85,
                    (6.4 + 4.2 * size) * big.sqrt(),
                ),
                Kind::Pine => (pos.y > 4.6 && n.y > 0.62, (5.8 + 5.0 * size) * big),
                Kind::Broad | Kind::Maple => (pos.y > 3.4 && n.y > 0.7, (5.2 + 3.4 * size) * big),
                Kind::Canopy => (
                    pos.y > 3.6 && n.y > 0.58,
                    (1.6 + 1.6 * size) * big * big.sqrt(),
                ),
                Kind::Bush => (pos.y > 2.3 && n.y > 0.5, (0.6 + 0.8 * size) * big),
                Kind::Grass => (pos.y > 1.9 && n.y > 0.7, (0.7 + 0.7 * size) * big),
            };
            let free = all
                .iter()
                .all(|s| s.at.distance_squared(pos) > gap * gap || *kind == Kind::Grass);
            if ok && free {
                all.push(Sprout {
                    at: pos,
                    kind: *kind,
                    size,
                    seed,
                });
                left -= 1;
            }
        }
    }
    all
}

pub fn dress(k: &mut Kit, p: &Plan) {
    for prop in &p.props {
        prop(k, &p.f);
    }
    for b in &p.basalt {
        columns(k, &p.f, b);
    }
    boulders(k, p);
    let wind = p.wind();
    let mut left: Vec<(Kind, usize)> = p
        .flora
        .iter()
        .map(|(kind, count)| {
            let share = match (k.lod, kind) {
                (0, _) => 1.0,
                (_, Kind::Bush | Kind::Grass) => 0.0,
                (1, Kind::Canopy) => 0.75,
                (1, _) => 0.7,
                (_, Kind::Canopy) => 0.08,
                _ => 0.12,
            };
            (*kind, (*count as f32 * share).ceil() as usize)
        })
        .collect();
    for s in scatter(p) {
        let quota = left.iter_mut().find(|q| q.0 == s.kind && q.1 > 0);
        if let Some(q) = quota {
            q.1 -= 1;
            plant(k, &s, wind);
        }
    }
}
