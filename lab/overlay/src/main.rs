//! All transport and time are virtual. Only the selection policy is MistLib.
use mistlib_core::{
    config::ConnectionMode, overlay::dnve3::DNVE3ConnectionBalancer, Config, ConnectionState,
    NodeId, OverlayAction, Vector3,
};
use std::f32::consts::TAU;
use std::time::Instant;

mod motion;
type Graph = Vec<Vec<usize>>;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut x = self.0;
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
        x ^ (x >> 31)
    }
    fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / 16777216.0
    }
    fn index(&mut self, n: usize) -> usize {
        self.next() as usize % n
    }
}
fn side(n: usize) -> f32 {
    (4.0 * n as f32).sqrt()
}
fn positions(n: usize, r: &mut Rng) -> Vec<Vector3> {
    (0..n)
        .map(|_| Vector3::new(side(n) * r.unit(), 0., side(n) * r.unit()))
        .collect()
}
fn distance(p: &[Vector3], i: usize, j: usize) -> f32 {
    (p[i] - p[j]).sqr_magnitude()
}

// Exhaustive reference for small test fixtures only.
#[cfg(test)]
fn nearest(p: &[Vector3], i: usize, k: usize, active: &[bool]) -> Vec<usize> {
    let mut a: Vec<_> = (0..p.len())
        .filter(|&j| i != j && active[j])
        .map(|j| (distance(p, i, j), j))
        .collect();
    if k < a.len() {
        a.select_nth_unstable_by(k, |x, y| x.partial_cmp(y).unwrap());
        a.truncate(k);
    }
    a.sort_unstable_by(|x, y| x.partial_cmp(y).unwrap());
    a.into_iter().map(|(_, j)| j).collect()
}
struct Selector {
    cfg: Config,
    sdk: DNVE3ConnectionBalancer,
    ids: Vec<NodeId>,
}
impl Selector {
    fn new(n: usize, k: usize, mode: ConnectionMode) -> Self {
        let mut cfg = Config::new_default();
        cfg.limits.max_connection_count = k as u32;
        cfg.limits.reserved_connection_count = 0;
        cfg.dnve.connection_mode = mode;
        let sdk = DNVE3ConnectionBalancer::new(&cfg);
        Self {
            cfg,
            sdk,
            ids: (0..n).map(|i| NodeId(i.to_string())).collect(),
        }
    }
    fn choose(&self, p: &[Vector3], i: usize, known: &[usize], edges: &[usize]) -> Vec<usize> {
        let nodes: Vec<_> = known.iter().map(|&j| (self.ids[j].clone(), p[j])).collect();
        let states: Vec<_> = edges
            .iter()
            .map(|&j| (self.ids[j].clone(), ConnectionState::Connected))
            .collect();
        let mut want = edges.to_vec();
        for act in self
            .sdk
            .select_connections(&self.cfg, p[i], &nodes, &states, &self.ids[i])
        {
            match act {
                OverlayAction::Connect { to } => {
                    let j = to.0.parse::<usize>().unwrap();
                    assert!(j != i && known.contains(&j) && !want.contains(&j));
                    want.push(j);
                }
                OverlayAction::Disconnect { to } => {
                    let j = to.0.parse::<usize>().unwrap();
                    want.swap_remove(want.iter().position(|&v| v == j).unwrap());
                }
                _ => panic!("unexpected balancer action"),
            }
        }
        assert!(want.len() <= self.cfg.limits.max_connection_count as usize);
        want.sort_unstable();
        want
    }
}

fn join(n: usize, trials: usize, caps: impl Iterator<Item = usize>) {
    println!("nodes,cap,trials,exact,stalled,timeout,mean_recall,mean_rounds_exact,p50_rounds_exact,p95_rounds_exact");
    for k in caps {
        let sel = Selector::new(n, k, ConnectionMode::NodeListProximity);
        let mut solved = Vec::new();
        let mut hits = 0;
        let mut stalled = 0;
        for seed in 1..=trials {
            let mut r = Rng(seed as u64);
            let p = positions(n, &mut r);
            let mut incumbents = vec![true; n];
            incumbents[0] = false;
            let grid = motion::Grid::new(&p, &incumbents);
            let truth = grid.truth(&p, 0, k).1;
            let mut peers = Vec::new();
            while peers.len() < k {
                let j = 1 + r.index(n - 1);
                if !peers.contains(&j) {
                    peers.push(j);
                }
            }
            peers.sort_unstable();
            let mut directories: Graph = vec![vec![]; n];
            for t in 0..=500 {
                if peers.len() == k && peers.iter().all(|j| truth.contains(j)) {
                    solved.push(t);
                    break;
                }
                if t == 500 {
                    break;
                }
                let mut known = peers.clone();
                for &j in &peers {
                    if directories[j].is_empty() {
                        directories[j] = grid.truth(&p, j, k).1;
                    }
                    known.extend_from_slice(&directories[j]);
                }
                known.sort_unstable();
                known.dedup();
                let next = sel.choose(&p, 0, &known, &peers);
                if next == peers {
                    stalled += 1;
                    break;
                }
                peers = next;
            }
            hits += peers.iter().filter(|v| truth.contains(v)).count();
        }
        solved.sort_unstable();
        let s = solved.len();
        let stats = if s == 0 {
            ",,".into()
        } else {
            format!(
                "{:.4},{},{}",
                solved.iter().sum::<usize>() as f64 / s as f64,
                solved[(s - 1) / 2],
                solved[(95 * s - 1) / 100]
            )
        };
        println!(
            "{n},{k},{trials},{s},{stalled},{},{:.6},{stats}",
            trials - s - stalled,
            hits as f64 / (trials * k) as f64
        );
    }
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let start = Instant::now();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["join"] => join(1000, 100, (2..=20).chain([30])),
        ["join-10k"] => join(10_000, 100, [12, 20].into_iter()),
        ["join-1m"] => join(1_000_000, 100, [12, 20].into_iter()),
        ["join-large"] => join(100_000, 100, [12, 20].into_iter()),
        ["smoke"] => join(100, 3, (2..=20).chain([30])),
        ["motion", name] => motion::run(name),
        _ => panic!("use join | join-10k | join-large | join-1m | smoke | motion <profile>"),
    }
    eprintln!("elapsed {:.3}s", start.elapsed().as_secs_f64());
}
