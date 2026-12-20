use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Event {
    Normal,
    Split,
    Reseed,
    Churn,
}
#[derive(Clone, Copy)]
struct Case {
    n: usize,
    k: usize,
    seed: u64,
    guard: bool,
    event: Event,
    ticks: usize,
    hz: usize,
}
fn advance(p: &mut [Vector3], v: &mut [Vector3], dt: f32) {
    let width = side(p.len());
    for (x, u) in p.iter_mut().zip(v) {
        for (a, b) in [(&mut x.x, &mut u.x), (&mut x.z, &mut u.z)] {
            *a += *b * dt;
            if *a < 0. {
                *a = -*a;
                *b = -*b;
            }
            if *a > width {
                *a = 2. * width - *a;
                *b = -*b;
            }
        }
    }
}

// Accept surviving edges first, then mutual offers, then unilateral offers.
// A disconnect from either endpoint wins over a simultaneous request.
fn admit(want: &Graph, old: &Graph, k: usize, r: &mut Rng) -> Graph {
    let mut next = vec![vec![]; want.len()];
    let mut offers = Vec::new();
    for (i, peers) in want.iter().enumerate() {
        for &j in peers {
            let both = want[j].contains(&i);
            if both && j < i {
                continue;
            }
            if old[i].contains(&j) {
                if both {
                    next[i].push(j);
                    next[j].push(i);
                }
            } else {
                offers.push((!both, r.next(), i, j));
            }
        }
    }
    offers.sort_unstable();
    for (_, _, i, j) in offers {
        if next[i].len() < k && next[j].len() < k {
            next[i].push(j);
            next[j].push(i);
        }
    }
    for a in &mut next {
        a.sort_unstable();
        assert!(a.len() <= k);
    }
    next
}

fn components(g: &Graph, active: &[bool]) -> (usize, usize, usize) {
    let mut seen = vec![false; g.len()];
    let (mut count, mut largest, mut isolated) = (0, 0, 0);
    for i in 0..g.len() {
        if seen[i] || !active[i] {
            continue;
        }
        count += 1;
        isolated += g[i].is_empty() as usize;
        let mut queue = vec![i];
        seen[i] = true;
        let mut size = 0;
        while let Some(j) = queue.pop() {
            size += 1;
            for &l in &g[j] {
                assert!(active[l] && l != j && g[l].contains(&j));
                if !seen[l] {
                    seen[l] = true;
                    queue.push(l);
                }
            }
        }
        largest = largest.max(size);
    }
    (count, largest, isolated)
}

// Evaluation only in motion. Join uses the same index for frozen directories.
pub(super) struct Grid {
    cells: Graph,
    width: usize,
}
impl Grid {
    pub(super) fn new(p: &[Vector3], active: &[bool]) -> Self {
        let width = (side(p.len()) / 10.) as usize + 1;
        let mut cells = vec![vec![]; width * width];
        for (i, x) in p.iter().enumerate() {
            if active[i] {
                cells[(x.z / 10.) as usize * width + (x.x / 10.) as usize].push(i);
            }
        }
        Self { cells, width }
    }
    pub(super) fn truth(&self, p: &[Vector3], i: usize, k: usize) -> (usize, Vec<usize>) {
        let mut a = Vec::with_capacity(96);
        let x = (p[i].x / 10.) as usize;
        let z = (p[i].z / 10.) as usize;
        let mut count = 0;
        let mut radius = 1;
        loop {
            // Every peer within 10*radius metres lies in this square.
            // Only expand when that disk cannot certify the exact top k.
            a.clear();
            let limit = (10 * radius) as f32;
            // At larger radii a subtraction can round a peer from just
            // beyond a cell boundary onto the cutoff. Include a guard cell.
            let span = radius + usize::from(radius > 1);
            let full = radius > self.width;
            for row in z.saturating_sub(span)..=(z + span).min(self.width - 1) {
                for col in x.saturating_sub(span)..=(x + span).min(self.width - 1) {
                    for &j in &self.cells[row * self.width + col] {
                        let d = distance(p, i, j);
                        if j != i && (d <= limit * limit || full) {
                            a.push((d, j));
                        }
                    }
                }
            }
            if radius == 1 {
                count = a.len();
            }
            if a.len() >= k || full {
                break;
            }
            radius *= 2;
        }
        if a.len() > k {
            a.select_nth_unstable_by(k, |x, y| x.partial_cmp(y).unwrap());
            a.truncate(k);
        }
        (count, a.into_iter().map(|(_, j)| j).collect())
    }
}
#[derive(Default)]
struct Totals {
    ticks: usize,
    nodes: usize,
    links: usize,
    near: usize,
    aoi: usize,
    inside: usize,
    largest: usize,
    isolated: usize,
    added: usize,
    lost: usize,
    cc: usize,
    last: usize,
    low: f64,
}
impl Totals {
    fn add(&mut self, p: &[Vector3], g: &Graph, prev: &Graph, active: &[bool], k: usize) {
        let (cc, largest, isolated) = components(g, active);
        let n = active.iter().filter(|&&a| a).count();
        let share = largest as f64 / n as f64;
        if self.ticks == 0 || share < self.low {
            self.low = share;
        }
        self.ticks += 1;
        self.nodes += n;
        self.largest += largest;
        self.isolated += isolated;
        self.cc += cc;
        self.last = cc;
        let grid = Grid::new(p, active);
        for (i, a) in g.iter().enumerate() {
            self.lost += prev[i].iter().filter(|j| !a.contains(j)).count();
            if !active[i] {
                assert!(a.is_empty());
                continue;
            }
            self.links += a.len();
            let (count, truth) = grid.truth(p, i, k);
            self.aoi += count;
            for &j in a {
                self.near += truth.contains(&j) as usize;
                self.inside += (distance(p, i, j) <= 100.) as usize;
                self.added += (!prev[i].contains(&j)) as usize;
            }
        }
    }
    fn print(&self, c: Case, phase: &str) {
        let n = self.nodes as f64;
        let t = self.ticks as f64;
        let mode = if c.guard { "guard" } else { "proximity" };
        println!("{},{},{mode},{},{},{:?},{phase},{},{:.2},{:.5},{:.6},{:.6},{:.6},{:.6},{:.6},{:.3},{},{:.6},{:.3},{:.3}",
            c.n,c.k,c.hz,c.seed,c.event,self.ticks,n/t,self.links as f64/n,self.near as f64/(n*c.k as f64),
            self.inside as f64/self.aoi as f64,self.inside as f64/self.links as f64,self.largest as f64/n,self.low,
            self.cc as f64/t,self.last,self.isolated as f64/n,self.added as f64/(2.*t),self.lost as f64/(2.*t));
    }
}

