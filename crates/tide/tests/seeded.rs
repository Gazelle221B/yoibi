use chart::*;
use glam::Vec2;
use tide::{Game, autopilot, autopilot_with_chart};

#[test]
fn first_light_within_a_minute_and_return_to_port() {
    for seed in [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 0xdead_beef, u32::MAX] {
        let mut g = Game::new(seed);
        let mut pickup = None;
        for _ in 0..(150 * 60) {
            let helm = autopilot_with_chart(g.frame(), g.chart());
            if g.frame().tick.is_multiple_of(300) {
                assert_eq!(helm, autopilot(g.frame()));
            }
            g.step(helm);
            if pickup.is_none() && g.frame().cargo > 0 {
                pickup = Some(g.frame().time);
                assert!(g.frame().taken[0]);
                let restored = Game::restore(g.frame());
                assert_eq!(restored.chart(), g.chart());
                assert_eq!(restored.frame(), g.frame());
                g = restored;
            }
            if g.frame().voyages > 0 {
                break;
            }
        }
        let f = g.frame();
        eprintln!(
            "seed {seed}: {pickup:?} s, return {:.2} s, {} losses",
            f.time, f.losses
        );
        assert!(pickup.is_some_and(|t| t <= 60.), "seed {seed}");
        assert_eq!((f.banked, f.losses), (1, 0), "seed {seed}");
        assert!(f.ship.pos().distance(PORT) <= PORT_RADIUS);
    }
}

#[test]
fn restore_refloats_hulls_stranded_by_a_changed_chart() {
    let mut g = Game::new(42);
    g.set_stress();
    let mut f = g.frame().clone();
    for (v, i) in std::iter::once(&mut f.ship)
        .chain(&mut f.enemies)
        .zip(&g.chart().islands[15..])
    {
        v.x = i.pos.x;
        v.z = i.pos.y;
    }
    let g = Game::restore(&f);
    for v in g.frame().enemies.iter().chain([&g.frame().ship]) {
        assert!(v.pos().length() < BOUNDARY - 7.);
        assert!(
            g.chart()
                .islands
                .iter()
                .all(|i| v.pos().distance(i.pos) > i.radius + 7.)
        );
    }
}

#[test]
fn generated_reef_releases_a_grounded_ship() {
    for seed in [1, 2, 3, u32::MAX] {
        let mut g = Game::new(seed);
        g.set_stress();
        for v in g.frame().enemies.iter().chain([&g.frame().ship]) {
            assert!(
                g.chart()
                    .islands
                    .iter()
                    .all(|i| i.pos.distance(v.pos()) >= i.radius + 48.)
            );
        }
        let i = g.chart().islands[12];
        let p = i.pos + Vec2::Y * (i.radius + 20.);
        let mut f = Game::new(seed).frame().clone();
        f.ship.x = p.x;
        f.ship.z = p.y;
        f.ship.speed = 9.;
        let mut g = Game::restore(&f);
        let mut contacts = 0;
        for _ in 0..(9 * 60) {
            g.step(Helm {
                sail: 2,
                ..Default::default()
            });
            let f = g.frame();
            contacts += f
                .events
                .iter()
                .filter(|e| e.time == f.time && e.kind == EventKind::Ground)
                .count();
        }
        assert_eq!(contacts, 1, "seed {seed}");
        assert!(g.frame().ship.pos().distance(i.pos) > i.radius + 14.);
    }
}
