use chart::*;
use glam::Vec2;
use tide::{Game, autopilot_with_chart};

fn encounter(range: f32, cargo: u8) -> Frame {
    let mut f = Game::new(19).frame().clone();
    f.sail = 0;
    f.ship.x = 0.;
    f.ship.z = -265.;
    f.ship.speed = 0.;
    f.ship.hp = 70.;
    f.ship.y = wave(f.ship.pos(), f.time);
    f.cargo = cargo;
    f.enemies = vec![Vessel {
        id: 2,
        x: range,
        hp: 12.,
        cooldown: [20.; 2],
        ..f.ship
    }];
    f.shots = vec![Shot {
        id: 0,
        hostile: false,
        p: f.enemies[0].xyz().to_array(),
        v: [0., 0., 0.],
    }];
    f
}
fn fire(f: &Frame) -> Frame {
    let mut g = Game::restore(f);
    g.step(Helm::default());
    g.frame().clone()
}
fn prize(f: &Frame) -> Option<&Event> {
    f.events.iter().find(|e| e.kind == EventKind::Prize)
}

#[test]
fn inclusive_prize_range_and_unchanged_kill_rewards() {
    for range in [30., PRIZE_RANGE, PRIZE_RANGE + 0.01, 80.] {
        let before = encounter(range, 0);
        let f = fire(&before);
        assert_eq!(
            (f.kills, f.total_score, f.ship.hp),
            (1, 60, 85.),
            "range {range}"
        );
        assert!(f.enemies.is_empty());
        assert!(f.events.iter().any(|e| e.kind == EventKind::EnemySunk));
        assert_eq!(f.cargo, u8::from(range <= PRIZE_RANGE));
        assert_eq!(f.taken, before.taken);
        if let Some(e) = prize(&f) {
            assert_eq!(e.value, 1);
            assert!(Vec2::new(e.p[0], e.p[2]).distance(before.enemies[0].pos()) < 0.1);
        } else {
            assert!(range > PRIZE_RANGE);
        }
    }
}
#[test]
fn full_hold_and_daylight_cannot_gain_a_prize() {
    let f = fire(&encounter(30., 4));
    assert_eq!((f.cargo, f.kills, f.total_score), (4, 1, 60));
    assert!(prize(&f).is_none());
    let mut before = encounter(30., 2);
    before.night_lamps = 20;
    before.dawn_tick = before.tick;
    let f = fire(&before);
    assert_eq!((f.cargo, f.kills, f.total_score), (0, 0, 0));
    assert!(prize(&f).is_none());
}
#[test]
fn prize_survives_archive_and_banks_with_the_ordinary_bounty() {
    let mut f = fire(&encounter(30., 1));
    assert_eq!(f.cargo, 2);
    let encoded = rkyv::to_bytes::<rkyv::rancor::Error>(&f).unwrap();
    let restored = rkyv::from_bytes::<Frame, rkyv::rancor::Error>(&encoded).unwrap();
    assert_eq!(restored, f);
    assert_eq!(Game::restore(&restored).frame(), &f);
    f.ship.x = 0.;
    f.ship.z = 0.;
    f.ship.y = wave(Vec2::ZERO, f.time);
    let f = fire(&f);
    assert_eq!(
        (f.cargo, f.banked, f.night_lamps, f.voyages, f.total_score),
        (0, 2, 2, 1, 60 + bounty(2))
    );
    assert!(
        f.events
            .iter()
            .any(|e| e.kind == EventKind::Bank && e.value == bounty(2))
    );
}
#[test]
fn sinking_loses_a_stolen_light_and_replay_is_deterministic() {
    let initial = encounter(30., 0);
    let mut f = fire(&initial);
    assert_eq!(f, fire(&initial));
    f.ship.hp = 8.;
    f.shots = vec![Shot {
        id: (f.tick as u32) << 4,
        hostile: true,
        p: f.ship.xyz().to_array(),
        v: [0., 0., 0.],
    }];
    let sunk = fire(&f);
    assert_eq!(
        (sunk.cargo, sunk.losses, sunk.kills, sunk.total_score),
        (0, 1, 1, 60)
    );
    assert!(!sunk.alive());
    let mut a = Game::restore(&initial);
    let mut b = Game::restore(&initial);
    for _ in 0..3600 {
        let input = autopilot_with_chart(a.frame(), a.chart());
        a.step(input);
        b.step(input);
        assert_eq!(a.frame(), b.frame());
    }
}