fn simulate(c: Case) {
    let Case {
        n,
        k,
        seed,
        guard,
        event,
        ticks,
        hz,
    } = c;
    let mut r = Rng(seed);
    let mut p = positions(n, &mut r);
    let mut v: Vec<_> = (0..n)
        .map(|_| {
            let speed = 20. * r.unit();
            let angle = TAU * r.unit();
            Vector3::new(speed * angle.cos(), 0., speed * angle.sin())
        })
        .collect();
    let sel = Selector::new(
        n,
        k,
        if guard {
            ConnectionMode::NodeListAoiGuard
        } else {
            ConnectionMode::NodeListProximity
        },
    );
    let mut graph: Graph = vec![vec![]; n];
    let mut totals = Totals::default();
    for step in 0..=ticks {
        let failed = step > 4 * hz && step <= 6 * hz;
        let split = failed && matches!(event, Event::Split | Event::Reseed);
        let active: Vec<_> = (0..n)
            .map(|i| !(failed && event == Event::Churn && i % 5 == 0))
            .collect();
        if step > 0 {
            advance(&mut p, &mut v, 1. / hz as f32);
        }
        let mut old = graph.clone();
        if failed {
            for (i, a) in old.iter_mut().enumerate() {
                a.retain(|&j| active[i] && active[j] && (!split || i % 2 == j % 2));
            }
        }
        let mut want = vec![vec![]; n];
        for i in 0..n {
            if !active[i] {
                continue;
            }
            let mut known = old[i].clone();
            for &j in &old[i] {
                known.extend_from_slice(&old[j]);
            }
            let rejoin = step == 6 * hz + 1
                && (event == Event::Reseed || (event == Event::Churn && i % 5 == 0));
            if step == 0 || rejoin {
                let target = known.len() + k;
                while known.len() < target {
                    let j = r.index(n);
                    if i != j && !known.contains(&j) {
                        known.push(j);
                    }
                }
            }
            known.retain(|&j| j != i);
            known.sort_unstable();
            known.dedup();
            want[i] = sel.choose(&p, i, &known, &old[i]);
        }
        let next = admit(&want, &old, k, &mut r);
        if step > 0 {
            totals.add(&p, &next, &graph, &active, k);
        }
        graph = next;
        let phase = if step == 4 * hz {
            Some("0-4s")
        } else if step == 6 * hz {
            Some("4-6s")
        } else if step == ticks {
            Some("after6s")
        } else {
            None
        };
        if let Some(name) = phase {
            totals.print(c, name);
            totals = Totals::default();
        }
    }
}

