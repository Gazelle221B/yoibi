//! Stress the normal pilot and the generated charts, independently of graphics,
//! networking or elapsed wall time. Each column of time is a 60 Hz tick count.
//! cargo run --locked --release -p tide --example passages -- 1024
use std::collections::HashSet;
use tide::{Game, autopilot_with_chart};

const HOUR: u64 = 60 * 60 * 60;
const WORKERS: usize = 4;

fn seed(i: u32) -> u32 {
    match i {
        0 => 2026,
        1 => 7391,
        2 => 0,
        3 => u32::MAX,
        _ => i.wrapping_mul(0x9e37_79b9),
    }
}

fn passage(seed: u32, mode: &str) -> (String, bool) {
    let mut game = Game::new(seed);
    let (mut deliveries, mut last, mut longest) = (0, 0, 0);
    while !game.frame().dawn() && game.frame().tick < HOUR {
        let helm = autopilot_with_chart(game.frame(), game.chart());
        // Bracket the possible thrust. This is not an emulated network.
        game.step_with_chorus(helm, mode == "boost");
        let f = game.frame();
        if f.voyages != deliveries {
            assert_eq!(f.voyages, deliveries + 1);
            deliveries = f.voyages;
            longest = longest.max(f.tick - last);
            last = f.tick;
            if mode == "resume" && !f.dawn() {
                game = Game::restore(f);
            }
        }
    }
    let f = game.frame();
    let complete = f.dawn() && f.dawn_tick == f.tick && f.night_lamps == 20 && f.banked >= 20;
    let row = format!(
        "{seed},{mode},{},{},{},{},{},{},{longest},{complete}",
        f.tick, f.voyages, f.banked, f.night_lamps, f.kills, f.losses
    );
    (row, complete)
}

fn main() {
    let count: u32 = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "16".into())
        .parse()
        .expect("chart count");
    assert!((1..=65536).contains(&count));
    let charts: Vec<_> = (0..count).map(seed).collect();
    assert_eq!(charts.iter().collect::<HashSet<_>>().len(), charts.len());
    println!("seed,mode,ticks,voyages,banked,lamps,kills,losses,longest_return_ticks,complete");
    let mut failures = 0;
    for chunk in charts.chunks(WORKERS) {
        std::thread::scope(|scope| {
            let jobs: Vec<_> = chunk
                .iter()
                .map(|&seed| {
                    scope.spawn(move || ["solo", "boost", "resume"].map(|mode| passage(seed, mode)))
                })
                .collect();
            for job in jobs {
                for (row, complete) in job.join().unwrap() {
                    println!("{row}");
                    failures += usize::from(!complete);
                }
            }
        });
    }
    assert_eq!(
        failures, 0,
        "passages that did not reach dawn in one simulated hour"
    );
}
