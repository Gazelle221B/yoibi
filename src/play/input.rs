use super::*;
macro_rules! keys{
    ($($id:ident),+)=> {
        #[repr(usize)]
        #[derive(Clone,Copy,Debug,PartialEq,Eq)]
        pub enum Key{$($id),+}
        impl Key{
            pub fn parse(code:&str)->Option<Self>{
                match code{$(stringify!($id)=>Some(Self::$id),)+ _=>None}
            }
        }
    }
}
keys!(
    KeyA,
    KeyD,
    KeyS,
    KeyW,
    KeyR,
    KeyE,
    KeyT,
    KeyF,
    KeyM,
    KeyV,
    KeyH,
    KeyZ,
    KeyB,
    KeyC,
    KeyG,
    KeyL,
    KeyX,
    KeyQ,
    KeyN,
    KeyJ,
    KeyP,
    KeyK,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
    Digit5,
    Digit6,
    Digit7,
    Digit8,
    Digit9,
    Digit0,
    Minus,
    Equal,
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    ArrowDown,
    Tab,
    ShiftLeft,
    ShiftRight,
    Enter,
    Escape,
    Space,
    Backspace,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    Mouse0,
    Mouse1,
    Mouse2,
    BracketLeft,
    BracketRight
);
impl Voyage {
    pub fn held(&self, k: Key) -> bool {
        self.keys[k as usize]
    }
    pub fn loose(&mut self) {
        self.keys.fill(false);
        self.muzzle = 0.;
        self.release_aim();
    }
    pub fn interact(&mut self) {
        self.idle = 0.;
        self.intro = false;
        if self.demo() && !self.stress {
            self.leave_demo();
        }
        if !self.christened {
            self.christened = true;
            if self.display.tick < 660 {
                self.call(calls::DEPART, 0.85);
            }
        }
    }
    fn release_aim(&mut self) {
        if let Some(lens) = self.pilot_view.take() {
            self.rig.lens = lens;
            self.rig.prev = None;
        }
    }
    fn side(&self) -> usize {
        if self.crew.role == Role::Guest && (1..=2).contains(&self.crew.seat) {
            return self.crew.seat as usize - 1;
        }
        if let Lens::Broadside(k) = self.rig.lens {
            return k;
        }
        if self.rig.free.abs() > 0.18 {
            return (self.rig.free > 0.) as usize;
        }
        let f = &self.display;
        let angle = |v: &chart::Vessel| wrap(bearing(v.pos() - f.ship.pos()) - f.ship.yaw);
        let weight = |v: &chart::Vessel| {
            (angle(v).abs() - std::f32::consts::FRAC_PI_2).abs()
                + 0.002 * f.ship.pos().distance(v.pos())
        };
        f.enemies
            .iter()
            .min_by(|a, b| weight(a).total_cmp(&weight(b)))
            .map_or(1, |v| (angle(v) > 0.) as usize)
    }
    fn start_aim(&mut self, side: usize) {
        if self.pilot_view.is_none() {
            self.pilot_view = Some(self.rig.lens);
        }
        self.rig.lens = Lens::Broadside(side);
    }
    /// Bit 0 consumes input over a menu, bit 1 indicates a hot control.
    pub fn pointer(&mut self, x: f32, y: f32, press: bool) -> u8 {
        use crate::ink::Action;
        let target = self.ink.cursor(Vec2::new(x, y));
        if self.page == Page::Sail {
            return 0;
        }
        if self.ink.page != self.page || self.hidden {
            return 1;
        }
        let Some(action) = target else {
            return 1;
        };
        if press {
            let tap = |v: &mut Self, k: Key| {
                v.key(k, true);
                v.key(k, false);
            };
            match action {
                Action::Key(key) => tap(self, key),
                Action::Menu(i) => {
                    self.wheel = i;
                    tap(self, Key::Enter);
                }
                Action::Song(i) => {
                    self.selected = i;
                    tap(self, Key::Enter);
                }
                Action::Adjust(i, step) => {
                    self.wheel = i;
                    self.setting(step);
                }
            }
        }
        3
    }
    pub fn look(&mut self, x: f32, y: f32) {
        if x.is_finite() && y.is_finite() && self.page == Page::Sail && (x.abs() + y.abs()) > 0. {
            if !self.manual_fleet {
                self.interact();
            }
            self.rig.look(x.clamp(-500., 500.), y.clamp(-500., 500.));
            if self.manual_fleet {
                self.rig.look_delay = 6.;
            }
        }
    }
    pub fn scroll(&mut self, amount: f32) {
        if !amount.is_finite() {
            return;
        }
        if self.manual_fleet {
            self.rig.look_delay = 6.;
        } else {
            self.interact();
        }
        if self.page == Page::Tavern {
            self.select_song(amount.signum() as i32);
            return;
        }
        if self.page != Page::Sail {
            return;
        }
        self.rig.zoom = (self.rig.zoom * 1.112_f32.powf(amount)).clamp(
            if self.manual_fleet { 0.08 } else { 0.73 },
            if self.manual_fleet { 5. } else { 2.4 },
        );
    }
    fn page(&mut self, to: Page) {
        if self.page == Page::Tavern {
            self.sample = false;
            if self.crew.role != Role::Guest && self.songs.id.is_some() {
                self.silence(0.67);
            }
        }
        self.loose();
        self.wheel = 0;
        self.page = if self.page == to { Page::Sail } else { to };
        if to == Page::Tavern && self.page == Page::Tavern {
            self.selected = if self.visits > 0 && self.song_open(music::HOMECOMING) {
                music::HOMECOMING
            } else {
                2
            };
            self.songs.streak = 0;
            self.songs.marks = 0;
            self.songs.total = 0;
            if self.crew.role != Role::Guest {
                self.sing(self.selected, 0., true);
            }
        }
        self.sounds.push(Sound::Cue(Cue::Ui, 0., 0.52));
    }
    fn select_song(&mut self, change: i32) {
        self.selected = (self.selected as i32 + change).rem_euclid(LIST.len() as i32) as u8;
        self.sounds.push(Sound::Cue(Cue::Ui, 0., 0.32));
    }
    fn setting(&mut self, s: i8) {
        let update = |x: &mut u8, min: u8, max: u8| {
            *x = (*x as i8 + s).clamp(min as i8, max as i8) as u8;
        };
        let p = &mut self.prefs;
        match self.wheel {
            0 => update(&mut p.master, 0, 10),
            1 => update(&mut p.music, 0, 10),
            2 => p.automatic_songs = !p.automatic_songs,
            3 => p.subtitles = !p.subtitles,
            4 => p.reduced = !p.reduced,
            5 => update(&mut p.ui, 8, 12),
            6 => p.assist = !p.assist,
            7 => p.caps = !p.caps,
            _ => (),
        }
        self.muted = false;
        self.volume();
        self.request_save = true;
    }
    pub fn volume(&mut self) {
        self.sounds.push(Sound::Volume(
            if self.muted {
                0.
            } else {
                self.prefs.master as f32 / 10.
            },
            self.prefs.music as f32 / 10.,
        ));
    }
    pub fn key(&mut self, k: Key, down: bool) {
        use Key::*;
        if self.held(k) == down {
            return;
        }
        if !down {
            self.keys[k as usize] = false;
            if matches!(k, Mouse2 | KeyQ | ShiftLeft | ShiftRight) {
                self.release_aim();
            }
            return;
        }
        if k == F2 {
            self.idle = 0.;
            self.enter_demo(false);
            return;
        }
        if k == F6 {
            if self.crew.role == Role::Solo {
                if self.stress {
                    self.leave_demo();
                } else {
                    self.leave_demo();
                    self.enter_demo(true);
                    self.toast("砲戦演習　F6 で元の航海へ");
                }
            }
            return;
        }
        if k == Escape && self.demo() {
            self.leave_demo();
            return;
        }
        if k == KeyH && self.manual_fleet {
            if self.elapsed - self.wave_start >= 1.25 {
                self.wave_start = self.elapsed;
                self.hear(self.display.seed.wrapping_mul(397), 1, 0., 0.83);
            }
            self.keys[k as usize] = true;
            return;
        }
        if !matches!(k, F3 | F9 | F4) {
            self.interact();
        }
        self.keys[k as usize] = true;
        if k == F9 {
            self.hidden = !self.hidden;
            return;
        }
        if k == F3 {
            self.show_perf = !self.show_perf;
            return;
        }
        if k == KeyP {
            self.muted = !self.muted;
            self.volume();
            return;
        }
        if k == Escape {
            if self.hidden {
                self.hidden = false;
                return;
            }
            if self.page == Page::Sail && self.pilot_view.is_some() {
                self.release_aim();
                return;
            }
            self.page(if self.page == Page::Sail {
                Page::Pause
            } else {
                Page::Sail
            });
            return;
        }
        match k {
            F1 => {
                self.page(Page::Pilot);
                return;
            }
            F7 => {
                self.page(Page::Options);
                return;
            }
            KeyM => {
                self.page(Page::Chart);
                return;
            }
            KeyT => {
                self.page(Page::Tavern);
                return;
            }
            KeyJ => {
                self.page(Page::Records);
                return;
            }
            KeyN => {
                self.to_bridge = true;
                if !cfg!(target_arch = "wasm32") {
                    self.page(Page::Crew);
                }
                return;
            }
            _ => (),
        }
        let was = self.page;
        match was {
            Page::Options => {
                match k {
                    ArrowUp | KeyW => self.wheel = (self.wheel + 7) % 8,
                    ArrowDown | KeyS => self.wheel = (self.wheel + 1) % 8,
                    ArrowLeft | KeyA => self.setting(-1),
                    ArrowRight | KeyD | Enter => self.setting(1),
                    _ => (),
                }
                return;
            }
            Page::Pause => {
                match k {
                    ArrowUp | KeyW => self.wheel = (self.wheel + 5) % 6,
                    ArrowDown | KeyS => self.wheel = (self.wheel + 1) % 6,
                    Enter => match self.wheel {
                        0 => self.page(Page::Sail),
                        1 => self.page(Page::Pilot),
                        2 => self.page(Page::Options),
                        3 => self.page(Page::Tavern),
                        4 => {
                            self.request_save = true;
                            self.toast(if self.home.is_some() {
                                "自分の船と実績を記録"
                            } else {
                                "航海記録を保存"
                            });
                            self.page(Page::Sail);
                        }
                        _ => {
                            self.request_save = true;
                            self.exit = true;
                        }
                    },
                    _ => (),
                }
                return;
            }
            Page::Tavern => {
                match k {
                    ArrowUp | KeyW | ArrowLeft | KeyA => self.select_song(-1),
                    ArrowDown | KeyS | ArrowRight | KeyD => self.select_song(1),
                    Enter => self.request_song(self.selected),
                    Space => self.tap(),
                    KeyB => self.silence(0.62),
                    F10 => self.sample = !self.sample,
                    _ => {
                        let q = k as i32 - Digit1 as i32;
                        if (0..music::HOTKEYS as i32).contains(&q) {
                            self.selected = q as u8;
                            self.request_song(self.selected);
                        }
                    }
                }
                return;
            }
            Page::Pilot | Page::Crew | Page::Records => {
                if k == Enter {
                    self.page(Page::Sail);
                }
                return;
            }
            Page::Chart => {
                match k {
                    Digit1 | Digit2 | Digit3 | Digit4 => {
                        let i = k as usize - Digit1 as usize;
                        if !self.display.dawn() && !self.display.taken[i] {
                            self.focus_lamp = Some(i);
                            self.focus_port = false;
                        }
                    }
                    Digit0 | KeyH => {
                        self.focus_lamp = None;
                        self.focus_port = true;
                    }
                    Enter => self.page(Page::Sail),
                    _ => (),
                }
                return;
            }
            Page::Sail => (),
        }
        if matches!(
            k,
            KeyW | KeyS | KeyA | KeyD | KeyE | ArrowLeft | ArrowRight | ArrowUp | ArrowDown | KeyR
        ) {
            self.self_steer = false;
        }
        match k {
            KeyW | ArrowUp => {
                self.helm.sail = (self.helm.sail + 1).min(2);
                if self.prefs.automatic_songs
                    && self.crew.role != Role::Guest
                    && self.display.tick < 900
                    && self.songs.quiet <= 0.
                    && self.songs.id.is_none()
                {
                    self.sing(0, 0., false);
                }
            }
            KeyS | ArrowDown => self.helm.sail = self.helm.sail.saturating_sub(1),
            KeyL => self.helm.dim = !self.helm.dim,
            KeyV => {
                self.release_aim();
                self.rig.free = 0.;
                self.rig.tilt = 0.;
                self.rig.lens = match self.rig.lens {
                    Lens::Chase => Lens::Deck,
                    Lens::Deck => Lens::Helm,
                    Lens::Helm => Lens::Orbit,
                    _ => Lens::Chase,
                };
                self.rig.prev = None;
            }
            KeyZ => {
                self.release_aim();
                self.rig.lens = if self.rig.lens == Lens::Lens {
                    Lens::Chase
                } else {
                    Lens::Lens
                };
                self.rig.prev = None;
            }
            KeyC => {
                self.rig.reset();
                self.pilot_view = None;
            }
            KeyQ => self.start_aim(if self.crew.role == Role::Guest {
                self.side()
            } else {
                0
            }),
            Mouse2 | ShiftLeft | ShiftRight => self.start_aim(self.side()),
            Tab => {
                if let Lens::Broadside(i) = self.rig.lens {
                    if self.crew.role != Role::Guest {
                        self.start_aim(1 - i);
                    }
                } else {
                    let from = self.target().0.unwrap_or(4);
                    self.focus_lamp = (1..=5)
                        .map(|j| (j + from) % 5)
                        .find(|&idx| {
                            idx == 4
                                || (self.display.cargo < chart::MAX_CARGO
                                    && !self.display.taken[idx])
                        })
                        .filter(|&idx| idx < 4);
                    self.focus_port = self.focus_lamp.is_none();
                }
            }
            KeyG => {
                if self.crew.role != Role::Guest {
                    self.self_steer = !self.self_steer;
                    if !self.self_steer {
                        self.helm.sail = self.display.sail;
                        self.helm.dim = self.display.dimmed;
                    }
                    self.toast(if self.self_steer {
                        "自動操舵　舵を切ると解除"
                    } else {
                        "手動操舵"
                    });
                }
            }
            Space | Mouse0 => self.muzzle = 0.12,
            KeyH | Digit1 | Digit2 | Digit3 | Digit4 => {
                let kind = if k == KeyH {
                    1
                } else {
                    k as u8 - Digit1 as u8 + 1
                };
                self.signal(kind);
            }
            KeyF => self.tap(),
            KeyB => {
                if self.songs.id.is_some() {
                    self.silence(0.65);
                } else {
                    self.next_song();
                }
            }
            KeyX => self.silence(0.5),
            KeyK => {
                self.request_save = true;
                self.toast(if self.home.is_some() {
                    "自分の船と実績を記録"
                } else {
                    "航海記録を保存"
                });
            }
            F4 => self.next_fleet(),
            F5 if self.crew.role == Role::Solo => {
                if self.reset_by <= self.elapsed {
                    self.toast("もう一度 F5 で現在の航海を終えて海図を更新");
                    self.reset_by = self.elapsed + 3.4;
                    return;
                }
                self.reset_by = 0.;
                let seed = self
                    .live
                    .frame()
                    .seed
                    .wrapping_mul(1664525)
                    .wrapping_add(1013904223);
                self.reset(seed);
                self.request_save = true;
                self.highlight(format!("新しい海図　{:08X}", seed));
            }
            F8 => {
                self.prefs.reduced = !self.prefs.reduced;
                self.request_save = true;
                self.toast(if self.prefs.reduced {
                    "カメラの揺れを抑制"
                } else {
                    "カメラの揺れを復元"
                });
            }
            _ => (),
        }
    }
    pub(super) fn read_helm(&mut self, dt: f32) {
        use Key::*;
        let sail = self.page == Page::Sail;
        let pressed = |a, b| sail && (self.held(a) || self.held(b));
        let rudder = pressed(KeyD, ArrowRight) as u8 as f32 - pressed(KeyA, ArrowLeft) as u8 as f32;
        let mut fire = [false; 2];
        if sail {
            if self.held(Space) || self.held(Mouse0) || self.muzzle > 0. {
                fire[self.side()] = true;
            }
            fire[0] |= self.held(BracketLeft);
            fire[1] |= self.held(BracketRight);
        }
        let repair = sail && self.held(KeyR);
        if repair {
            self.helm.sail = self.helm.sail.min(1);
        }
        self.helm = Helm {
            rudder,
            gather: sail
                && (self.held(KeyE)
                    || self.prefs.assist
                        && self
                            .display
                            .nearest_with_chart(self.map())
                            .is_some_and(|i| {
                                self.display
                                    .ship
                                    .pos()
                                    .distance_squared(self.map().stations[i])
                                    < 54. * 54.
                            })),
            repair,
            fire,
            aim: self.rig.aim,
            elevation: self.rig.elevate,
            ..self.helm
        };
        if self.crew.role == Role::Guest {
            self.muzzle = (self.muzzle - dt).max(0.);
        }
    }
    pub fn signal(&mut self, kind: u8) {
        if self.elapsed - self.last_horn < 1.25 {
            return;
        }
        self.last_horn = self.elapsed;
        self.seat_signal = kind;
        let tag = if self.crew.tag != 0 {
            self.crew.tag
        } else {
            self.display.seed.wrapping_mul(397)
        };
        self.hear(tag, kind, 0., 0.83);
    }
    pub fn hear(&mut self, tag: u32, kind: u8, pan: f32, gain: f32) {
        if !(1..=4).contains(&kind) || !pan.is_finite() || !gain.is_finite() {
            return;
        }
        self.bell = Some(Signal::new(tag, kind, self.elapsed, pan.clamp(-1., 1.)));
        self.sounds.push(Sound::Horn(tag, pan, gain));
        self.toast(
            [
                "合図",
                "灯路の合図",
                "敵船を発見",
                "修理を頼む",
                "帰港しよう",
            ][kind as usize],
        );
    }
}
