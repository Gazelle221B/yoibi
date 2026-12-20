use chart::*;
use glam::{Vec2, Vec3};
use tide::{Game, autopilot};

fn has(f: &Frame, k: EventKind) -> bool {
    f.events.iter().any(|e| e.kind == k)
}

fn scene(p: Vec2, yaw: f32, speed: f32) -> Frame {
    let mut f = Game::new(19).frame().clone();
    f.ship.x = p.x;
    f.ship.z = p.y;
    f.ship.y = wave(p, 0.);
    f.ship.yaw = yaw;
    f.ship.speed = speed;
    f
}

#[test]
fn straight_approach_and_exact_hold() {
    let mut g = Game::new(1);
    assert_eq!(g.frame().ship.pos(), START);
    assert_eq!((g.frame().ship.speed, g.frame().sail), (6., 2));
    for _ in 0..2400 {
        g.step(Helm {
            sail: 2,
            ..Default::default()
        });
        if g.frame().nearby.is_some() {
            break;
        }
    }
    assert_eq!(g.frame().nearby, Some(0));
    let tow = Helm {
        sail: 2,
        gather: true,
        ..Default::default()
    };
    for _ in 0..120 {
        g.step(tow);
        if g.frame().gathering > 0. {
            break;
        }
    }
    assert!(g.frame().ship.speed <= SALVAGE_SPEED);
    assert!(g.frame().gathering > 0.);
    g.step(Helm::default());
    assert_eq!(g.frame().gathering, 0.);
    for _ in 0..179 {
        g.step(tow);
        assert_eq!(g.frame().cargo, 0);
    }
    g.step(tow);
    assert_eq!((g.frame().cargo, g.frame().enemies.len()), (1, 1));
    assert_eq!(g.frame().enemies[0].hp, 60.);
    assert!(has(g.frame(), EventKind::Collect));
    for _ in 0..181 {
        g.step(tow);
    }
    assert_eq!(g.frame().cargo, 1);
}

#[test]
fn four_lights_and_bounty() {
    let mut f = scene(STATIONS[0], 0., 0.);
    for (i, p) in Chart::new(f.seed).stations.into_iter().enumerate() {
        f.ship.x = p.x;
        f.ship.z = p.y;
        let mut g = Game::restore(&f);
        for _ in 0..180 {
            g.step(Helm {
                gather: true,
                ..Default::default()
            });
        }
        f = g.frame().clone();
        assert_eq!(f.cargo, i as u8 + 1);
        assert_eq!(f.enemies.len(), (i + 1).min(MAX_FOES));
    }
    f.ship.x = 0.;
    f.ship.z = 0.;
    let mut g = Game::restore(&f);
    g.step(Helm::default());
    assert_eq!((g.frame().total_score, g.frame().banked), (700, 4));
    assert!(g.frame().enemies.is_empty() && g.frame().taken == [false; 4]);
}

#[test]
fn three_voyages_with_snapshot_restarts() {
    let mut g = Game::new(77);
    let mut delivered_points = 0;
    for n in 1..=3 {
        let mut loaded = false;
        for _ in 0..10800 {
            g.step(autopilot(g.frame()));
            if !loaded && g.frame().cargo > 0 {
                loaded = true;
                let bytes = rkyv::to_bytes::<rkyv::rancor::Error>(g.frame()).unwrap();
                let frame = rkyv::from_bytes::<Frame, rkyv::rancor::Error>(&bytes).unwrap();
                g = Game::restore(&frame);
                assert_eq!(&frame, g.frame());
            }
            if g.frame().voyages == n {
                delivered_points += g
                    .frame()
                    .events
                    .iter()
                    .rfind(|e| e.kind == EventKind::Bank)
                    .unwrap()
                    .value;
                break;
            }
        }
        let f = g.frame();
        eprintln!(
            "voyage {n} at {:.2}s, score {}, hp {}",
            f.time, f.total_score, f.ship.hp
        );
        assert!(loaded && f.voyages == n && f.losses == 0, "{f:?}");
        assert_eq!(f.total_score, delivered_points + 60 * f.kills);
        assert!(f.banked >= n && f.banked <= n * 4);
        assert!(f.ship.pos().distance(PORT) <= PORT_RADIUS && has(f, EventKind::Bank));
        assert!(f.enemies.is_empty() && f.shots.is_empty() && f.taken == [false; 4]);
    }
}

