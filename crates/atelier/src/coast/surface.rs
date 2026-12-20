//! Field to mesh: surface nets, quadric simplification, then painted vertices.
//! Simplifying a dense net spends triangles on ledges and silhouettes.
use super::{field::Field, grain, kit::Kit};
use crate::STONE;
use glam::{DMat3, DVec3, IVec3, Vec3, ivec3, vec3};
use std::{cmp::Reverse, collections::BinaryHeap};

pub struct Net {
    pub pos: Vec<Vec3>,
    pub tri: Vec<[u32; 3]>,
}

const FLOOR: f32 = -4.2;

/// Walks the surface outward from the wading shelf, sampling only the cells it
/// crosses: a few percent of the volume, and crumbs in the air are never met.
/// Each of `passes` pulls the vertices closer onto the field's true ledges.
pub fn extract(f: &Field, cell: f32, passes: usize) -> Net {
    let half = f.radius * 1.16;
    let low = Vec3::new(-half, FLOOR, -half);
    let dim = ivec3(
        (half * 2.0 / cell) as i32 + 2,
        ((f.height * 1.16 + 5.0 - FLOOR) / cell) as i32 + 2,
        (half * 2.0 / cell) as i32 + 2,
    );
    let at = |c: IVec3| (c.x + dim.x * (c.z + dim.z * c.y)) as usize;
    let mut value = vec![f32::NAN; (dim.x * dim.y * dim.z) as usize];
    let mut sample = |c: IVec3| {
        let v = &mut value[at(c)];
        if v.is_nan() {
            *v = f.at(low + c.as_vec3() * cell);
        }
        *v
    };
    let corner = |i: usize| ivec3(i as i32 & 1, i as i32 >> 1 & 1, i as i32 >> 2 & 1);
    let mut seed = ((vec3(f.radius, 0.0, 0.0) - low) / cell)
        .as_ivec3()
        .with_y(dim.y - 2);
    while seed.y > 0 && sample(seed) >= 0.0 {
        seed.y -= 1;
    }
    let mut seen = vec![false; (dim.x * dim.y * dim.z) as usize];
    seen[at(seed)] = true;
    let mut front = vec![seed];
    let mut cells = vec![];
    while let Some(c) = front.pop() {
        let v: [f32; 8] = std::array::from_fn(|i| sample(c + corner(i)));
        cells.push((c, v));
        for bit in [1usize, 2, 4] {
            for side in [0, bit] {
                let mut face = (0..8).filter(|i| i & bit == side).map(|i| v[i] < 0.0);
                let first = face.next();
                let next = if side == 0 {
                    c - corner(bit)
                } else {
                    c + corner(bit)
                };
                let room = next.cmpge(IVec3::ZERO).all() && next.cmplt(dim - 1).all();
                if room && !seen[at(next)] && face.any(|i| Some(i) != first) {
                    seen[at(next)] = true;
                    front.push(next);
                }
            }
        }
    }
    cells.sort_unstable_by_key(|(c, _)| at(*c));
    let mut net = Net {
        pos: Vec::with_capacity(cells.len()),
        tri: Vec::with_capacity(cells.len() * 2),
    };
    let mut cellv = vec![u32::MAX; seen.len()];
    for (c, v) in &cells {
        let (mut sum, mut n) = (Vec3::ZERO, 0.0);
        for i in 0..8usize {
            for bit in [1usize, 2, 4] {
                let j = i | bit;
                if j != i && (v[i] < 0.0) != (v[j] < 0.0) {
                    let (a, b) = (corner(i).as_vec3(), corner(j).as_vec3());
                    sum += a.lerp(b, v[i] / (v[i] - v[j]));
                    n += 1.0;
                }
            }
        }
        let mut p = low + (c.as_vec3() + sum / n) * cell;
        for _ in 0..passes {
            let g = f.gradient(p, cell * 0.25);
            let step = g * (f.at(p) / g.length_squared().max(0.2));
            p -= step.clamp_length_max(cell * 0.4);
        }
        cellv[at(*c)] = net.pos.len() as u32;
        net.pos.push(p);
    }
    for (c, v) in cells.iter().filter(|(c, _)| c.min_element() > 0) {
        let here = v[0] < 0.0;
        for (bit, u, w) in [
            (1, IVec3::Y, IVec3::Z),
            (2, IVec3::Z, IVec3::X),
            (4, IVec3::X, IVec3::Y),
        ] {
            if here == (v[bit] < 0.0) {
                continue;
            }
            let mut q = [*c - u - w, *c - w, *c, *c - u].map(|c| cellv[at(c)]);
            if q.contains(&u32::MAX) {
                continue;
            }
            if !here {
                q.reverse();
            }
            let d = q.map(|i| net.pos[i as usize]);
            if d[0].distance_squared(d[2]) > d[1].distance_squared(d[3]) {
                q.rotate_left(1);
            }
            net.tri.push([q[0], q[1], q[2]]);
            net.tri.push([q[0], q[2], q[3]]);
        }
    }
    net.grounded()
}

