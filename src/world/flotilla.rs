//! Circular exhibition lanes. The CPU and GPU share positions and angular
//! velocity, so the renderer only rotates the submitted point between jobs.
use super::*;
use std::f32::consts::TAU;
use std::sync::atomic::{AtomicUsize, Ordering};

const PITCH: f32 = 22.;
const RING_STEP: f32 = 20.;
const INNER: f32 = 80.;
const SPEED: f32 = 4.3;
const TRIANGLES: usize = 1_900_000;
// Existing LOD1 participates in colour, reflection, and shadow. LOD2
// participates in colour and reflection. LOD3 is colour only.
fn passes(model: usize) -> usize {
    match model % 4 {
        1 => 3,
        2 => 2,
        _ => 1,
    }
}

pub(super) struct Armada {
    pub(super) visible: Vec<(usize, Instance)>,
    pub(super) count: usize,
    pub(super) jobs: u32,
    pub(super) lights: Vec<[f32; 4]>,
    pub(super) time: f32,
    pub(super) radius: f32,
}
struct Ring {
    first: usize,
    count: usize,
    radius: f32,
    omega: f32,
    phase: f32,
}
fn rings(n: usize) -> Vec<Ring> {
    let mut result = Vec::new();
    let mut first = 0;
    while first < n {
        let lane = result.len();
        let radius = INNER + RING_STEP * lane as f32;
        let count = ((TAU * radius / PITCH).floor() as usize).min(n - first);
        result.push(Ring {
            first,
            count,
            radius,
            omega: SPEED / radius * if lane % 3 == 2 { -1. } else { 1. },
            phase: rand(lane as u32 + 9147) * TAU,
        });
        first += count;
    }
    result
}
fn point(ring: &Ring, slot: usize, t: f32) -> [f32; 4] {
    let id = (ring.first + slot) as u32;
    let spacing = TAU / ring.count as f32;
    // Jitter is smaller than two metres even on the partially filled last
    // ring. Radial spacing remains exact, including counter-rotating lanes.
    let angle = spacing * slot as f32
        + ring.phase
        + ring.omega * t
        + (rand(id + 19) - 0.5) * (1.6 / ring.radius);
    let (s, c) = angle.sin_cos();
    [ring.radius * c, ring.radius * s, ring.omega, rand(id + 81)]
}
/// Triangles of each procedural ship model, as the game builds them without the pak.
#[cfg(test)]
fn costs() -> &'static [usize; 8] {
    use std::sync::OnceLock;
    static COSTS: OnceLock<[usize; 8]> = OnceLock::new();
    COSTS.get_or_init(|| {
        std::array::from_fn(|i| {
            // Match the actual ship geometry. LOD0 is never used here.
            if i % 4 == 0 {
                0
            } else {
                ship::ship(i >= 4, (i % 4) as u8).indices.len() / 3
            }
        })
    })
}
/// `cost` is the triangle count of each ship model in use. LOD0 is never used here.
pub(super) fn flotilla(n: usize, map: &Chart, camera: Camera, t: f32, cost: &[usize; 8]) -> Armada {
    let count = n.min(MAX_SHIPS);
    let time = if t.is_finite() { t.max(0.) } else { 0. };
    let lanes = rings(count);
    let radius = lanes.last().map_or(0., |ring| ring.radius);
    let seen = AtomicUsize::new(0);
    let chunks: Vec<_> = lanes
        .par_iter()
        .map(|ring| {
            if let Some(worker) = rayon::current_thread_index() {
                seen.fetch_or(1 << (worker % usize::BITS as usize), Ordering::Relaxed);
            }
            let obstacles: Vec<_> = map
                .islands
                .iter()
                .filter(|island| (island.pos.length() - ring.radius).abs() < island.radius + 10.)
                .collect();
            let mut lights = Vec::with_capacity(ring.count);
            let mut bodies = Vec::new();
            for slot in 0..ring.count {
                let id = (ring.first + slot) as u32;
                let mut light = point(ring, slot, time);
                let [x, z, omega, seed] = light;
                let covered = obstacles.iter().any(|island| {
                    island.pos.distance_squared(Vec2::new(x, z)) < (island.radius + 10.).powi(2)
                });
                if covered {
                    light[3] = -1. - seed;
                }
                lights.push(light);
                let pos = Vec2::new(x, z);
                let distance = xyz(pos, 5.).distance(camera.eye);
                let shift = 0.92 + 0.16 * seed;
                if distance > 1800. * shift
                    || distance < 6.
                    || !camera.visible(xyz(pos, 5.), 11.)
                    || covered
                {
                    continue;
                }
                let lod = if distance < 75. * shift {
                    1
                } else if distance < 190. * shift {
                    2
                } else {
                    3
                };
                let index = lod + if id.is_multiple_of(6) { 4 } else { 0 };
                let direction = Vec2::new(-z, x) * omega.signum();
                let vessel = Vessel {
                    x,
                    y: wave(pos, time),
                    z,
                    yaw: chart::bearing(direction),
                    roll: 0.035 * (time * 1.2 + seed * TAU).sin(),
                    speed: SPEED,
                    ..Vessel::default()
                };
                let instance = Instance {
                    pose: pose(vessel),
                    props: Vec4::new(1., 0., 0., (id % 5) as f32),
                };
                bodies.push((distance, id, index, instance));
            }
            (lights, bodies)
        })
        .collect();
    let mut lights = Vec::with_capacity(count);
    let mut candidates = Vec::new();
    for (points, bodies) in chunks {
        lights.extend(points);
        candidates.extend(bodies);
    }
    // Spend the polygon budget on the closest visible hulls first. Stable
    // ID breaks ties independently of Rayon scheduling.
    candidates.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut used = 0;
    let mut visible = Vec::with_capacity(candidates.len());
    for (_, _, model, instance) in candidates {
        let expense = cost[model] * passes(model);
        if used + expense > TRIANGLES {
            continue;
        }
        used += expense;
        visible.push((model, instance));
    }
    Armada {
        visible,
        count,
        jobs: seen.load(Ordering::Relaxed).count_ones(),
        lights,
        time,
        radius,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_requested_ship_has_a_light_and_a_safe_lane() {
        for n in [0, 1, 1_000, 10_000, 100_000] {
            let lanes = rings(n);
            assert_eq!(lanes.iter().map(|r| r.count).sum::<usize>(), n);
            for ring in lanes {
                let positions: Vec<_> = (0..ring.count).map(|i| point(&ring, i, 0.)).collect();
                for i in 0..positions.len() {
                    let p = Vec2::from_array([positions[i][0], positions[i][1]]);
                    assert!((p.length() - ring.radius).abs() < 0.002);
                    assert!((positions[i][2].abs() * ring.radius - SPEED).abs() < 0.0001);
                    if positions.len() > 1 {
                        let q = positions[(i + 1) % positions.len()];
                        assert!(p.distance(Vec2::new(q[0], q[1])) > 20.);
                    }
                }
            }
        }
        for (n, low, high) in [
            (1_000, 350., 450.),
            (10_000, 1100., 1300.),
            (100_000, 3650., 3850.),
        ] {
            let r = rings(n).last().unwrap().radius;
            assert!((low..high).contains(&r), "{n}: {r}");
        }
    }
    #[test]
    fn gpu_rotation_and_tangent_match_the_cpu_lanes() {
        for ring in rings(1_000) {
            let a = point(&ring, 0, 7.);
            let b = point(&ring, 0, 7.25);
            let rotated = glam::Mat2::from_angle(a[2] * 0.25) * Vec2::new(a[0], a[1]);
            assert!(rotated.distance(Vec2::new(b[0], b[1])) < 0.001);
        }
    }
    #[test]
    fn hulls_stay_out_of_land_and_within_the_polygon_budget() {
        let map = Chart::new(2026);
        let camera = Camera::new(
            Vec3::new(0., 140., 450.),
            Vec3::ZERO,
            1.1,
            16. / 9.,
            Vec3::Y,
        );
        costs();
        let started = std::time::Instant::now();
        let a = flotilla(100_000, &map, camera, 40., costs());
        eprintln!(
            "100000 lamps / {} hulls / {} workers / {:.3} ms",
            a.visible.len(),
            a.jobs,
            started.elapsed().as_secs_f64() * 1000.
        );
        assert!(a.lights.iter().any(|v| v[3] < 0.));
        assert!(a.lights.iter().all(|v| v.iter().all(|x| x.is_finite())));
        assert_eq!(a.lights.len(), 100_000);
        assert_eq!(a.count, 100_000);
        let costs = costs();
        assert!(
            a.visible
                .iter()
                .map(|(model, _)| costs[*model] * passes(*model))
                .sum::<usize>()
                <= TRIANGLES
        );
        assert!(!a.visible.is_empty());
        for (_, instance) in a.visible {
            let center = instance.pose.w_axis;
            let pos = Vec2::new(center.x, center.z);
            assert!(
                map.islands
                    .iter()
                    .all(|i| i.pos.distance(pos) >= i.radius + 10.)
            );
            assert!(instance.pose.is_finite());
        }
    }
}