#[test]
fn replay_stress_3600() {
    let (mut g, mut h) = (Game::new(23), Game::new(23));
    g.set_stress();
    h.set_stress();
    assert!(g.frame().storm > 0.95 && g.frame().enemies.len() == 3);
    for i in 0..3600 {
        let input = Helm {
            sail: 2,
            rudder: (i as f32 * 0.008).sin(),
            fire: [true, true],
            ..Default::default()
        };
        g.step(input);
        h.step(input);
        assert_eq!(g.frame(), h.frame());
    }
}

#[test]
fn rms_and_signs() {
    let mut g = Game::new(99);
    let mut sum = 0.;
    let mut slope = Vec2::ZERO;
    for _ in 0..3600 {
        g.step(autopilot(g.frame()));
        let f = g.frame();
        let v = f.ship;
        let p = v.pos();
        sum += (v.y - wave(p, f.time)).powi(2);
        let diff = |d| wave(p + d, f.time) - wave(p - d, f.time);
        slope += Vec2::new(
            v.pitch * diff(forward(v.yaw) * 5.),
            v.roll * diff(right(v.yaw) * 2.),
        );
        assert!(v.pitch.abs() <= 0.32 && v.roll.abs() <= 0.40);
    }
    let rms = (sum / 3600.).sqrt();
    eprintln!("heave RMS {rms:.4} m");
    assert!(rms < 0.36 && slope.min_element() > 1.);
}

#[test]
fn assisted_broadside_reload_and_rewards() {
    let mut f = scene(Vec2::new(0., -265.), 0., 0.);
    f.ship.hp = 50.;
    f.enemies.push(Vessel {
        id: 2,
        x: 50.,
        hp: 60.,
        cooldown: [20.; 2],
        ..f.ship
    });
    let mut g = Game::restore(&f);
    let starboard = Helm {
        fire: [false, true],
        ..Default::default()
    };
    g.step(starboard);
    let f = g.frame();
    assert_eq!(f.ship.cooldown, [0., RELOAD]);
    assert_eq!(f.shots.len(), 4);
    for (s, e) in f
        .shots
        .iter()
        .zip(f.events.iter().filter(|e| e.kind == EventKind::Cannon))
    {
        assert_eq!(s.p, e.p);
        assert!(Vec3::from(s.v).distance(Vec3::from(e.dir) * SHOT_SPEED) < 0.001);
        assert!(e.dir[0] > 0.9);
    }
    g.step(Helm {
        fire: [true, true],
        ..Default::default()
    });
    assert_eq!(g.frame().shots.len(), 8);
    for _ in 2..90 {
        g.step(starboard);
    }
    assert_eq!(g.frame().enemies[0].hp, 12.);
    assert_eq!(
        g.frame()
            .events
            .iter()
            .filter(|e| e.kind == EventKind::Cannon)
            .count(),
        8
    );
    for _ in 90..210 {
        g.step(starboard);
    }
    assert!(!has(g.frame(), EventKind::Cannon));
    g.step(starboard);
    assert_eq!(g.frame().ship.cooldown[1], RELOAD);
    for _ in 0..80 {
        g.step(starboard);
    }
    let f = g.frame();
    assert_eq!((f.kills, f.total_score, f.ship.hp), (1, 60, 65.), "{f:?}");
    assert!(has(f, EventKind::EnemySunk));
}

