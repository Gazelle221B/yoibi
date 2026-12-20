use super::*;
impl Voyage {
    pub(super) fn call(&mut self, id: u8, gain: f32) {
        if !self.demo() || self.stress {
            self.sounds.push(Sound::Voice(id, 0., gain));
            let i = (id - 12) as usize;
            self.callout = Some((
                songs::CALLS[i],
                self.elapsed + [3.1, 2.6, 2.2, 1.8, 2.3, 2.3, 2.7, 3.3, 2.2, 3.2][i],
            ));
        }
    }
    fn light_return(&mut self, e: chart::Event) {
        let f = &self.display;
        let cargo = match e.value {
            700 => 4,
            450 => 3,
            250 => 2,
            _ => 1,
        };
        let points = e.value;
        let dock = Dock {
            seed: f.seed,
            tick: (f64::from(e.time) * 60.).round().max(0.) as u64,
            points,
            cargo,
            voyage: f.voyages,
            night_lamps: f.night_lamps,
            night_score: f.night_score,
        };
        if !self.demo() {
            self.collected = self.collected.saturating_add(cargo as u32);
            self.visits = self.visits.saturating_add(1);
            self.best = self.best.max(f.total_score.saturating_add(f.night_score));
            self.voyage_start = f.tick;
            self.request_save = true;
            self.docked.push(dock);
            self.focus_lamp = None;
            self.focus_port = false;
        }
        let lamps = f.night_lamps;
        let total = f.total_score.saturating_add(f.night_score);
        let previous = lamps.saturating_sub(cargo) / 4;
        let name = ["初更", "二更", "三更", "四更", "五更"][(lamps / 4).min(4) as usize];
        self.highlight(if lamps >= 20 {
            format!("暁　五更を越えた　合計 {} 点", total)
        } else if lamps / 4 > previous {
            format!(
                "{}　帰港 {} 灯　　夜明けまで {} 灯",
                name,
                cargo,
                20 - lamps
            )
        } else {
            format!(
                "帰港　{} 灯　基本 +{} 点　　夜明けまで {} 灯",
                cargo,
                points,
                20 - lamps
            )
        });
        if lamps >= 20 {
            self.toast("J　記録　　 港で E 長押し　次の宵へ");
        } else if let Some(track) = LIST.iter().find(|s| {
            s.unlock > self.collected.saturating_sub(cargo as u32) && s.unlock <= self.collected
        }) {
            self.toast(format!("新しい歌札　{}　　T　酒場へ", track.name));
        } else {
            self.toast("T　酒場で歌を選ぶ");
        }
        self.call(17, 0.88);
        if self.crew.role != Role::Guest && self.prefs.automatic_songs {
            self.sing(if lamps >= 20 { 3 } else { 10 }, 0., false);
        }
        if !self.self_steer && !self.demo() && self.crew.role != Role::Guest {
            self.helm.sail = 0;
        }
    }
    pub(super) fn effects(&mut self) {
        let f = &self.display;
        if self.weather < 0.62 && f.storm >= 0.62 {
            self.sounds.push(Sound::Cue(Cue::Thunder, 0.3, 1.));
            self.call(18, 0.91);
        }
        let f = &self.display;
        if f.storm > 0.45
            && (f.time - 1.37).rem_euclid(11.7) < 0.09
            && self.elapsed - self.hazard_time > 1.
        {
            self.sounds.push(Sound::Cue(Cue::Thunder, 0.45, 0.92));
            self.hazard_time = self.elapsed;
        }
        self.weather = f.storm;
        if self.elapsed - self.hazard_time > 19. && f.ship.speed > 3.8 && !self.demo() {
            let ahead = f.ship.pos() + forward(f.ship.yaw) * f.ship.speed * 2.65;
            if self
                .map()
                .islands
                .iter()
                .any(|i| i.pos.distance(ahead) < i.radius + 2.5)
            {
                self.call(13, 0.9);
                self.hazard_time = self.elapsed;
            }
        }
        let seq = self.last_seq;
        for i in 0..self.display.events.len() {
            let e = self.display.events[i];
            if e.seq.wrapping_sub(seq).wrapping_sub(1) >= i32::MAX as u32 {
                continue;
            }
            self.last_seq = e.seq;
            if e.kind != EventKind::Bank && self.display.time - e.time > 0.42 {
                continue;
            }
            let rel = Vec3::from_array(e.p) - self.camera.eye;
            let pan = rel.normalize_or_zero().dot(self.camera.side).clamp(-1., 1.);
            let gain = (64. / (25. + rel.length())).min(1.);
            let (cue, v) = match e.kind {
                EventKind::Sail => {
                    if e.value == 2 && self.elapsed - self.hazard_time > 6. {
                        self.call(14, 0.69);
                        self.hazard_time = self.elapsed;
                    }
                    (Cue::Sail, 0.85)
                }
                EventKind::Cannon => {
                    if self.rig.recoil < 0.08 {
                        self.rig.recoil = 0.67;
                        self.rig.shake = 1.12;
                        if self.elapsed - self.hazard_time > 8. {
                            self.call(20, 0.72);
                            self.hazard_time = self.elapsed;
                        }
                    }
                    (Cue::Cannon, 0.75)
                }
                EventKind::EnemyCannon => (Cue::EnemyCannon, 1.),
                EventKind::Splash => (Cue::Splash, 0.84),
                EventKind::HullHit | EventKind::Ground | EventKind::Boundary => {
                    self.amp = 0.76;
                    self.rig.shake = 1.8;
                    if self.display.ship.hp < 38. && self.elapsed - self.hazard_time > 12. {
                        self.call(19, 0.95);
                        self.hazard_time = self.elapsed;
                    }
                    self.toast(match e.kind {
                        EventKind::Ground => "座礁　舵を切って離脱",
                        EventKind::Boundary => "海域の端　反転してください",
                        _ => "被弾　R で修理",
                    });
                    (Cue::HullHit, 1.)
                }
                EventKind::EnemyHit => {
                    self.shot_hits += 1;
                    self.toast(format!("命中　{} 損傷", e.value));
                    (Cue::EnemyHit, 1.)
                }
                EventKind::EnemySunk => {
                    self.knot += 1;
                    self.highlight("追手を撃沈　+60 点");
                    (Cue::Sink, 1.)
                }
                EventKind::Sunk => {
                    self.highlight("沈没　今夜の灯を最大四つ失い、灯台で再出航");
                    self.call(21, 0.95);
                    self.silence(0.34);
                    (Cue::Sink, 1.)
                }
                EventKind::Respawn => {
                    self.helm.sail = 2;
                    self.helm.dim = false;
                    self.rig.reset();
                    self.focus_lamp = None;
                    self.focus_port = false;
                    (Cue::Bell, 0.8)
                }
                EventKind::Repair => (Cue::Repair, 0.9),
                EventKind::Prize => {
                    self.focus_lamp = None;
                    self.focus_port = true;
                    self.highlight(format!("接舷　灯を奪った　積荷 {} 灯", e.value));
                    self.call(16, 0.88);
                    self.toast(if e.value == u32::from(chart::MAX_CARGO) {
                        "満載　灯台へ帰港"
                    } else {
                        "灯台へ帰港　または Tab で次の漂灯へ"
                    });
                    (Cue::Collect, 1.)
                }
                EventKind::Collect => {
                    self.focus_lamp = None;
                    self.focus_port = false;
                    self.highlight(format!("宵火を回収　{} 灯", e.value));
                    self.call(if e.value == 1 { 16 } else { 15 }, 0.88);
                    self.toast("灯台へ帰港　または Tab で次の漂灯へ");
                    (Cue::Collect, 1.)
                }
                EventKind::Bank => {
                    self.light_return(e);
                    (Cue::Bank, 1.)
                }
            };
            self.sounds
                .push(Sound::Cue(cue, pan * 0.82, (v * gain).min(1.)));
        }
    }
}
