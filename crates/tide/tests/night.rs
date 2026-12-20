use chart::*;
use glam::Vec2;
use tide::{Game, autopilot, autopilot_with_chart};

fn loaded(cargo: u8, lamps: u8) -> Frame {
    let mut f = Game::new(19).frame().clone();
    f.night_lamps = lamps;
    f.cargo = cargo;
    f.taken[..cargo as usize].fill(true);
    f.ship.speed = 0.;
    place(&mut f, STATIONS[0]);
    f
}

fn place(f: &mut Frame, pos: Vec2) {
    f.ship.x = pos.x;
    f.ship.z = pos.y;
    f.ship.y = wave(pos, f.time);
}

fn bank(mut f: Frame) -> Frame {
    place(&mut f, PORT);
    let mut game = Game::restore(&f);
    game.step(Helm::default());
    let result = game.frame();
    assert_eq!(result.voyages, f.voyages + 1);
    assert_eq!(result.banked, f.banked + u32::from(f.cargo));
    assert_eq!(result.total_score, f.total_score + bounty(f.cargo));
    assert_eq!((result.squall_ticks, result.pursuit_ticks), (0, 0));
    assert!(
        result
            .events
            .iter()
            .any(|e| e.kind == EventKind::Bank && e.value == bounty(f.cargo))
    );
    assert_eq!(game.chart(), &Chart::for_voyage(f.seed, result.voyages));
    result.clone()
}

#[test]
fn five_watches_pay_the_incoming_rate_and_close_at_dawn() {
    let mut f = loaded(4, 0);
    for (i, bonus) in [0, 175, 350, 700, 1400].into_iter().enumerate() {
        let count = i as u8;
        assert_eq!(f.watch(), (count + 1).min(5));
        assert_eq!(f.dawn(), count >= 5);
        let before = f.night_score;
        f.cargo = 4;
        f.taken.fill(true);
        f = bank(f);
        assert_eq!(f.night_lamps, (4 * (count + 1)).min(20));
        assert_eq!(f.night_score, before + bonus);
    }
    assert_eq!(bank(loaded(2, 3)).night_score, 0);
    assert_eq!(bank(loaded(2, 7)).night_score, 62);
    assert_eq!(bank(loaded(3, 19)).night_lamps, 20);
}

#[test]
fn squall_accumulates_across_calm_and_snapshot_but_needs_ten_seconds() {
    let dim = Helm {
        dim: true,
        ..Default::default()
    };
    let mut f = loaded(1, 4);
    place(&mut f, STRESS_FLEET[0]);
    let mut g = Game::restore(&f);
    g.step(dim);
    assert!(g.frame().storm > 0.62);
    assert_eq!(g.frame().squall_ticks, 0);

    let mut f = loaded(2, 4);
    place(&mut f, STRESS_FLEET[0]);
    let mut g = Game::restore(&f);
    for _ in 0..300 {
        g.step(dim);
    }
    assert_eq!(g.frame().squall_ticks, 300);
    let bytes = rkyv::to_bytes::<rkyv::rancor::Error>(g.frame()).unwrap();
    let mut f = rkyv::from_bytes::<Frame, rkyv::rancor::Error>(&bytes).unwrap();
    place(&mut f, Vec2::new(0., -120.));
    let mut g = Game::restore(&f);
    for _ in 0..60 {
        g.step(Helm::default());
    }
    assert_eq!((g.frame().squall_ticks, g.frame().pursuit_ticks), (300, 60));

    let mut f = g.frame().clone();
    place(&mut f, STRESS_FLEET[0]);
    let mut g = Game::restore(&f);
    for _ in 0..299 {
        g.step(dim);
    }
    assert_eq!(g.frame().squall_ticks, 599);
    assert_eq!(bank(g.frame().clone()).night_score, 62);
    g.step(dim);
    assert_eq!(g.frame().squall_ticks, 600);
    for _ in 0..100 {
        g.step(dim);
    }
    assert_eq!((g.frame().squall_ticks, g.frame().pursuit_ticks), (600, 60));
    // Each 25% reward is truncated separately.
    assert_eq!(bank(g.frame().clone()).night_score, 124);
}

#[test]
fn sinking_loses_four_lamps_and_cancels_squall_without_a_new_chart() {
    for (lamps, expected) in [(2, 0), (11, 7)] {
        let mut f = loaded(3, lamps);
        f.voyages = 6;
        f.night_score = 75;
        f.squall_ticks = 600;
        f.pursuit_ticks = 42;
        f.ship.hp = 8.;
        f.shots.push(Shot {
            hostile: true,
            p: f.ship.xyz().to_array(),
            ..Default::default()
        });
        let mut g = Game::restore(&f);
        g.step(Helm::default());
        let after = g.frame();
        assert_eq!(
            (after.losses, after.night_lamps, after.night_score),
            (1, expected, 75)
        );
        assert_eq!((after.squall_ticks, after.pursuit_ticks), (0, 0));
        assert!(!after.dawn());
        assert_eq!(g.chart(), &Chart::for_voyage(f.seed, 6));
    }
}