#[test]
fn damage_repair_sinking_respawn() {
    let mut f = scene(STATIONS[0], 0., 0.);
    f.ship.hp = 80.;
    f.cargo = 1;
    f.taken[0] = true;
    let shot = Shot {
        hostile: true,
        p: f.ship.xyz().to_array(),
        v: [70., 0., 0.],
        ..Default::default()
    };
    f.shots.push(shot);
    let mut g = Game::restore(&f);
    g.step(Helm::default());
    assert!(has(g.frame(), EventKind::HullHit) && g.frame().ship.hp == 72.);
    for _ in 0..60 {
        g.step(Helm {
            repair: true,
            ..Default::default()
        });
    }
    assert!((g.frame().ship.hp - 80.).abs() < 0.001);
    f.ship.hp = 8.;
    let mut g = Game::restore(&f);
    g.step(Helm::default());
    assert!(!g.frame().alive() && g.frame().cargo == 0 && g.frame().losses == 1);
    assert!(has(g.frame(), EventKind::Sunk));
    for _ in 0..149 {
        g.step(Helm::default());
        assert!(!g.frame().alive());
    }
    g.step(Helm::default());
    assert_eq!((g.frame().ship.pos(), g.frame().ship.hp), (START, 100.));
    assert!(has(g.frame(), EventKind::Respawn));
}

#[test]
fn shoal_and_boundary_release() {
    let i = ISLANDS[0];
    for (pos, yaw, kind) in [
        (i.pos + Vec2::Y * (i.radius + 20.), 0., EventKind::Ground),
        (
            Vec2::new(BOUNDARY - 5., 0.),
            std::f32::consts::FRAC_PI_2,
            EventKind::Boundary,
        ),
    ] {
        let mut g = Game::restore(&scene(pos, yaw, 9.));
        let mut touched = false;
        for _ in 0..780 {
            g.step(Helm {
                sail: 2,
                ..Default::default()
            });
            let f = g.frame();
            touched |= has(f, kind);
            assert!(f.ship.pos().distance(i.pos) > i.radius + 1.9);
            assert!(f.ship.pos().length() <= BOUNDARY + 0.01);
        }
        assert!(
            touched
                && g.frame().ship.pos().distance(i.pos) > i.radius + 14.
                && g.frame().ship.pos().length() < BOUNDARY - 10.,
            "{:?}",
            g.frame()
        );
    }
}

#[test]
fn warning_dim_and_detection() {
    for dim in [false, true] {
        let mut f = scene(STATIONS[0], 0., 0.);
        f.enemies.push(Vessel {
            id: 2,
            x: 129.,
            hp: 60.,
            ..f.ship
        });
        let mut g = Game::restore(&f);
        for _ in 0..45 {
            g.step(Helm {
                dim,
                ..Default::default()
            });
        }
        assert_eq!(g.frame().enemies[0].flash > 0., !dim);
        assert!(!has(g.frame(), EventKind::EnemyCannon));
        for _ in 0..30 {
            g.step(Helm {
                dim,
                ..Default::default()
            });
        }
        assert_eq!(g.frame().shots.len(), if dim { 0 } else { 2 });
    }
}

#[test]
fn bow_to_bow_collision_separates() {
    let mut f = scene(Vec2::new(0., -220.), 0., 8.);
    f.enemies.push(Vessel {
        id: 2,
        z: -239.,
        hp: 60.,
        yaw: std::f32::consts::PI,
        ..f.ship
    });
    let mut g = Game::restore(&f);
    let mut closest = f32::INFINITY;
    let mut contact = false;
    for _ in 0..390 {
        g.step(Helm {
            sail: 2,
            ..Default::default()
        });
        let f = g.frame();
        contact |= has(f, EventKind::Ground);
        closest = closest.min(f.ship.pos().distance(f.enemies[0].pos()));
    }
    assert!(contact && (12.5..14.2).contains(&closest), "{closest}");
    assert!(g.frame().ship.pos().distance(g.frame().enemies[0].pos()) > 24.);
}