pub fn run(name: &str) {
    println!("nodes,cap,mode,hz,seed,event,phase,ticks,active,degree,knn_recall,aoi_recall,aoi_precision,lcc_share,min_lcc_share,components,end_components,isolated_share,edges_added_tick,edges_lost_tick");
    let base = Case {
        n: 1000,
        k: 12,
        seed: 1,
        guard: true,
        event: Event::Normal,
        hz: 4,
        ticks: 40,
    };
    match name {
        "smoke" => simulate(Case { n: 100, ..base }),
        "pilot" => simulate(base),
        "sweep" => {
            for seed in 1..=3 {
                for k in [6, 12, 20, 30] {
                    for guard in [true, false] {
                        simulate(Case {
                            seed,
                            k,
                            guard,
                            ..base
                        });
                    }
                }
            }
        }
        "fault" => {
            for seed in 1..=3 {
                for event in [Event::Split, Event::Reseed, Event::Churn] {
                    simulate(Case {
                        seed,
                        event,
                        ..base
                    });
                }
            }
        }
        "large12" | "large20" => simulate(Case {
            n: 100_000,
            k: if name == "large12" { 12 } else { 20 },
            ..base
        }),
        "scale" | "long" => {
            for k in [6, 12, 20, 30] {
                let (n, ticks) = if name == "scale" {
                    (10000, 40)
                } else {
                    (1000, 1000)
                };
                simulate(Case {
                    n,
                    ticks,
                    k,
                    ..base
                });
            }
        }
        _ => panic!("unknown motion profile"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spatial_index_matches_exhaustive_with_absences() {
        let p = positions(1000, &mut Rng(7));
        let active: Vec<_> = (0..1000).map(|i| i % 5 != 0).collect();
        let grid = Grid::new(&p, &active);
        for i in 0..1000 {
            if !active[i] {
                continue;
            }
            let (aoi, mut got) = grid.truth(&p, i, 30);
            let mut expected = nearest(&p, i, 30, &active);
            expected.sort_unstable();
            got.sort_unstable();
            assert_eq!(got, expected);
            assert_eq!(
                aoi,
                (0..1000)
                    .filter(|&j| active[j] && i != j && distance(&p, i, j) <= 100.)
                    .count()
            );
        }
    }
    #[test]
    fn exact_join_and_motion_truth_across_empty_cells_and_ties() {
        let mut p = vec![Vector3::new(0., 0., 0.); 2500];
        let mut active = vec![false; p.len()];
        // The query itself is absent, as for the new entrant. Equal distances
        // at 10m and 40m must break ties by ID, including at the AOI edge.
        for (j, x, z) in [
            (1, 10., 0.),
            (2, 0., 10.),
            (3, 40., 0.),
            (4, 0., 40.),
            (5, 100., 100.),
        ] {
            p[j] = Vector3::new(x, 0., z);
            active[j] = true;
        }
        let grid = Grid::new(&p, &active);
        for k in [1, 2, 3, 4, 5, 6] {
            let (count, mut got) = grid.truth(&p, 0, k);
            got.sort_unstable();
            assert_eq!(count, 2);
            assert_eq!(got, nearest(&p, 0, k, &active));
        }
        let p = [Vector3::new(0., 0., 0.), Vector3::new(2.8, 0., 2.8)];
        assert_eq!(Grid::new(&p, &[true, true]).truth(&p, 0, 2), (1, vec![1]));
    }

    #[test]
    fn large_world_queries_match_exhaustive() {
        for n in [10_000, 100_000, 1_000_000] {
            let p = positions(n, &mut Rng(1));
            let mut active = vec![true; n];
            active[0] = false;
            let grid = Grid::new(&p, &active);
            let corner = (1..n)
                .min_by(|&i, &j| (p[i].x + p[i].z).total_cmp(&(p[j].x + p[j].z)))
                .unwrap();
            for i in [0, corner] {
                let expected = nearest(&p, i, 20, &active);
                for k in [12, 20] {
                    let (count, mut got) = grid.truth(&p, i, k);
                    got.sort_unstable();
                    let mut top = expected[..k].to_vec();
                    top.sort_unstable();
                    assert_eq!(got, top);
                    assert_eq!(
                        count,
                        (1..n)
                            .filter(|&j| i != j && distance(&p, i, j) <= 100.)
                            .count()
                    );
                }
            }
        }
    }

    #[test]
    fn sdk_swaps_farthest_and_preserves_nearest() {
        let p: Vec<_> = (0..5).map(|x| Vector3::new(x as f32, 0., 0.)).collect();
        for mode in [
            ConnectionMode::NodeListProximity,
            ConnectionMode::NodeListAoiGuard,
        ] {
            let sel = Selector::new(5, 2, mode);
            assert_eq!(sel.choose(&p, 0, &[1, 2, 3, 4], &[1, 4]), [1, 2]);
        }
    }
    #[test]
    fn admission_obeys_both_caps_and_disconnects() {
        let want = vec![vec![1], vec![2], vec![1], vec![1]];
        let old = vec![vec![1], vec![0], vec![], vec![]];
        let g = admit(&want, &old, 1, &mut Rng(3));
        assert_eq!(g, vec![vec![], vec![2], vec![1], vec![]]);
        assert_eq!(components(&g, &[true, true, true, false]), (2, 2, 1));
    }
    #[test]
    fn wall_reflection_preserves_speed() {
        let mut p = [Vector3::new(1.5, 0., 0.25)];
        let mut v = [Vector3::new(4., 0., -2.)];
        advance(&mut p, &mut v, 0.25);
        assert_eq!(p[0], Vector3::new(1.5, 0., 0.25));
        assert_eq!(v[0], Vector3::new(-4., 0., 2.));
    }
}
