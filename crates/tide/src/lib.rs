//! Authoritative fixed-step sailing simulation. One call to step is 1/60 s.
#[cfg(test)]
mod endurance;
mod guns;
mod pilot;
mod sea;

use chart::*;
use glam::{Vec2, Vec3};
use hecs::{Entity, World};
use pilot::Brain;
pub use pilot::{autopilot, autopilot_with_chart};
use sea::{Hull, Sea, waterline};

pub struct Game {
    f: Frame,
    chart: Chart,
    world: World,
    sea: Sea,
    player: Entity,
    seq: u32,
    gun: u32,
}

fn vessel(id: u32, pos: Vec2, yaw: f32, time: f32, hp: f32) -> Vessel {
    let water = waterline(pos, yaw, time);
    Vessel {
        id,
        x: pos.x,
        z: pos.y,
        y: water.x,
        pitch: water.y,
        roll: water.z,
        yaw,
        hp,
        speed: 6.,
        ..Vessel::default()
    }
}

fn bounded(x: f32, min: f32, max: f32) -> f32 {
    if x.is_finite() { x.clamp(min, max) } else { 0. }
}

impl Game {
    pub fn new(seed: u32) -> Self {
        Self::restore(&Frame {
            seed,
            ship: vessel(1, START, 0., 0., 100.),
            sail: 2,
            ..Frame::default()
        })
    }

    /// A guest captain starts abreast of the harbour channel, away from
    /// the host. All berths are inside the port and outside the beacon rock.
    pub fn from_berth(seed: u32, berth: u32) -> Self {
        let side = if berth & 1 == 0 { 1. } else { -1. };
        let at = Vec2::new(
            side * (15. + 14. * ((berth >> 1) & 1) as f32),
            START.y + 18. * ((berth >> 2) % 3) as f32,
        );
        Self::restore(&Frame {
            seed,
            ship: vessel(1, at, 0., 0., 100.),
            sail: 2,
            ..Frame::default()
        })
    }

    /// Rebuild a validated snapshot. Lateral momentum, wave spring rates and
    /// pursuit memory aren't transmitted, so resume from forward motion.
    pub fn restore(frame: &Frame) -> Self {
        let chart = Chart::for_voyage(frame.seed, frame.tide.max(frame.voyages));
        let mut f = frame.clone();
        f.tide = f.tide.max(f.voyages);
        if f.dawn() {
            f.enemies.clear();
            f.shots.clear();
            f.cargo = 0;
            f.taken = [false; 4];
            f.storm = 0.;
            f.squall_ticks = 0;
            f.pursuit_ticks = 0;
            f.nearby = None;
            f.gathering = 0.;
        }
        // Older saves may put a hull inside newly generated land. Keep valid
        // snapshots exact, including normal shallow contacts with the shore.
        if sea::refloat(&mut f.ship, &chart, f.time) {
            f.nearby = None;
            f.gathering = 0.;
            f.storm = storm_at(f.ship.pos(), f.storm_time());
        }
        for enemy in &mut f.enemies {
            sea::refloat(enemy, &chart, f.time);
        }
        let mut sea = Sea::new(&chart);
        let mut world = World::new();
        let player = world.spawn((sea.launch(f.ship, f.rudder),));
        for &v in &f.enemies {
            world.spawn((sea.launch(v, 0.), Brain::default()));
        }
        for &s in &f.shots {
            world.spawn((s,));
        }
        let seq = frame
            .events
            .last()
            .map_or((frame.tick as u32).wrapping_mul(32), |ev| ev.seq);
        Self {
            f,
            chart,
            world,
            sea,
            player,
            seq,
            gun: 0,
        }
    }

    pub fn chart(&self) -> &Chart {
        &self.chart
    }

    pub fn frame(&self) -> &Frame {
        &self.f
    }

