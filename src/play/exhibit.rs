//! Optical and technical exhibits run on their own local game. The returning
//! captain gets the previous helm, route, music, and camera back.
use super::*;
pub(super) struct Berth {
    helm: Helm,
    steering: bool,
    port: bool,
    target: Option<usize>,
    songs: Songbook,
    rig: Rig,
    hit: u32,
    knot: u32,
    perf: bool,
}
impl Voyage {
    pub fn enter_demo(&mut self, stress: bool) {
        if self.crew.role != Role::Solo {
            return;
        }
        if self.demo.is_some() {
            self.leave_demo();
            return;
        }
        self.berth = Some(Berth {
            helm: self.helm,
            steering: self.self_steer,
            port: self.focus_port,
            target: self.focus_lamp,
            songs: std::mem::replace(&mut self.songs, Songbook::new()),
            rig: std::mem::take(&mut self.rig),
            hit: self.shot_hits,
            knot: self.knot,
            perf: self.show_perf,
        });
        let mut g = Game::new(self.live.frame().seed);
        if stress {
            g.set_stress();
        }
        self.self_steer = false;
        self.demo = Some(g);
        self.stress = stress;
        self.showcase_clock = 0.;
        self.scene = 0;
        self.page = Page::Sail;
        self.cut();
        self.intro = false;
        self.manual_fleet = false;
        if !stress && self.prefs.automatic_songs {
            self.sing(3, 0., false);
        }
        self.rig.lens = if stress { Lens::Chase } else { Lens::Orbit };
    }
    pub fn leave_demo(&mut self) {
        if self.demo.take().is_some() {
            self.stress = false;
            self.showcase_clock = 0.;
            self.crowd = 0;
            self.idle = 0.;
            self.festival_time = 0.;
            self.wave_start = -999.;
            self.manual_fleet = false;
            self.cut();
            if let Some(d) = self.berth.take() {
                self.helm = d.helm;
                self.focus_lamp = d.target;
                self.focus_port = d.port;
                self.self_steer = d.steering;
                self.rig = d.rig;
                self.shot_hits = d.hit;
                self.knot = d.knot;
                self.show_perf = d.perf;
                self.songs = d.songs;
                if let Some(id) = self.songs.id {
                    self.sounds
                        .push(Sound::Sing(id, self.songs.clock, 0.78, 0.72));
                }
            }
            self.toast("操舵を再開");
        }
    }
    pub fn exhibit_shot(&self) -> u32 {
        self.scene
    }
    pub fn is_gallery(&self) -> bool {
        self.manual_fleet
    }
    pub(super) fn next_fleet(&mut self) {
        if self.crew.role != Role::Solo {
            return;
        }
        if self.stress {
            self.leave_demo();
        }
        if !self.demo() {
            self.enter_demo(false);
        }
        self.crowd = if !self.manual_fleet {
            1_000
        } else {
            match self.crowd {
                1_000 => 10_000,
                10_000 => 100_000,
                _ => 0,
            }
        };
        if self.crowd == 0 {
            self.leave_demo();
            return;
        }
        if !self.manual_fleet {
            self.demo = Some(Game::new(self.live.frame().seed));
            self.cut();
            if self.prefs.automatic_songs {
                self.sing(5, 0., false);
            }
        }
        self.manual_fleet = true;
        self.rig.reset();
        self.festival_time = 0.;
        self.wave_start = -999.;
    }
    pub(super) fn tour(&mut self, delta: f32) {
        if self.crowd > 0 && (self.rig.look_delay <= 0. || self.festival_time < 3.) {
            self.festival_time += delta;
        }
        if self.manual_fleet || self.stress {
            return;
        }
        self.showcase_clock = (self.showcase_clock + delta) % 108.;
        let scene = match self.showcase_clock {
            t if t < 9. => 0,
            t if t < 18. => 1,
            t if t < 26. => 2,
            t if t < 36. => 3,
            t if t < 44. => 4,
            t if t < 92. => 5,
            t if t < 100. => 6,
            _ => 7,
        };
        if scene == self.scene {
            return;
        }
        self.scene = scene;
        self.rig.reset();
        if matches!(scene, 0 | 3 | 5 | 6) {
            let mut g = Game::new(self.live.frame().seed);
            if scene == 3 {
                g.set_stress();
            }
            self.demo = Some(g);
            self.cut();
            self.crowd = if scene == 5 { 100_000 } else { 0 };
            self.festival_time = 0.;
            self.wave_start = if scene == 5 {
                self.elapsed + 34.
            } else {
                -999.
            };
            if self.prefs.automatic_songs {
                self.sing(
                    match scene {
                        0 => 3,
                        3 => 4,
                        5 => 5,
                        _ => 0,
                    },
                    0.,
                    false,
                );
            }
        }
        self.rig.lens = match scene {
            1 | 4 => Lens::Chase,
            2 => Lens::Helm,
            6 => Lens::Survey,
            7 => Lens::Deck,
            _ => Lens::Orbit,
        };
    }
}