#[test]
fn reinforcements_obey_watch_and_load_and_pause_under_dim() {
    for (i, seconds) in [45u16, 40, 35, 30, 25].into_iter().enumerate() {
        for cargo in 2..=4 {
            let mut g = Game::restore(&loaded(cargo, 4 * i as u8));
            let threshold = (seconds - 5 * u16::from(cargo - 2)) * 60;
            for _ in 0..threshold - 1 {
                g.step(Helm::default());
            }
            g.step(Helm {
                dim: true,
                ..Default::default()
            });
            assert_eq!(g.frame().pursuit_ticks, threshold - 1);
            assert!(g.frame().enemies.is_empty());
            let mut g = Game::restore(g.frame());
            g.step(Helm::default());
            assert_eq!(g.frame().pursuit_ticks, 0);
            assert_eq!(g.frame().enemies.len(), 1);
            assert_eq!(g.frame().enemies[0].hp, 60. + i as f32 * 10.);
        }
    }
}

#[test]
fn enemy_reload_scales_by_watch() {
    for (i, reload) in [5., 4.7, 4.4, 4.1, 3.8].into_iter().enumerate() {
        let mut f = loaded(1, i as u8 * 4);
        f.enemies.push(Vessel {
            id: 2,
            x: 66.,
            hp: 60.,
            ..f.ship
        });
        let mut g = Game::restore(&f);
        for _ in 0..90 {
            g.step(Helm::default());
            if !g.frame().shots.is_empty() {
                break;
            }
        }
        assert_eq!(g.frame().shots.len(), 2);
        assert!(g.frame().enemies[0].cooldown.contains(&reload));
    }
}

#[test]
fn collection_and_pursuit_share_slots_and_reuse_a_sunk_id() {
    let mut f = loaded(2, 8);
    let p = Chart::new(f.seed).stations[2];
    place(&mut f, p);
    f.gathering = 0.999;
    f.pursuit_ticks = 30 * 60 - 1;
    f.enemies.push(Vessel {
        id: 3,
        x: p.x + 35.,
        hp: 12.,
        ..f.ship
    });
    let mut g = Game::restore(&f);
    g.step(Helm {
        gather: true,
        ..Default::default()
    });
    let mut f = g.frame().clone();
    assert_eq!(f.cargo, 3);
    assert_eq!(f.enemies.len(), MAX_FOES);
    assert_eq!(f.pursuit_ticks, 0);
    let mut ids = f.enemies.iter().map(|v| v.id).collect::<Vec<_>>();
    ids.sort_unstable();
    assert_eq!(ids, [2, 3, 4]);

    f.pursuit_ticks = 30 * 60 - 1;
    let mut g = Game::restore(&f);
    g.step(Helm::default());
    assert_eq!(g.frame().pursuit_ticks, f.pursuit_ticks);
    let mut f = g.frame().clone();
    let victim = f.enemies.iter().find(|v| v.id == 3).unwrap();
    f.shots.push(Shot {
        id: (f.tick as u32) << 4,
        p: victim.xyz().to_array(),
        ..Default::default()
    });
    let mut g = Game::restore(&f);
    g.step(Helm::default());
    let f = g.frame();
    assert_eq!((f.kills, f.total_score, f.night_score), (1, 60, 0));
    assert_eq!(f.pursuit_ticks, 0);
    assert_eq!(f.enemies.len(), MAX_FOES);
    for id in 2..=4 {
        assert_eq!(
            f.enemies
                .iter()
                .filter(|v| v.id == id && v.hp == 80.)
                .count(),
            1
        );
    }
    g.step(Helm::default());
}

#[test]
fn chorus_increases_sailing_speed_but_does_not_override_tow_braking() {
    let helm = Helm {
        sail: 2,
        ..Default::default()
    };
    let mut solo = Game::new(77);
    let mut crew = Game::new(77);
    for _ in 0..900 {
        solo.step(helm);
        crew.step_with_chorus(helm, true);
    }
    let ratio = crew.frame().ship.speed / solo.frame().ship.speed;
    assert!((1.04..1.051).contains(&ratio), "{ratio}");
    let f = loaded(0, 0);
    let mut solo = Game::restore(&f);
    let mut crew = Game::restore(&f);
    for _ in 0..120 {
        let tow = Helm {
            gather: true,
            ..helm
        };
        solo.step(tow);
        crew.step_with_chorus(tow, true);
    }
    assert_eq!(crew.frame(), solo.frame());
}

#[test]
fn repeated_returns_restore_both_helm_and_lights() {
    for seed in [0, 77, u32::MAX] {
        let mut g = Game::new(seed);
        for n in 1..=6 {
            let before = g.chart().clone();
            for _ in 0..10800 {
                let helm = autopilot_with_chart(g.frame(), g.chart());
                if g.frame().tick.is_multiple_of(300) {
                    assert_eq!(autopilot(g.frame()), helm);
                }
                g.step(helm);
                if g.frame().voyages == n {
                    break;
                }
            }
            assert_eq!(g.frame().voyages, n, "seed {seed}");
            assert_eq!(g.chart().islands, before.islands);
            assert_ne!(g.chart().stations, before.stations);
            let restored = Game::restore(g.frame());
            assert_eq!(restored.chart(), g.chart());
            assert_eq!(restored.frame(), g.frame());
            g = restored;
        }
    }
}
