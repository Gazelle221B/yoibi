use super::*;

#[test]
fn twelve_minutes_with_live_entity_and_collider_accounting() {
    let mut g = Game::new(412);
    let mut peak_shots = 0;
    for _ in 0..(12 * 60 * 60) {
        let mut helm = autopilot_with_chart(g.frame(), g.chart());
        helm.fire = [true, true];
        helm.elevation = [0.24, 0.32];
        g.step(helm);
        let f = g.frame();
        let ships = 1 + f.enemies.len();
        assert_eq!(g.sea.counts(), (ships, g.chart().islands.len() + ships));
        assert_eq!(g.world.len() as usize, ships + f.shots.len());
        assert!(f.enemies.len() <= MAX_FOES && f.shots.len() <= MAX_SHOTS && f.events.len() <= 32);
        assert!(f.events.windows(2).all(|pair| pair[0].seq < pair[1].seq));
        assert!(f.events.iter().all(|ev| f.time - ev.time < 2.
            && Vec3::from(ev.p).is_finite()
            && Vec3::from(ev.dir).is_finite()));
        assert!(
            f.shots
                .iter()
                .all(|s| Vec3::from(s.p).is_finite() && Vec3::from(s.v).is_finite())
        );
        assert!(
            [f.time, f.rudder, f.gathering, f.sinking, f.storm]
                .into_iter()
                .all(f32::is_finite)
        );
        for v in f.enemies.iter().chain([&f.ship]) {
            assert!(v.xyz().is_finite() && v.pos().length() <= BOUNDARY + 0.01);
            assert!(
                [
                    v.yaw,
                    v.pitch,
                    v.roll,
                    v.speed,
                    v.hp,
                    v.flash,
                    v.cooldown[0],
                    v.cooldown[1]
                ]
                .into_iter()
                .all(f32::is_finite)
            );
        }
        peak_shots = peak_shots.max(f.shots.len());
    }
    let f = g.frame();
    eprintln!(
        "{} ticks: {} voyages, {} losses, {} kills, {} peak shots",
        f.tick, f.voyages, f.losses, f.kills, peak_shots
    );
    assert!(f.voyages >= 5 && peak_shots >= 8);
}