    /// Start a busy, playable encounter with a clear lane in the storm.
    pub fn set_stress(&mut self) {
        let p = STRESS_FLEET[0];
        let mut f = Frame {
            seed: self.f.seed,
            ship: vessel(1, p, 0., 0., 100.),
            sail: 2,
            storm: storm_at(p, 0.),
            cargo: 3,
            taken: [true, true, true, false],
            ..Frame::default()
        };
        for (id, pos) in (2..).zip(STRESS_FLEET.into_iter().skip(1)) {
            f.enemies.push(vessel(id, pos, 0., 0., 60.));
        }
        *self = Self::restore(&f);
    }

    fn emit(&mut self, kind: EventKind, p: Vec3, dir: Vec3, value: u32) {
        self.seq = self.seq.wrapping_add(1);
        if self.f.events.len() >= 32 {
            self.f.events.remove(0);
        }
        self.f.events.push(Event {
            kind,
            time: self.f.time,
            seq: self.seq,
            p: p.to_array(),
            dir: dir.to_array(),
            value,
        });
    }

    fn signal(&mut self, kind: EventKind, value: u32) {
        self.emit(kind, self.f.ship.xyz(), Vec3::ZERO, value);
    }

    /// Align only an empty hull in the harbour. Clock corrections below
    /// 250 ms are ignored to keep repeated browser updates visually stable.
    pub fn align_sea(&mut self, tide: u32, phase: f32) {
        if self.f.cargo != 0 || self.f.ship.pos().length() > PORT_RADIUS || !self.f.alive() {
            return;
        }
        if self.f.voyages > 0 && tide > self.f.tide && tide <= MAX_TIDE {
            self.f.tide = tide;
            self.chart = Chart::for_voyage(self.f.seed, tide);
        }
        let period = std::f32::consts::TAU / 0.003;
        if phase.is_finite() && (0. ..period).contains(&phase) {
            let now = self.f.storm_time().rem_euclid(period);
            let delta = (phase - now + period * 0.5).rem_euclid(period) - period * 0.5;
            if delta.abs() > 0.25 {
                self.f.storm_offset += delta;
            }
        }
    }

    fn next_dusk(&mut self) {
        self.f.seed = self.f.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        self.f.night_lamps = 0;
        self.f.night_score = 0;
        self.f.dawn_tick = 0;
        self.f.next_dusk_ticks = 0;
        self.unload();
        // Rebuild island collision proxies for the new procedural chart.
        // Preserve authoritative tick and event sequence across the evening.
        let seq = self.seq;
        let mut next = Self::restore(&self.f);
        next.seq = seq;
        *self = next;
    }

    pub fn step(&mut self, input: Helm) {
        self.step_with_chorus(input, false);
    }