impl Net {
    /// Drop crumbs the noise left hanging in the air, and sealed voids.
    fn grounded(mut self) -> Self {
        let mut root: Vec<u32> = (0..self.pos.len() as u32).collect();
        fn find(root: &mut [u32], mut i: u32) -> u32 {
            while root[i as usize] != i {
                root[i as usize] = root[root[i as usize] as usize];
                i = root[i as usize];
            }
            i
        }
        for [a, b, c] in &self.tri {
            for other in [b, c] {
                let (x, y) = (find(&mut root, *a), find(&mut root, *other));
                root[x as usize] = y;
            }
        }
        let mut low = vec![f32::MAX; self.pos.len()];
        for (i, p) in self.pos.iter().enumerate() {
            let r = find(&mut root, i as u32) as usize;
            low[r] = low[r].min(p.y);
        }
        self.tri
            .retain(|t| low[find(&mut root, t[0]) as usize] < -1.0);
        self
    }

    /// Garland–Heckbert edge collapse down to `target` triangles.
    pub fn simplify(self, target: usize) -> Self {
        Simplifier::new(self).run(target)
    }

    pub fn clothe(&self, f: &Field, kit: &mut Kit) {
        let mut smooth = vec![Vec3::ZERO; self.pos.len()];
        let normal = |t: &[u32; 3]| {
            let [a, b, c] = t.map(|i| self.pos[i as usize]);
            (b - a).cross(c - a)
        };
        for t in &self.tri {
            let n = normal(t);
            // Area weights, tamed so one long facet cannot dominate a corner.
            let n = n / n.length().max(1e-6).sqrt();
            for i in t {
                smooth[*i as usize] += n;
            }
        }
        let smooth: Vec<Vec3> = smooth.iter().map(|n| n.normalize_or(Vec3::Y)).collect();
        // The field still knows the weathering that simplification removed.
        let carved: Vec<Vec3> = self
            .pos
            .iter()
            .map(|p| f.gradient(*p, 0.3 * f.scale).normalize_or(Vec3::Y))
            .collect();
        let mut shared = vec![[u32::MAX; 2]; self.pos.len()];
        for (i, t) in self.tri.iter().enumerate() {
            let face = normal(t).normalize_or_zero();
            if face == Vec3::ZERO {
                continue;
            }
            let p = t.map(|i| self.pos[i as usize]);
            // Judge the ground cover by the true slope so it survives simplification.
            let slope = face + t.iter().map(|i| carved[*i as usize]).sum::<Vec3>() / 3.0;
            let mat = f.cover((p[0] + p[1] + p[2]) / 3.0, slope.normalize_or(face));
            let tint = 0.96 + 0.08 * grain::unit(i as u32);
            let trust = kit.pick(0.45, 0.45, 0.0);
            let v = t.map(|i| {
                let (at, n) = (self.pos[i as usize], smooth[i as usize]);
                let slot = (mat == crate::SAND) as usize;
                if mat != STONE && shared[i as usize][slot] != u32::MAX {
                    return shared[i as usize][slot];
                }
                // Rock keeps a trace of its facets; sand and turf stay soft.
                let (n, k) = if mat == STONE {
                    (n * 0.35 + face * 0.3 + carved[i as usize] * trust, tint)
                } else {
                    (n, 1.0)
                };
                let (own, c) = f.paint(at, n.normalize_or(face));
                let c = if own == mat || mat == STONE {
                    c
                } else {
                    f.paint(at, Vec3::Y).1
                };
                let made = kit.put(at, n, c * k, mat, [at.x + at.y * 0.3, at.z], 0.0);
                if mat != STONE {
                    shared[i as usize][slot] = made;
                }
                made
            });
            kit.mesh.tri(v[0], v[1], v[2]);
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Quadric {
    a: DMat3,
    b: DVec3,
    c: f64,
}

impl Quadric {
    fn plane(n: DVec3, p: DVec3, w: f64) -> Self {
        let d = -n.dot(p);
        Self {
            a: DMat3::from_cols(n * n.x, n * n.y, n * n.z) * w,
            b: n * d * w,
            c: d * d * w,
        }
    }
    fn plus(self, o: Self) -> Self {
        Self {
            a: self.a + o.a,
            b: self.b + o.b,
            c: self.c + o.c,
        }
    }
    fn error(&self, p: DVec3) -> f64 {
        (p.dot(self.a * p) + 2.0 * self.b.dot(p) + self.c).max(0.0)
    }
    /// Best point near the edge a-b, falling back to the edge itself.
    fn solve(&self, a: DVec3, b: DVec3) -> (DVec3, f64) {
        let mut best = [a, b, (a + b) * 0.5]
            .map(|p| (p, self.error(p)))
            .into_iter()
            .min_by(|x, y| x.1.total_cmp(&y.1))
            .unwrap();
        let trace = self.a.x_axis.x + self.a.y_axis.y + self.a.z_axis.z;
        if self.a.determinant() > 1e-4 * trace.powi(3) {
            let p = self.a.inverse() * -self.b;
            if p.distance_squared((a + b) * 0.5) < a.distance_squared(b) {
                best = (p, self.error(p));
            }
        }
        best
    }
}

type Entry = Reverse<(u32, u32, u32, u32, u32)>;

struct Simplifier {
    pos: Vec<DVec3>,
    tri: Vec<[u32; 3]>,
    alive: Vec<bool>,
    fans: Vec<Vec<u32>>,
    quadric: Vec<Quadric>,
    stamp: Vec<u32>,
    heap: BinaryHeap<Entry>,
    /// Least agreement allowed between a face's normals before and after a collapse.
    strict: f64,
}

impl Simplifier {
    fn new(net: Net) -> Self {
        let pos: Vec<DVec3> = net.pos.iter().map(|p| p.as_dvec3()).collect();
        let mut fans = vec![Vec::with_capacity(8); pos.len()];
        let mut quadric = vec![Quadric::default(); pos.len()];
        let mut edges = Vec::with_capacity(net.tri.len() * 3);
        for (i, t) in net.tri.iter().enumerate() {
            let [a, b, c] = t.map(|i| pos[i as usize]);
            let n = (b - a).cross(c - a);
            let area = n.length();
            let q = Quadric::plane(n.normalize_or_zero(), a, area);
            for k in 0..3 {
                fans[t[k] as usize].push(i as u32);
                quadric[t[k] as usize] = quadric[t[k] as usize].plus(q);
                let (u, v) = (t[k], t[(k + 1) % 3]);
                edges.push((u.min(v), u.max(v), i as u32));
            }
        }
        edges.sort_unstable();
        let mut s = Self {
            stamp: vec![0; pos.len()],
            alive: vec![true; net.tri.len()],
            tri: net.tri,
            heap: BinaryHeap::with_capacity(edges.len()),
            strict: 0.25,
            pos,
            fans,
            quadric,
        };
        for group in edges.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)) {
            let (u, v, face) = group[0];
            if group.len() == 1 {
                // Hold the submerged rim in place.
                let (a, b) = (s.pos[u as usize], s.pos[v as usize]);
                let t = s.tri[face as usize].map(|i| s.pos[i as usize]);
                let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
                let side = (b - a).cross(n).normalize_or_zero();
                let q = Quadric::plane(side, a, a.distance_squared(b) * 4.0);
                s.quadric[u as usize] = s.quadric[u as usize].plus(q);
                s.quadric[v as usize] = s.quadric[v as usize].plus(q);
            }
        }
        for group in edges.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)) {
            s.offer(group[0].0, group[0].1);
        }
        s
    }

    fn offer(&mut self, a: u32, b: u32) {
        let (u, v) = (a.min(b), a.max(b));
        let (p, q) = (self.pos[u as usize], self.pos[v as usize]);
        let joint = self.quadric[u as usize].plus(self.quadric[v as usize]);
        // The length term keeps flat ground in well-shaped triangles.
        let cost = joint.solve(p, q).1 + 6e-5 * p.distance_squared(q).powi(2);
        self.heap.push(Reverse((
            (cost as f32).to_bits(),
            u,
            v,
            self.stamp[u as usize],
            self.stamp[v as usize],
        )));
    }

    fn ring(&self, v: u32, r: &mut Vec<u32>) {
        r.clear();
        for f in &self.fans[v as usize] {
            r.extend(self.tri[*f as usize].iter().filter(|i| **i != v));
        }
        r.sort_unstable();
        r.dedup();
    }

    /// Moving `v` to `to` must not fold any surviving face.
    fn folds(&self, v: u32, other: u32, to: DVec3) -> bool {
        self.fans[v as usize].iter().any(|f| {
            let t = self.tri[*f as usize];
            if t.contains(&other) {
                return false;
            }
            let old = t.map(|i| self.pos[i as usize]);
            let new = t.map(|i| if i == v { to } else { self.pos[i as usize] });
            let n = |t: [DVec3; 3]| (t[1] - t[0]).cross(t[2] - t[0]);
            let (a, b) = (n(old), n(new));
            let long = (0..3)
                .map(|i| new[i].distance_squared(new[(i + 1) % 3]))
                .fold(0.0, f64::max);
            let turn = a.normalize_or_zero().dot(b.normalize_or_zero());
            b.length() < 0.05 * long * (self.strict + 0.75) || turn < self.strict
        })
    }

    fn run(mut self, target: usize) -> Net {
        let mut left = self.tri.len();
        let (mut ru, mut rv) = (vec![], vec![]);
        while left > target {
            let Some(Reverse((_, u, v, su, sv))) = self.heap.pop() else {
                // Every remaining edge was refused once: ask again, less strictly.
                self.strict -= 0.25;
                if self.strict < -0.1 {
                    break;
                }
                for i in (0..self.tri.len())
                    .filter(|i| self.alive[*i])
                    .collect::<Vec<_>>()
                {
                    let [a, b, c] = self.tri[i];
                    self.offer(a, b);
                    self.offer(b, c);
                    self.offer(c, a);
                }
                continue;
            };
            if self.stamp[u as usize] != su || self.stamp[v as usize] != sv {
                continue;
            }
            self.ring(u, &mut ru);
            self.ring(v, &mut rv);
            let common = ru.iter().filter(|i| rv.binary_search(i).is_ok()).count();
            if common > 2 && self.strict > 0.1 {
                continue;
            }
            let joint = self.quadric[u as usize].plus(self.quadric[v as usize]);
            let (to, _) = joint.solve(self.pos[u as usize], self.pos[v as usize]);
            if self.folds(u, v, to) || self.folds(v, u, to) {
                continue;
            }
            self.pos[u as usize] = to;
            self.quadric[u as usize] = joint;
            self.stamp[u as usize] += 1;
            self.stamp[v as usize] = u32::MAX;
            for f in std::mem::take(&mut self.fans[v as usize]) {
                let t = &mut self.tri[f as usize];
                if t.contains(&u) {
                    self.alive[f as usize] = false;
                    left -= 1;
                } else {
                    *t = t.map(|i| if i == v { u } else { i });
                    self.fans[u as usize].push(f);
                }
            }
            let alive = &self.alive;
            self.ring(u, &mut ru);
            for i in ru.iter().chain([&u]) {
                self.fans[*i as usize].retain(|f| alive[*f as usize]);
            }
            self.ring(u, &mut ru);
            for i in &ru {
                self.offer(u, *i);
            }
        }
        let mut remap = vec![u32::MAX; self.pos.len()];
        let mut net = Net {
            pos: vec![],
            tri: vec![],
        };
        for (t, _) in self.tri.iter().zip(&self.alive).filter(|(_, a)| **a) {
            net.tri.push(t.map(|i| {
                if remap[i as usize] == u32::MAX {
                    remap[i as usize] = net.pos.len() as u32;
                    net.pos.push(self.pos[i as usize].as_vec3());
                }
                remap[i as usize]
            }));
        }
        net
    }
}
