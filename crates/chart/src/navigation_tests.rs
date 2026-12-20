use super::*;

#[test]
fn original_chart_and_wind_at_zero() {
    let chart = Chart::new(0);
    assert_eq!(chart.islands, ISLANDS);
    assert_eq!(chart.stations, STATIONS);
    for t in [0., 3., 30., 150., 720.] {
        assert_eq!(chart.wind(t), wind(t));
    }

    let a = Chart::new(1);
    let b = Chart::new(2);
    assert_ne!(a.stations[1..], b.stations[1..]);
    assert_ne!(a.wind(30.), b.wind(30.));
    assert!(
        a.islands[12..]
            .iter()
            .zip(&b.islands[12..])
            .any(|(i, j)| i.pos.distance(j.pos) > 200.)
    );
}

#[test]
fn two_thousand_seeded_charts_have_open_passages() {
    for n in 1..=2048u32 {
        let seed = n.wrapping_mul(0x9e37_79b9);
        let c = Chart::new(seed);
        assert_eq!(Chart::new(seed), c);
        assert_eq!(c.islands[..3], ISLANDS[..3]);
        assert_eq!(c.stations[0], STATIONS[0]);
        for (i, a) in c.islands.iter().enumerate() {
            assert_eq!(
                Isle {
                    pos: ISLANDS[i].pos,
                    ..*a
                },
                ISLANDS[i]
            );
            assert!(a.pos.length() + a.radius <= BOUNDARY - 60.);
            for b in &c.islands[..i] {
                assert!(
                    a.pos.distance(b.pos) >= a.radius + b.radius + 60.,
                    "seed {seed}"
                );
            }
            let clearance = |p: Vec2| a.pos.distance(p) - a.radius;
            assert!(clearance(PORT) > PORT_RADIUS + 14.);
            assert!(clearance(START) > 28.);
            assert!(clearance(Vec2::new(0., a.pos.y.clamp(-320., 0.))) > 27.);
            for p in STRESS_FLEET {
                assert!(clearance(p) >= 48.);
            }
            for p in c.stations {
                assert!(clearance(p) >= 80.);
            }
        }
        for (i, p) in c.stations.iter().enumerate() {
            assert!(p.length() <= BOUNDARY - 100.);
            assert!(c.stations[..i].iter().all(|q| p.distance(*q) >= 250.));
            let f = Frame {
                seed,
                ship: Vessel {
                    x: p.x,
                    z: p.y,
                    ..Default::default()
                },
                ..Default::default()
            };
            assert_eq!(f.nearest(), Some(i));
        }
        check_routes(&c, seed);
    }
}

// Independently flood a conservative 24 m grid from the port. Endpoints of
// every traversed edge have 20 m clearance: even halfway along an edge the
// entire 7 m hull radius fits. The last leg to each light is within 17 m.
fn check_routes(c: &Chart, seed: u32) {
    const SIDE: usize = 91;
    let mut blocked = [[false; SIDE]; SIDE];
    let cell = |p: f32| (p / 24.).round() as i32 + 45;
    let point = |i: usize| (i as f32 - 45.) * 24.;
    for a in &c.islands {
        let r = a.radius + 20.;
        let range = |x: f32| cell(x - r).max(0) as usize..=cell(x + r).min(90) as usize;
        for y in range(a.pos.y) {
            for x in range(a.pos.x) {
                if Vec2::new(point(x), point(y)).distance_squared(a.pos) < r * r {
                    blocked[y][x] = true;
                }
            }
        }
    }
    let mut pending = vec![(45usize, 45usize)];
    let mut lights = c
        .stations
        .map(|p| (cell(p.x) as usize, cell(p.y) as usize))
        .to_vec();
    while let Some((x, y)) = pending.pop() {
        lights.retain(|&p| p != (x, y));
        if lights.is_empty() {
            return;
        }
        for (i, j) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
            if !blocked[j][i]
                && Vec2::new(point(i), point(j)).length_squared() < (BOUNDARY - 10.).powi(2)
            {
                blocked[j][i] = true;
                pending.push((i, j));
            }
        }
    }
    panic!("seed {seed}: unreachable {lights:?}");
}

#[test]
fn returning_relocates_lights_without_rebuilding_the_coast() {
    for n in 0..2048u32 {
        let seed = n.wrapping_mul(0x9e37_79b9);
        let original = Chart::new(seed);
        assert_eq!(Chart::for_voyage(seed, 0), original);
        let mut previous = original.stations;
        for voyages in [1, 2, u32::MAX] {
            let chart = Chart::for_voyage(seed, voyages);
            assert_eq!(Chart::for_voyage(seed, voyages), chart);
            assert_ne!(chart.stations, previous, "seed {seed}, voyage {voyages}");
            previous = chart.stations;
            assert_eq!(chart.islands, original.islands);
            for t in [0., 60., 720.] {
                assert_eq!(chart.wind(t), original.wind(t));
            }
            for (i, &p) in chart.stations.iter().enumerate() {
                assert!((200.0..=BOUNDARY - 100.).contains(&p.length()));
                assert!(chart.stations[..i].iter().all(|q| p.distance(*q) >= 250.));
                assert!(
                    chart
                        .islands
                        .iter()
                        .all(|a| p.distance(a.pos) >= a.radius + 80.),
                    "seed {seed}, voyage {voyages}, light {i}"
                );
                let f = Frame {
                    seed,
                    voyages,
                    ship: Vessel {
                        x: p.x,
                        z: p.y,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                assert_eq!(f.nearest(), Some(i));
            }
            check_routes(&chart, seed);
        }
    }
}