    /// Synchronized crew responses grant 5% extra canvas power on the captain.
    pub fn step_with_chorus(&mut self, mut input: Helm, chorus: bool) {
        self.f.tick += 1;
        self.f.time = (self.f.tick as f64 / 60.) as f32;
        self.f.events.retain(|e| self.f.time - e.time < 2.);
        self.gun = 0;
        if !self.f.alive() {
            self.respawn();
            return;
        }
        input.rudder = bounded(input.rudder, -1., 1.);
        input.sail = input.sail.min(2);
        input.aim = input.aim.map(|x| bounded(x, -0.79, 0.79));
        input.elevation = input.elevation.map(|x| bounded(x, -0.08, 0.42));
        if self.f.sail != input.sail {
            self.f.sail = input.sail;
            self.signal(EventKind::Sail, input.sail as u32);
        }
        self.f.dimmed = input.dim;
        let mut orders = [None; MAX_FOES];
        let brake = input.gather
            && self.f.cargo < MAX_CARGO
            && self
                .f
                .nearest_with_chart(&self.chart)
                .is_some_and(|i| self.f.ship.pos().distance(self.chart.stations[i]) <= 54.);
        for h in self.world.query_mut::<&mut Hull>() {
            h.v.cooldown =
                h.v.cooldown
                    .map(|t| if t <= DT + 0.00001 { 0. } else { t - DT });
            h.v.flash = (h.v.flash - DT * 3.5).max(0.);
        }
        let wind = self.chart.wind(self.f.time);
        self.sea.steer(
            &mut self.world.get::<&mut Hull>(self.player).unwrap(),
            input.rudder,
            input.sail,
            brake,
            wind,
            chorus,
        );
        for (slot, (id, (h, brain))) in self
            .world
            .query_mut::<(Entity, (&mut Hull, &mut Brain))>()
            .into_iter()
            .enumerate()
        {
            let order = brain.think(h.v, &self.f, &self.chart);
            if order.warning {
                h.v.flash = h.v.flash.max(0.65);
            }
            if let Some(side) = order.fire {
                orders[slot] = Some((id, side));
            }
            self.sea
                .steer(h, order.rudder, order.sail, false, wind, false);
        }
        self.sea.step();
        let mut contact = None;
        for (id, h) in self.world.query_mut::<(Entity, &mut Hull)>() {
            let touch = self.sea.read(h, &self.f);
            if id == self.player {
                contact = touch;
                self.f.rudder = h.rudder;
            }
        }
        self.observe();
        if let Some(kind) = contact {
            self.signal(kind, 0);
        }
        self.f.storm = if self.f.dawn() {
            0.
        } else {
            storm_at(self.f.ship.pos(), self.f.storm_time())
        };
        if !self.f.dawn() {
            self.fly();
        }
        self.observe();
        if self.f.ship.hp <= 0. {
            self.sink();
            return;
        }
        self.actions(input);
        for side in 0..2 {
            if !self.f.dawn() && input.fire[side] && self.f.ship.cooldown[side] <= 0. {
                self.volley(self.player, side, input, guns::select(&self.f, input, side));
            }
        }
        for (id, side) in orders.into_iter().flatten() {
            if self.world.contains(id) {
                self.volley(id, side, Helm::default(), Some(self.f.ship));
            }
        }
        self.observe();
        self.f.shots.clear();
        self.f
            .shots
            .extend(self.world.query_mut::<&Shot>().into_iter().copied());
    }

    fn observe(&mut self) {
        self.f.enemies.clear();
        for (id, h) in self.world.query_mut::<(Entity, &Hull)>() {
            if id == self.player {
                self.f.ship = h.v;
            } else {
                self.f.enemies.push(h.v);
            }
        }
    }

    fn actions(&mut self, input: Helm) {
        let ship = self.f.ship;
        let repair =
            input.repair && input.sail <= 1 && ship.speed <= SALVAGE_SPEED && ship.hp < 100.;
        if repair {
            if !self.f.repairing {
                self.signal(EventKind::Repair, 8);
            }
            self.world.get::<&mut Hull>(self.player).unwrap().v.hp = (ship.hp + 8. * DT).min(100.);
        }
        self.f.repairing = repair;
        if self.f.dawn() {
            if input.gather && ship.pos().length() <= PORT_RADIUS {
                self.f.next_dusk_ticks = (self.f.next_dusk_ticks + 1).min(90);
                if self.f.next_dusk_ticks == 90 {
                    self.next_dusk();
                }
            } else {
                self.f.next_dusk_ticks = 0;
            }
            return;
        }
        if self.f.cargo > 0 && ship.pos().distance(PORT) <= PORT_RADIUS {
            let points = bounty(self.f.cargo);
            self.f.night_score += self.f.haul_bonus();
            self.f.night_lamps = (self.f.night_lamps + self.f.cargo).min(20);
            self.f.banked += self.f.cargo as u32;
            self.f.total_score += points;
            self.f.voyages += 1;
            // A maximum remote tide must never make the local save invalid.
            self.f.tide = self.f.tide.saturating_add(1).min(MAX_TIDE);
            self.chart = Chart::for_voyage(self.f.seed, self.f.tide);
            if self.f.dawn() {
                self.f.dawn_tick = self.f.tick;
                self.f.storm = 0.;
            }
            self.signal(EventKind::Bank, points);
            self.unload();
        }
        if self.f.dawn() {
            self.f.nearby = None;
            self.f.gathering = 0.;
            return;
        }
        self.f.nearby = self
            .chart
            .stations
            .iter()
            .position(|p| p.distance(ship.pos()) <= SALVAGE_RADIUS)
            .map(|i| i as u8);
        if let Some(i) = self.f.nearby.filter(|&i| {
            input.gather
                && !self.f.taken[i as usize]
                && self.f.cargo < MAX_CARGO
                && ship.speed <= SALVAGE_SPEED
        }) {
            self.f.gathering += DT / HOLD_SECONDS;
            if self.f.gathering >= 1. - 1e-5 {
                self.f.gathering = 0.;
                self.f.taken[i as usize] = true;
                self.f.cargo += 1;
                self.signal(EventKind::Collect, self.f.cargo as u32);
                self.pursuer();
            }
        } else {
            self.f.gathering = 0.;
        }
        if self.f.cargo >= 2 {
            if self.f.storm >= 0.62 {
                self.f.squall_ticks = (self.f.squall_ticks + 1).min(600);
            }
            if !self.f.dimmed && self.f.enemies.len() < MAX_FOES {
                let seconds = 45 - 5 * (self.f.watch() - 1) - 5 * (self.f.cargo - 2);
                self.f.pursuit_ticks = (self.f.pursuit_ticks + 1).min(2700);
                if self.f.pursuit_ticks >= u16::from(seconds) * 60 && self.pursuer() {
                    self.f.pursuit_ticks = 0;
                }
            }
        }
    }

