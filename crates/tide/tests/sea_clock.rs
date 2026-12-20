use chart::*;
use glam::Vec2;
use tide::Game;

#[test]
fn empty_harbour_aligns_but_loaded_and_open_sea_do_not() {
    let mut g = Game::new(22);
    g.align_sea(4, 100.);
    assert_eq!(g.frame().tide, 0, "first light remains introductory");
    assert!((g.frame().storm_time() - 100.).abs() < 0.001);
    let offset = g.frame().storm_offset;
    g.align_sea(4, 100.1);
    assert_eq!(g.frame().storm_offset, offset);
    g.align_sea(4, f32::NAN);
    assert_eq!(g.frame().storm_offset, offset);
    let mut f = g.frame().clone();
    f.voyages = 1;
    let mut g = Game::restore(&f);
    g.align_sea(4, 102.);
    assert_eq!(g.frame().tide, 4);
    assert_eq!(g.chart(), &Chart::for_voyage(22, 4));
    let mut f = g.frame().clone();
    f.cargo = 1;
    f.taken[0] = true;
    let mut g = Game::restore(&f);
    g.align_sea(8, 200.);
    assert_eq!(g.frame(), &f);
    let mut f = g.frame().clone();
    f.cargo = 0;
    f.taken.fill(false);
    f.ship.z = -250.;
    let mut g = Game::restore(&f);
    let before = g.frame().clone();
    g.align_sea(8, 200.);
    assert_eq!(g.frame(), &before);
}

#[test]
fn wave_phase_is_preserved_while_storm_amplitude_moves() {
    let mut f = Game::new(0).frame().clone();
    f.time = 110.;
    for p in [Vec2::ZERO, Vec2::new(200., -600.)] {
        assert!((f.wave(p) - wave(p, 110.)).abs() < 0.00001);
    }
    f.storm_offset = 200.;
    let p = storm_center(f.storm_time());
    let base: f32 = SWELL
        .iter()
        .map(|[x, z, w, a]| (x * p.x + z * p.y - w * f.time).sin() * a)
        .sum();
    assert!((f.wave(p) - base * 2.2).abs() < 0.00001);
    f.night_lamps = 20;
    assert!((f.wave(p) - base).abs() < 0.00001);
}

#[test]
fn dawn_closes_rewards_and_e_holds_for_next_evening() {
    let mut f = Game::new(17).frame().clone();
    f.ship.x = 0.;
    f.ship.z = -20.;
    f.ship.speed = 0.;
    f.night_lamps = 19;
    f.cargo = 1;
    f.taken[0] = true;
    f.tick = 600;
    f.time = 10.;
    f.voyages = 4;
    let mut g = Game::restore(&f);
    g.step(Helm::default());
    assert!(g.frame().dawn());
    assert_eq!(g.frame().dawn_tick, 601);
    assert!(g.frame().nearest().is_none());
    assert!(g.frame().enemies.is_empty());
    assert!(g.frame().shots.is_empty());
    let before = g.frame().clone();
    for _ in 0..300 {
        g.step(Helm {
            fire: [true; 2],
            ..Default::default()
        });
    }
    assert_eq!(g.frame().total_score, before.total_score);
    assert_eq!(g.frame().night_score, before.night_score);
    assert_eq!(g.frame().cargo, 0);
    assert!(g.frame().shots.is_empty());
    for _ in 0..89 {
        g.step(Helm {
            gather: true,
            ..Default::default()
        });
    }
    assert!(g.frame().dawn());
    g.step(Helm {
        gather: true,
        ..Default::default()
    });
    let after = g.frame();
    assert!(!after.dawn());
    assert_eq!(after.next_dusk_ticks, 0);
    assert_eq!(
        after.seed,
        17u32.wrapping_mul(1664525).wrapping_add(1013904223)
    );
    assert_eq!(after.voyages, before.voyages);
    assert_eq!(after.tide, before.tide);
    assert_eq!(after.total_score, before.total_score);
    assert_eq!(after.night_score, 0);
    assert_eq!(after.tick, before.tick + 390);
    assert_eq!(g.chart(), &Chart::for_voyage(after.seed, after.tide));
}

#[test]
fn dawn_restore_and_shipwreck_preserve_completion() {
    let mut f = Game::new(17).frame().clone();
    f.night_lamps = 20;
    f.dawn_tick = 1;
    f.ship.hp = 0.;
    f.sinking = 2.;
    f.night_score = 123;
    f.cargo = 1;
    f.taken[0] = true;
    let mut g = Game::restore(&f);
    for _ in 0..180 {
        g.step(Helm::default());
    }
    assert!(g.frame().dawn());
    assert_eq!(g.frame().night_score, 123);
    assert!(g.frame().alive());
    assert_eq!(g.frame().cargo, 0);
    assert_eq!(g.frame().storm, 0.);
}
