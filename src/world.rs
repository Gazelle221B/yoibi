//! Render-only transforms, LOD selection and particle effects. The fleet
//! exhibition never feeds back into the ship physics or the network.
use crate::view::Camera;
use atelier::{Mesh, Vertex, coast, ship};
use bytemuck::{Pod, Zeroable};
use chart::{Chart, EventKind, Frame, Vessel, forward, storm_center, wave, xyz};
use glam::{EulerRot, Mat4, Quat, Vec2, Vec3, Vec3Swizzles, Vec4};
use rayon::prelude::*;
use std::ops::Range;
use std::sync::mpsc;
mod effects;
mod flotilla;
pub mod hulls;
pub mod plates;
pub mod props;
use effects::puffs;
use flotilla::{Armada, flotilla};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Globals {
    vp: Mat4,
    inv: Mat4,
    shade: Mat4,
    eye: Vec4,
    sun: Vec4,
    size: Vec4,
    ship: Vec4,
    helm: Vec4,
    wind: Vec4,
    solar: Vec4,
    weather: Vec4,
    light: Vec4,
    right: Vec4,
    up: Vec4,
    fx: Vec4,
    festival: Vec4,
    bones: [[f32; 4]; 64],
    waves: [[f32; 4]; 4],
    lamps: [Vec4; 4],
    sand: [Vec4; 22],
    trail: [Vec4; 16],
    ports: [Vec4; 4],
    skies: [Vec4; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Instance {
    pub pose: Mat4,
    pub props: Vec4,
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Puff {
    p: Vec4,
    tint: Vec4,
    size: Vec4,
}
#[derive(Clone, Copy, Default)]
pub struct Other {
    pub pos: Vec2,
    pub yaw: f32,
    pub speed: f32,
    pub lit: f32,
    pub cargo: u8,
    pub linked: bool,
    pub tag: u32,
    pub hp: f32,
}
const ISLES: usize = chart::ISLANDS.len();
pub const LAMP: usize = 8 + ISLES * 3;
const FLAGSHIP: usize = LAMP + 3;
const COMPANY: usize = FLAGSHIP + 1;
const WATCH: usize = COMPANY + 1;
const ENEMY_WATCH: usize = WATCH + 1;
pub const MODELS: usize = ENEMY_WATCH + 1;
pub const MAX_SHIPS: usize = 100_000;
pub const MAX_PARTICLES: usize = 24576;
pub struct Meshes {
    pub verts: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub spans: Vec<Range<u32>>,
    pub fit: Fit,
    /// Models that came from the pak, and the reasons for any entry it refused.
    pub bought: Vec<usize>,
    /// Island props of the pak by piece, and the island models (of 22 × 3) that use them.
    pub props: [usize; 8],
    pub stocked: usize,
    /// The painted sky and the effect sprites of the pak, see [`plates`].
    pub sky: Option<plates::Plate>,
    pub sprites: Option<plates::Plate>,
    pub refused: Vec<String>,
}
/// Centres of the procedural stern's cargo lanterns.
#[allow(clippy::approx_constant)]
const LANTERNS: [Vec3; 4] = [
    Vec3::new(-1.51, 4.15, 6.28),
    Vec3::new(1.51, 4.15, 6.28),
    Vec3::new(-0.53, 4.15, 6.28),
    Vec3::new(0.53, 4.15, 6.28),
];
/// How the models in use are fitted out: where the crew stand on the flagship, on friends and on
/// enemies, where the flagship's cargo lanterns hang, and what each ship model costs.
#[derive(Clone, Copy, Debug)]
pub struct Fit {
    pub crew: Mat4,
    pub watch: Mat4,
    pub enemy_watch: Mat4,
    pub lanterns: [Vec3; 4],
    pub costs: [usize; 8],
    /// Eye of the broadside view on the flagship, if not the procedural one.
    pub gunner: Option<Vec3>,
    /// The horizon of each painted sky, w 1 where there is one, or all zero.
    pub skies: [Vec4; 4],
    /// Whether the particles draw the sprites of the pak.
    pub sprites: bool,
}
impl Default for Fit {
    fn default() -> Self {
        Self {
            crew: Mat4::IDENTITY,
            watch: Mat4::IDENTITY,
            enemy_watch: Mat4::IDENTITY,
            lanterns: LANTERNS,
            costs: [0; 8],
            gunner: None,
            skies: [Vec4::ZERO; 4],
            sprites: false,
        }
    }
}
/// Every model built here.
pub fn meshes() -> Meshes {
    meshes_with(None)
}
/// Reads the optional pak and builds every model with its ships. Says which models it replaced.
#[cfg(not(target_arch = "wasm32"))]
pub fn meshes_with_pak() -> Meshes {
    let pak = crate::extra::read().ok();
    let m = meshes_with(pak.as_deref());
    m.report();
    m
}
impl Meshes {
    /// One line about the ships of the pak, for the console.
    pub fn report(&self) {
        if !self.bought.is_empty() {
            println!("Extra ships: {} models from yoibi.pak", self.bought.len());
        }
        let props: usize = self.props.iter().sum();
        if props > 0 {
            println!(
                "Extra props: {props} models from yoibi.pak on {} of {} island models",
                self.stocked,
                ISLES * 3
            );
        }
        if self.sky.is_some() {
            println!("Extra sky: {} from yoibi.pak", plates::SKY);
        }
        if self.sprites.is_some() {
            println!("Extra effects: {} from yoibi.pak", plates::SPRITES);
        }
        for reason in &self.refused {
            println!("Extra ships: {reason}");
        }
    }
}
/// Every model, with those of the optional pak in place of the procedural ones it replaces.
pub fn meshes_with(pak: Option<&[u8]>) -> Meshes {
    let (found, mut refused) = match pak.map(hulls::unpack) {
        None => (Vec::new(), Vec::new()),
        Some(Ok(found)) => found,
        Some(Err(e)) => (Vec::new(), vec![e]),
    };
    let pictures = pak.map(plates::unpack).unwrap_or_default();
    refused.extend(pictures.refused);
    let stock = match pak.map(props::unpack) {
        Some(Ok((stock, mut why))) => {
            refused.append(&mut why);
            stock
        }
        _ => None,
    };
    let mut bought: [Option<&hulls::Hull>; MODELS] = [None; MODELS];
    for (model, hull) in &found {
        bought[*model] = Some(hull);
    }
    // Friends are other players' flagships. Up close they share the flagship's hull.
    if bought[0].is_none() {
        bought[0] = bought[FLAGSHIP];
    }
    let mut fit = Fit {
        skies: pictures
            .sky
            .as_ref()
            .map_or([Vec4::ZERO; 4], plates::horizons),
        sprites: pictures.sprites.is_some(),
        ..Fit::default()
    };
    if let Some(hull) = bought[FLAGSHIP] {
        fit.crew = hulls::crew(hull.crew);
        fit.lanterns = hull.lanterns.unwrap_or(LANTERNS);
        fit.gunner = hull.eye;
    }
    if let Some(hull) = bought[0] {
        fit.watch = hulls::crew(hull.crew);
    }
    if let Some(hull) = bought[4] {
        fit.enemy_watch = hulls::crew(hull.crew);
    }
    // Always called from a native thread or a Rayon worker. Never join
    // workers from a browser frame callback.
    // Islands dressed from the stock, where one keeps to its budget.
    let dressed: Vec<Option<Mesh>> = (0..ISLES * 3)
        .into_par_iter()
        .map(|j| {
            let (isle, lod) = (j / 3, (j % 3) as u8);
            let m = coast::island_with(isle, lod, Some(stock.as_ref()?));
            (m.indices.len() / 3 <= coast::stocked_budget(isle, lod)).then_some(m)
        })
        .collect();
    let stocked = dressed.iter().flatten().count();
    let mut dressed = dressed.into_iter();
    let pieces: Vec<Mesh> = (0..MODELS)
        .map(|i| {
            (
                i,
                if (8..LAMP).contains(&i) {
                    dressed.next().flatten()
                } else {
                    None
                },
            )
        })
        .collect::<Vec<_>>()
        .into_par_iter()
        .map(|(i, island)| match i {
            _ if island.is_some() => island.unwrap(),
            COMPANY if bought[i].is_some() => hulls::company(bought[i].unwrap()),
            WATCH | ENEMY_WATCH if bought[i].is_some() => bought[i].unwrap().mesh.clone(),
            _ if bought[i].is_some() => {
                let lod = if i == FLAGSHIP { 0 } else { (i % 4) as u8 };
                hulls::finish(bought[i].unwrap(), (4..8).contains(&i), lod)
            }
            0..8 => ship::ship(i >= 4, (i % 4) as u8),
            FLAGSHIP => ship::flagship(),
            COMPANY => ship::crew::company(),
            WATCH => ship::crew::watch(false),
            ENEMY_WATCH => ship::crew::watch(true),
            LAMP.. => coast::station((i - LAMP) as u8),
            _ => coast::island((i - 8) / 3, ((i - 8) % 3) as u8),
        })
        .collect();
    let nv = pieces.iter().map(|m| m.vertices.len()).sum();
    let ni = pieces.iter().map(|m| m.indices.len()).sum();
    let mut verts = Vec::with_capacity(nv);
    let mut indices = Vec::with_capacity(ni);
    let mut spans = Vec::with_capacity(MODELS);
    for (index, mut piece) in pieces.into_iter().enumerate() {
        // Negative snorm tags are island numbers. Positive tags are crew bones.
        // Location is already in the wave/shoreline uniform for every chart.
        if (8..LAMP).contains(&index) {
            let tag = -(((index - 8) / 3 + 1) as i8);
            for v in &mut piece.vertices {
                debug_assert_eq!(v.normal[3], 0);
                v.normal[3] = tag;
            }
        }
        let first = indices.len() as u32;
        let base = verts.len() as u32;
        indices.extend(piece.indices.into_iter().map(|x| x + base));
        verts.extend(piece.vertices);
        spans.push(first..indices.len() as u32);
    }
    fit.costs = std::array::from_fn(|i| spans[i].len() / 3);
    Meshes {
        verts,
        indices,
        spans,
        fit,
        bought: (0..MODELS).filter(|&i| bought[i].is_some()).collect(),
        props: stock.as_ref().map_or([0; 8], |s| s.counts()),
        stocked,
        sky: pictures.sky,
        sprites: pictures.sprites,
        refused,
    }
}
pub fn ocean_grid(res: usize) -> (Vec<[f32; 2]>, Vec<u32>) {
    let mut verts = Vec::with_capacity((res + 1) * (res + 1));
    let mut ind = Vec::with_capacity(res * res * 6);
    let bend = |i: usize| {
        let t = (i as f32 * 2. / res as f32) - 1.;
        let a = t * t;
        t * (25. + a * (82. + a * (224. + a * a * 2480. + a.powi(10) * 3100.)))
    };
    for z in 0..=res {
        for x in 0..=res {
            verts.push([bend(x), bend(z)]);
            if x != res && z != res {
                let j = (z * (res + 1) + x) as u32;
                let k = j + 1 + res as u32;
                ind.extend_from_slice(&[j, k, j + 1, k, k + 1, j + 1]);
            }
        }
    }
    (verts, ind)
}
pub fn pose(v: Vessel) -> Mat4 {
    Mat4::from_rotation_translation(
        Quat::from_euler(EulerRot::YXZ, -v.yaw, v.pitch, v.roll),
        v.xyz(),
    )
}
pub fn rand(i: u32) -> f32 {
    let mut x = i.wrapping_mul(0x68bc21eb).wrapping_add(0x15a4e35);
    x = (x ^ (x >> 16)).wrapping_mul(0x7feb352d);
    x = (x ^ (x >> 15)).wrapping_mul(0x846ca68b);
    ((x ^ (x >> 16)) >> 8) as f32 * (1. / 16777216.)
}
#[derive(Default)]
pub struct Trail {
    history: [Vec2; 16],
    head: Vec2,
    seed: Option<u32>,
    tick: u64,
}
impl Trail {
    fn points(&mut self, f: &Frame) -> [Vec4; 16] {
        let pos = f.ship.pos();
        if self.seed != Some(f.seed) || self.tick > f.tick || self.head.distance(pos) > 12. {
            self.history =
                std::array::from_fn(|i| pos - forward(f.ship.yaw) * ((i + 1) as f32 * 4.));
            self.seed = Some(f.seed);
            self.head = pos;
        }
        self.tick = f.tick;
        if self.head.distance(pos) > 4. {
            self.history.rotate_right(1);
            self.history[0] = self.head;
            self.head = pos;
        }
        let mut out = [Vec4::ZERO; 16];
        let mut last = pos;
        let mut length = 0.;
        for (j, r) in out.iter_mut().enumerate() {
            let p = if j == 0 {
                pos + forward(f.ship.yaw) * 3.
            } else if j == 1 {
                self.head
            } else {
                self.history[j - 2]
            };
            if j != 0 {
                length += p.distance(last);
            }
            *r = Vec4::new(p.x, p.y, length, 0.);
            last = p;
        }
        out
    }
}
#[derive(Clone, Copy, Default)]
pub struct Stats {
    pub triangles: u32,
    pub instances: u32,
    pub particles: u32,
    pub simulated: u32,
    pub lights: u32,
    pub visible: u32,
    pub threads: u32,
    pub draws: u32,
    pub job_ms: f32,
}
pub struct Batch {
    pub model: usize,
    pub span: Range<u32>,
    pub shadow: bool,
    pub mirror: bool,
}
pub struct Stage {
    trail: Trail,
    bins: Vec<Vec<Instance>>,
    pub items: Vec<Instance>,
    pub groups: Vec<Batch>,
    pub sparks: Vec<Puff>,
    pub stats: Stats,
    buffered: Option<Armada>,
    worker: Option<mpsc::Receiver<(Armada, f32)>>,
    pub upload_lights: bool,
    worker_ms: f32,
    pub fit: Fit,
}
impl Stage {
    pub fn new(fit: Fit) -> Self {
        Self {
            fit,
            ..Self::default()
        }
    }
}
impl Default for Stage {
    fn default() -> Self {
        Self {
            fit: Fit::default(),
            trail: Trail::default(),
            bins: (0..MODELS).map(|_| Vec::new()).collect(),
            items: vec![],
            groups: vec![],
            sparks: vec![],
            stats: Stats::default(),
            buffered: None,
            worker: None,
            upload_lights: false,
            worker_ms: 0.,
        }
    }
}
pub struct Picture<'a> {
    pub frame: &'a Frame,
    pub chart: &'a Chart,
    pub camera: Camera,
    pub neighbors: &'a [Other],
    pub crowd: usize,
    pub stress: bool,
    pub hit: f32,
    pub reef: f32,
    pub photosensitive: bool,
    pub act: ship::crew::Act,
    pub signal_age: f32,
    pub signal_tag: u32,
    pub festival_time: f32,
}
impl Stage {
    pub fn lights(&self) -> &[[f32; 4]] {
        self.buffered.as_ref().map_or(&[], |b| b.lights.as_slice())
    }
    fn parade(&mut self, p: &Picture<'_>) {
        let n = p.crowd.min(MAX_SHIPS);
        self.upload_lights = false;
        if n == 0 {
            self.worker = None;
            self.buffered = None;
            return;
        }
        if self.buffered.as_ref().is_some_and(|x| x.count != n) {
            self.buffered = None;
        }
        if let Some(rx) = &self.worker {
            match rx.try_recv() {
                Ok((armada, ms)) => {
                    if armada.count == n {
                        self.worker_ms = ms;
                        self.buffered = Some(armada);
                        self.upload_lights = true;
                    }
                    self.worker = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.worker = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        // One outstanding batch. The light pass advances the exact submitted
        // orbits on the GPU in between CPU hull-selection jobs.
        if self.worker.is_none() {
            let map = p.chart.clone();
            let camera = p.camera;
            let costs = self.fit.costs;
            let t = p.frame.time;
            let (tx, rx) = mpsc::sync_channel(1);
            self.worker = Some(rx);
            rayon::spawn(move || {
                #[cfg(not(target_arch = "wasm32"))]
                let start = std::time::Instant::now();
                #[cfg(target_arch = "wasm32")]
                let clock = {
                    use wasm_bindgen::JsCast;
                    js_sys::Reflect::get(&js_sys::global(), &"performance".into())
                        .ok()
                        .map(|v| v.unchecked_into::<web_sys::Performance>())
                };
                #[cfg(target_arch = "wasm32")]
                let start = clock.as_ref().map_or(0., |c| c.now());
                let batch = flotilla(n, &map, camera, t, &costs);
                #[cfg(not(target_arch = "wasm32"))]
                let ms = start.elapsed().as_secs_f32() * 1000.;
                #[cfg(target_arch = "wasm32")]
                let ms = clock.map_or(0., |c| (c.now() - start) as f32);
                let _ = tx.send((batch, ms));
            });
        }
        if let Some(armada) = &self.buffered {
            self.stats.simulated = armada.count as u32;
            self.stats.threads = armada.jobs;
            self.stats.visible = armada.visible.len() as u32;
            self.stats.job_ms = self.worker_ms;
            for &(index, item) in &armada.visible {
                self.bins[index].push(item);
                let pos = item.pose.w_axis.truncate();
                let distance = pos.distance(p.camera.eye);
                if distance < 480. && self.sparks.len() < MAX_PARTICLES - 256 {
                    let stern = item.pose.z_axis.truncate();
                    let size = 1. - distance / 480.;
                    let mut at = pos + stern * 9.6;
                    at.y = wave(at.xz(), p.frame.time) + 0.32;
                    self.sparks.push(Puff {
                        p: at.extend(4.),
                        tint: Vec4::new(0.004, 0.26, 0.33, 0.02) * size,
                        size: Vec4::new(2.3, 6.1, -stern.x.atan2(stern.z), pos.x * 0.003),
                    });
                }
            }
        }
    }
    pub fn assemble(&mut self, p: &Picture<'_>, w: u32, h: u32, srgb: bool) -> Globals {
        let f = p.frame;
        let cam = p.camera;
        let t = f.time;
        self.stats = Stats::default();
        self.groups.clear();
        self.items.clear();
        self.sparks.clear();
        self.bins.iter_mut().for_each(Vec::clear);
        let width = w as f32;
        let height = h as f32;
        let mut ship_pose = pose(f.ship);
        if !f.alive() {
            let k = (1. - f.sinking / 2.5).clamp(0., 1.);
            ship_pose *=
                Mat4::from_translation(-Vec3::Y * (6. * k * k)) * Mat4::from_rotation_z(0.29 * k);
        }
        let hull = Instance {
            pose: ship_pose,
            props: Vec4::new(
                if f.dimmed { 0.11 } else { 1. },
                if cam.under_sail {
                    p.reef.max(0.61)
                } else {
                    p.reef
                },
                f.ship.flash * 1.5,
                f.cargo as f32,
            ),
        };
        if p.crowd == 0 || cam.eye.distance(f.ship.xyz()) < 220. {
            self.bins[FLAGSHIP].push(hull);
            if cam.eye.distance(f.ship.xyz()) < 130. {
                self.bins[COMPANY].push(Instance {
                    pose: hull.pose * self.fit.crew,
                    props: Vec4::new(1., 0., 0., f.cargo as f32),
                });
            }
        }
        let mut ports = [Vec4::new(8000., 8000., 1., 0.); 4];
        for (i, v) in f.enemies.iter().enumerate() {
            let d = cam.eye.distance(v.xyz());
            let lod = if d < 55. {
                0
            } else if d < 172. {
                1
            } else if d < 540. {
                2
            } else {
                3
            };
            let a = forward(v.yaw);
            ports[i] = Vec4::new(v.x, v.z, a.x, a.y);
            let other = Instance {
                pose: pose(*v),
                props: Vec4::new(1., 0., 1.6 * v.flash, 0.),
            };
            self.bins[4 + lod].push(other);
            if d < 90. {
                self.bins[ENEMY_WATCH].push(Instance {
                    pose: other.pose * self.fit.enemy_watch,
                    ..other
                });
            }
        }
        for (i, v) in p.neighbors.iter().enumerate() {
            // Foreign ships have no local collision shape. Fade their
            // presence down to the mast light when the two hulls overlap.
            if v.pos.distance_squared(f.ship.pos()) < 8. * 8. {
                continue;
            }
            let d = cam.eye.xz().distance(v.pos);
            let lod = if d < 53. {
                0
            } else if d < 144. {
                1
            } else {
                2
            };
            let at = xyz(v.pos, f.wave(v.pos));
            if i + f.enemies.len() < 4 {
                let a = forward(v.yaw);
                ports[i + f.enemies.len()] = Vec4::new(v.pos.x, v.pos.y, a.x, a.y);
            }
            let other = Instance {
                pose: Mat4::from_rotation_translation(Quat::from_rotation_y(-v.yaw), at),
                props: Vec4::new(v.lit, 0., 0., v.cargo as f32),
            };
            self.bins[lod].push(other);
            if d < 90. {
                self.bins[WATCH].push(Instance {
                    pose: other.pose * self.fit.watch,
                    ..other
                });
            }
        }
        let mut mirror = [false; MODELS];
        let mut shade = [false; MODELS];
        mirror[FLAGSHIP] = true;
        shade[FLAGSHIP] = true;
        shade[COMPANY] = true;
        mirror[..8].copy_from_slice(&[true, true, true, false, true, true, true, false]);
        shade[..8].copy_from_slice(&[true, true, false, false, true, true, false, false]);
        let sand = std::array::from_fn(|i| {
            let island = p.chart.islands[i];
            let center = xyz(island.pos, 0.);
            let d = center.distance(cam.eye) - island.radius;
            if (p.crowd == 0 || d < 1700.)
                && (d < 145.
                    || cam.visible(
                        center + Vec3::Y * island.height * 0.5,
                        island.radius.max(island.height * 0.85),
                    ))
            {
                let lod = if d < 128. {
                    0
                } else if d < 455. {
                    1
                } else {
                    2
                };
                let k = 8 + i * 3 + lod;
                self.bins[k].push(Instance {
                    pose: Mat4::IDENTITY,
                    props: Vec4::new(1., 0., 0., -1.),
                });
                mirror[k] = d < 580.;
                shade[k] = d < 130. && p.crowd == 0;
            }
            Vec4::new(island.pos.x, island.pos.y, island.radius, island.height)
        });
        let beacon = xyz(p.chart.islands[0].pos, 0.) + coast::beacon();
        let lamps = std::array::from_fn(|i| {
            if f.dawn() || p.crowd > 0 {
                return Vec4::new(5000., 0., 5000., 0.);
            }
            let loc = p.chart.stations[i];
            let base = xyz(loc, f.wave(loc));
            let d = base.distance(cam.eye);
            let k = LAMP
                + if d < 100. {
                    0
                } else if d < 379. {
                    1
                } else {
                    2
                };
            let intensity = if f.taken[i] { 0.04 } else { 1. };
            self.bins[k].push(Instance {
                pose: Mat4::from_rotation_translation(
                    Quat::from_rotation_y(t * 0.235 + i as f32),
                    base,
                ),
                props: Vec4::new(intensity, 0., 0., -1.),
            });
            mirror[k] = true;
            shade[k] = k == LAMP;
            (base + Vec3::Y * 5.).extend(intensity)
        });
        self.parade(p);
        for (k, bin) in self.bins.iter().enumerate() {
            if bin.is_empty() {
                continue;
            }
            let start = self.items.len() as u32;
            self.items.extend_from_slice(bin);
            self.groups.push(Batch {
                model: k,
                span: start..self.items.len() as u32,
                mirror: mirror[k],
                shadow: shade[k],
            });
        }
        puffs(
            p,
            &mut self.sparks,
            beacon,
            lamps,
            ship_pose,
            &self.fit.lanterns,
            self.fit.sprites,
        );
        self.stats.instances = self.items.len() as u32;
        self.stats.particles = self.sparks.len() as u32;
        let lightning = if p.photosensitive {
            0.
        } else {
            let k = t.rem_euclid(11.7);
            f.storm
                * (0.85 * (-((k - 1.37) * 22.).powi(2)).exp()
                    + 0.55 * (-((k - 1.63) * 7.).powi(2)).exp())
        };
        Globals {
            vp: cam.view,
            inv: cam.inv,
            shade: cam.light_matrix(f.ship.xyz()),
            eye: cam.eye.extend(t),
            sun: cam.sun.extend(f.storm),
            size: Vec4::new(width, height, 1. / width, 1. / height),
            ship: f.ship.xyz().extend(f.light()),
            helm: forward(f.ship.yaw)
                .extend(f.ship.speed)
                .extend(f.sail as f32),
            wind: p.chart.wind(t).extend(cam.night).extend(cam.morning),
            solar: cam.solar.extend(1. - cam.night),
            weather: if f.dawn() {
                Vec2::splat(6000.)
            } else {
                storm_center(f.storm_time())
            }
            .extend(f.storm)
            .extend(lightning),
            light: beacon.extend(1.),
            right: cam.right4(),
            up: cam.up.extend(0.),
            fx: Vec4::new(
                1. - 0.08 * cam.night,
                p.hit,
                (p.crowd > 0) as u8 as f32,
                srgb as u8 as f32,
            ),
            festival: self.buffered.as_ref().map_or(Vec4::ZERO, |b| {
                Vec4::new(
                    b.radius,
                    (t - b.time).max(0.),
                    p.festival_time,
                    p.signal_age,
                )
            }),
            bones: ship::crew::pose(f, p.act),
            waves: chart::SWELL,
            lamps,
            sand,
            trail: self.trail.points(f),
            ports,
            skies: self.fit.skies,
        }
    }
}