    fn pursuer(&mut self) -> bool {
        if self.f.enemies.len() >= MAX_FOES {
            return false;
        }
        let id = (2..=5)
            .find(|&id| self.f.ship.id != id && self.f.enemies.iter().all(|e| e.id != id))
            .unwrap();
        let seed = self.f.seed.wrapping_mul(0x9e3779b9) ^ ((self.f.tick as u32).wrapping_mul(7919));
        let start = (seed >> 8) as f32 * (std::f32::consts::TAU / 16777216.);
        for n in 0..48 {
            let offset = forward(start + n as f32 * 2.4) * (150. + (n % 5) as f32 * 9.);
            let p = self.f.ship.pos() + offset;
            if p.length() > BOUNDARY - 24.
                || self
                    .chart
                    .islands
                    .iter()
                    .any(|i| p.distance(i.pos) < i.radius + 22.)
                || self.f.enemies.iter().any(|e| p.distance(e.pos()) < 40.)
            {
                continue;
            }
            let hp = 60. + 10. * f32::from(self.f.watch() - 1);
            let mut e = vessel(id, p, bearing(-offset), self.f.time, hp);
            e.cooldown = [2.; 2];
            self.world.spawn((self.sea.launch(e, 0.), Brain::default()));
            // Collection and a timed reinforcement can share the same tick.
            self.f.enemies.push(e);
            return true;
        }
        false
    }

    fn volley(&mut self, id: Entity, side: usize, input: Helm, target: Option<Vessel>) {
        let hostile = id != self.player;
        let count = if hostile { 2 } else { 4 };
        if self.f.shots.len() + self.gun as usize + count > MAX_SHOTS {
            return;
        }
        let v = {
            let mut h = self.world.get::<&mut Hull>(id).unwrap();
            h.v.cooldown[side] = if hostile {
                [5., 4.7, 4.4, 4.1, 3.8][self.f.watch() as usize - 1]
            } else {
                RELOAD
            };
            h.v.flash = 1.;
            h.v
        };
        for index in 0..count {
            let bow = (index as f32 - (count - 1) as f32 * 0.5) * if hostile { 6. } else { 2. };
            let miss = if hostile {
                ((self.f.time * 1.7 + v.id as f32).sin() * 3.) + bow
            } else {
                0.
            };
            let (p, dir) = guns::aim(v, side, bow, input, target, miss);
            let id = ((self.f.tick as u32) << 4) | self.gun;
            self.gun += 1;
            self.world.spawn((Shot {
                id,
                hostile,
                p: p.to_array(),
                v: (dir * SHOT_SPEED).to_array(),
            },));
            self.emit(
                if hostile {
                    EventKind::EnemyCannon
                } else {
                    EventKind::Cannon
                },
                p,
                dir,
                side as u32,
            );
        }
    }