#[test]
fn restore_ballistics_range_and_event_bound() {
    let mut g = Game::restore(&scene(Vec2::new(0., -265.), 0., 0.));
    let helm = Helm {
        fire: [false, true],
        elevation: [0., 0.39],
        ..Default::default()
    };
    g.step(helm);
    let s = g.frame().shots[0];
    for i in 0..125 {
        g.step(Helm {
            sail: i % 2,
            ..Default::default()
        });
    }
    let f = g.frame();
    assert_eq!(f.events.len(), 32);
    let t = 125. * DT;
    let predicted = Vec3::from(s.p) + Vec3::from(s.v) * t - Vec3::Y * 0.5 * GRAVITY * t * t;
    assert!(predicted.distance(Vec3::from(f.shots[0].p)) < 0.002);
    let mut restored = Game::restore(f);
    for _ in 0..130 {
        g.step(Helm::default());
        restored.step(Helm::default());
        assert_eq!(g.frame().shots, restored.frame().shots);
    }
    assert!(restored.frame().shots.is_empty());
    let splash = restored
        .frame()
        .events
        .iter()
        .find(|e| e.kind == EventKind::Splash)
        .unwrap();
    let range = Vec2::new(splash.p[0] - s.p[0], splash.p[2] - s.p[2]).length();
    assert!((RANGE - 0.01..RANGE + 1.2).contains(&range));
}

#[test]
fn rudder_recenters_and_turns_at_rest() {
    let mut g = Game::restore(&scene(STATIONS[0], 0., 0.));
    for _ in 0..240 {
        g.step(Helm {
            rudder: 1.,
            ..Default::default()
        });
    }
    assert!((20.0..23.0).contains(&g.frame().ship.yaw.to_degrees()));
    for _ in 0..150 {
        g.step(Helm::default());
    }
    assert!(g.frame().rudder.abs() < 0.001);
    assert!((23.9..24.1).contains(&g.frame().ship.yaw.to_degrees()));
}

#[test]
fn enemy_volley_connects_and_must_reload() {
    let mut f = scene(STATIONS[0], 0., 0.);
    f.enemies.push(Vessel {
        id: 2,
        x: 66.,
        hp: 60.,
        ..f.ship
    });
    let mut g = Game::restore(&f);
    let mut first = None;
    let mut muzzle_count = 0;
    for _ in 0..340 {
        g.step(Helm::default());
        let f = g.frame();
        for e in &f.events {
            if e.kind == EventKind::EnemyCannon && e.time == f.time {
                first.get_or_insert(f.tick);
                muzzle_count += 1;
            }
        }
    }
    let f = g.frame();
    assert_eq!(muzzle_count, 2);
    assert!(first.unwrap() >= 56);
    assert!(f.ship.hp == 92. || f.ship.hp == 84., "{f:?}");
}

#[test]
fn storm_masks_dim_ship_and_hull_tracks_rough_water() {
    let mut g = Game::new(9);
    g.set_stress();
    let mut f = g.frame().clone();
    f.enemies.truncate(1);
    f.cargo = 1;
    f.taken = [true, false, false, false];
    f.ship.speed = 0.;
    f.enemies[0].speed = 0.;
    let mut g = Game::restore(&f);
    let mut sum = 0.;
    for _ in 0..900 {
        g.step(Helm {
            dim: true,
            ..Default::default()
        });
        let f = g.frame();
        assert!(f.storm > 0.99);
        assert!(!has(f, EventKind::EnemyCannon));
        sum += (f.ship.y - wave(f.ship.pos(), f.time)).powi(2);
        assert!(f.ship.pitch.abs() <= 0.32 && f.ship.roll.abs() <= 0.4);
    }
    let rms = (sum / 900.).sqrt();
    eprintln!("storm RMS {rms:.4} m");
    assert!(rms < 0.55);
}