    fn fly(&mut self) {
        let mut impacts = Vec::new();
        for (id, s) in self.world.query_mut::<(Entity, &mut Shot)>() {
            if let Some(hit) = guns::advance(s, &self.f, &self.chart) {
                impacts.push((id, *s, hit));
            }
        }
        for (id, shot, impact) in impacts {
            self.world.despawn(id).unwrap();
            let p = Vec3::from(shot.p);
            let dir = Vec3::from(shot.v).normalize_or_zero();
            let guns::Impact::Hit(target) = impact else {
                self.emit(EventKind::Splash, p, dir, 0);
                continue;
            };
            let damage = if shot.hostile { 8 } else { 12 };
            let Some((victim, v)) = self
                .world
                .query_mut::<(Entity, &mut Hull)>()
                .into_iter()
                .find(|(_, h)| h.v.id == target)
                .map(|(id, h)| {
                    h.v.hp = (h.v.hp - damage as f32).max(0.);
                    h.v.flash = 1.;
                    (id, h.v)
                })
            else {
                continue;
            };
            self.emit(
                if shot.hostile {
                    EventKind::HullHit
                } else {
                    EventKind::EnemyHit
                },
                p,
                dir,
                damage,
            );
            if !shot.hostile && v.hp <= 0. {
                self.discard(victim);
                self.f.total_score += 60;
                self.f.kills += 1;
                let mut player = self.world.get::<&mut Hull>(self.player).unwrap();
                if player.v.hp > 0. {
                    player.v.hp = (player.v.hp + 15.).min(100.);
                }
                drop(player);
                self.emit(EventKind::EnemySunk, v.xyz(), Vec3::ZERO, 60);
                if v.pos().distance(self.f.ship.pos()) <= PRIZE_RANGE
                    && self.f.cargo < MAX_CARGO
                    && !self.f.dawn()
                {
                    self.f.cargo += 1;
                    self.emit(EventKind::Prize, v.xyz(), Vec3::ZERO, self.f.cargo as u32);
                }
            }
        }
    }

    fn discard(&mut self, id: Entity) {
        if let Ok(h) = self.world.get::<&Hull>(id) {
            self.sea.remove(&h);
        }
        self.world.despawn(id).unwrap();
    }

    fn unload(&mut self) {
        self.f.cargo = 0;
        self.f.squall_ticks = 0;
        self.f.pursuit_ticks = 0;
        self.f.taken = [false; 4];
        self.f.gathering = 0.;
        let others: Vec<_> = self
            .world
            .iter()
            .map(|r| r.entity())
            .filter(|&id| id != self.player)
            .collect();
        for id in others {
            self.discard(id);
        }
        self.f.enemies.clear();
        self.f.shots.clear();
    }

    fn sink(&mut self) {
        self.signal(EventKind::Sunk, self.f.cargo as u32);
        self.f.losses += 1;
        if !self.f.dawn() {
            self.f.night_lamps = self.f.night_lamps.saturating_sub(4);
        }
        self.f.sinking = 2.5;
        self.f.repairing = false;
        self.f.nearby = None;
        self.f.sail = 0;
        self.f.dimmed = false;
        self.unload();
    }

    fn respawn(&mut self) {
        self.f.sinking = (self.f.sinking - DT).max(0.);
        self.f.ship.y -= DT * 1.8;
        self.f.ship.roll += DT * 0.32;
        if self.f.sinking < 1e-5 {
            self.discard(self.player);
            self.f.sinking = 0.;
            self.f.ship = vessel(1, START, 0., self.f.time, 100.);
            self.f.storm = if self.f.dawn() {
                0.
            } else {
                storm_at(START, self.f.storm_time())
            };
            self.f.sail = 2;
            self.f.rudder = 0.;
            self.player = self.world.spawn((self.sea.launch(self.f.ship, 0.),));
            self.signal(EventKind::Respawn, 0);
        }
    }
}
