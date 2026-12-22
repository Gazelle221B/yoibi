//! One captain's world, a separate exhibition world, and a read-only guest stream.
use crate::{
    gpu::{Context, Renderer},
    ink::Ink,
    songs::{self, LIST},
    speakers::Sound,
    view::{Camera, Lens, Rig},
    wire::{self, Crewmate, Stream},
    world::{Other, Picture, Stats},
};
use chart::{Chart, DT, EventKind, Frame, Helm, PORT, bearing, forward, wrap};
use glam::{Vec2, Vec3};
use sound::Cue;
use tide::{Game, autopilot_with_chart};
pub mod calls;
mod exhibit;
mod input;
mod log;
mod music;
mod score;
use exhibit::Berth;
pub use input::Key;
pub use music::Songbook;
#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    #[default]
    Sail,
    Chart,
    Pilot,
    Pause,
    Tavern,
    Records,
    Options,
    Crew,
}
#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    #[default]
    Solo,
    Captain,
    Guest,
}
#[derive(Debug, Clone, Copy)]
pub struct Dock {
    pub tick: u64,
    pub points: u32,
    pub cargo: u8,
    pub seed: u32,
    pub voyage: u32,
    pub night_lamps: u8,
    pub night_score: u32,
}
#[derive(Default)]
pub struct Crew {
    pub role: Role,
    pub mask: u8,
    pub seat: u8,
    pub traffic: u32,
    pub peers: Vec<Other>,
    pub escorted: bool,
    pub bonus: u32,
    pub links: u32,
    pub age: f32,
    pub tag: u32,
    pub singing: bool,
    helpers: [Crewmate; 3],
    stream: Stream,
    seq: u32,
}
#[derive(Clone, Copy, rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Debug, PartialEq, Eq)]
pub struct Preferences {
    pub subtitles: bool,
    pub reduced: bool,
    pub master: u8,
    pub music: u8,
    pub automatic_songs: bool,
    pub assist: bool,
    pub ui: u8,
    pub caps: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            subtitles: true,
            reduced: false,
            master: 8,
            music: 8,
            automatic_songs: true,
            assist: true,
            ui: 10,
            caps: true,
        }
    }
}
#[derive(Default)]
pub struct Meter {
    pub stats: Stats,
    pub frame_ms: f32,
    pub high_ms: f32,
    pub fps: f32,
    pub elapsed: f32,
    pub audio: bool,
    samples: Vec<f32>,
    pub packet: usize,
    pub renderer: String,
    pub workers: u32,
}
impl Meter {
    pub(crate) fn push(&mut self, dt: f32) {
        if dt <= 0. || !dt.is_finite() {
            return;
        }
        self.elapsed += dt;
        self.samples.push(dt);
        if self.elapsed >= 0.5 {
            self.fps = self.samples.len() as f32 / self.elapsed;
            self.frame_ms = self.elapsed * 1000. / self.samples.len() as f32;
            self.samples.sort_by(f32::total_cmp);
            self.high_ms = self.samples[self.samples.len() * 95 / 100] * 1000.;
            self.elapsed = 0.;
            self.samples.clear();
        }
    }
}
// Keep the actual physics world while visiting another crew or sea. This
// preserves lateral velocity and in-flight shots as well as the saved voyage.
struct Anchorage {
    game: Game,
    start: u64,
    hits: u32,
    knot: u32,
    helm: Helm,
    christened: bool,
    target: Option<usize>,
    port: bool,
    steering: bool,
}
/// Fold four adjacent spectral bands into a drawable strip once per call.
/// The source is the exact same acoustic model used by the audio mixer.
pub struct Signal {
    pub tag: u32,
    pub kind: u8,
    pub start: f32,
    pub pan: f32,
    pub bands: [[f32; 4]; 36],
}
impl Signal {
    pub fn new(tag: u32, kind: u8, start: f32, pan: f32) -> Self {
        let bands = std::array::from_fn(|i| {
            let spectrum = sound::horn_profile(tag, (i as f32 + 0.5) * sound::HORN_SECONDS / 36.);
            std::array::from_fn(|g| {
                spectrum[g * 4..g * 4 + 4]
                    .iter()
                    .copied()
                    .fold(0., f32::max)
            })
        });
        Self {
            tag,
            kind,
            start,
            pan,
            bands,
        }
    }
    pub fn power(&self, now: f32) -> f32 {
        let u = (now - self.start) / sound::HORN_SECONDS;
        if !(0.0..1.0).contains(&u) {
            return 0.;
        }
        let index = (u * self.bands.len() as f32) as usize;
        self.bands[index.min(self.bands.len() - 1)]
            .iter()
            .copied()
            .fold(0., f32::max)
            .clamp(0., 1.)
    }
}

pub struct Voyage {
    home: Option<Anchorage>,
    berth: Option<Berth>,
    pub live: Game,
    demo: Option<Game>,
    guest_chart: Option<((u32, u32), Chart)>,
    pub display: Frame,
    prior: Frame,
    pub crew: Crew,
    pub rig: Rig,
    pub camera: Camera,
    pub prefs: Preferences,
    pub meter: Meter,
    pub songs: Songbook,
    pub sounds: Vec<Sound>,
    pub helm: Helm,
    pub page: Page,
    pub elapsed: f32,
    pub idle: f32,
    pub notification: Option<(String, f32)>,
    pub show_perf: bool,
    pub hidden: bool,
    pub stress: bool,
    pub control_margin: f32,
    pub crowd: usize,
    pub festival_time: f32,
    pub wave_start: f32,
    manual_fleet: bool,
    pub self_steer: bool,
    pub wheel: usize,
    pub selected: u8,
    pub docked: Vec<Dock>,
    pub best: u32,
    pub visits: u32,
    pub collected: u32,
    pub gate: u32,
    pub saved_at: u64,
    pub request_save: bool,
    pub seat_signal: u8,
    pub bell: Option<Signal>,
    pub to_bridge: bool,
    pub focus_lamp: Option<usize>,
    pub cover: bool,
    pub focus_port: bool,
    pub reset_by: f32,
    pub exit: bool,
    pub pilot_view: Option<Lens>,
    pub muted: bool,
    pub voyage_start: u64,
    pub callout: Option<(&'static str, f32)>,
    pub knot: u32,
    pub shot_hits: u32,
    pub highlight: Option<(String, f32)>,
    pub(crate) keys: [bool; 64],
    amp: f32,
    reef: f32,
    acc: f32,
    phase: f32,
    last_seq: u32,
    intro: bool,
    showcase_clock: f32,
    scene: u32,
    ink: Ink,
    christened: bool,
    hazard_time: f32,
    last_horn: f32,
    weather: f32,
    muzzle: f32,
    /// When each spoken line last began, in [`Voyage::elapsed`].
    said: [f32; calls::SECONDS.len()],
    /// The hull was under repair when the last frame was heard.
    mending: bool,
    pub sample: bool,
}
impl Voyage {
    pub fn new(seed: u32) -> Self {
        let live = Game::new(seed);
        let display = live.frame().clone();
        let mut rig = Rig::default();
        let camera = rig.camera(&display, live.chart(), 16. / 9., 0., true);
        Self {
            helm: Helm {
                sail: display.sail,
                elevation: [0.16; 2],
                ..Default::default()
            },
            live,
            home: None,
            berth: None,
            demo: None,
            guest_chart: None,
            prior: display.clone(),
            display,
            crew: Crew::default(),
            rig,
            camera,
            prefs: Preferences::default(),
            meter: Meter::default(),
            songs: Songbook::new(),
            sounds: vec![Sound::Volume(0.8, 0.8)],
            page: Page::Sail,
            elapsed: 0.,
            idle: 0.,
            notification: None,
            show_perf: false,
            hidden: false,
            stress: false,
            control_margin: 0.,
            crowd: 0,
            festival_time: 0.,
            wave_start: -999.,
            manual_fleet: false,
            self_steer: false,
            wheel: 0,
            selected: 0,
            docked: vec![],
            best: 0,
            visits: 0,
            collected: 0,
            gate: 0,
            saved_at: 0,
            request_save: false,
            seat_signal: 0,
            bell: None,
            to_bridge: false,
            focus_lamp: None,
            cover: false,
            focus_port: false,
            reset_by: 0.,
            exit: false,
            pilot_view: None,
            muted: false,
            voyage_start: 0,
            callout: None,
            knot: 0,
            shot_hits: 0,
            highlight: None,
            keys: [false; 64],
            amp: 0.,
            reef: 0.,
            acc: 0.,
            phase: 0.,
            last_seq: 0,
            intro: true,
            showcase_clock: 0.,
            scene: 0,
            ink: Ink::default(),
            christened: false,
            hazard_time: 0.,
            last_horn: -5.,
            weather: 0.,
            muzzle: 0.,
            said: [f32::NEG_INFINITY; calls::SECONDS.len()],
            mending: false,
            sample: false,
        }
    }
    pub fn map(&self) -> &Chart {
        self.guest_chart.as_ref().map_or_else(
            || self.demo.as_ref().unwrap_or(&self.live).chart(),
            |(_, g)| g,
        )
    }
    pub fn demo(&self) -> bool {
        self.demo.is_some()
    }
    pub fn intro(&self) -> f32 {
        if self.intro {
            (1. - (self.elapsed - 3.1) * 0.68).clamp(0., 1.)
        } else {
            0.
        }
    }
    pub fn paused(&self) -> bool {
        self.crew.role == Role::Solo
            && matches!(
                self.page,
                Page::Pause
                    | Page::Pilot
                    | Page::Tavern
                    | Page::Records
                    | Page::Options
                    | Page::Crew
            )
    }
    pub fn toast(&mut self, msg: impl Into<String>) {
        self.notification = Some((msg.into(), 3.4));
    }
    pub fn highlight(&mut self, msg: impl Into<String>) {
        self.highlight = Some((msg.into(), 3.8));
    }
    pub fn exposure(&mut self, s: f32) {
        self.amp = s;
    }
    fn cut(&mut self) {
        let f = self.demo.as_ref().unwrap_or(&self.live).frame();
        self.last_seq = f.events.last().map_or(0, |e| e.seq);
        self.display.clone_from(f);
        self.prior.clone_from(f);
        self.helm = Helm {
            sail: f.sail,
            dim: f.dimmed,
            elevation: [0.16; 2],
            ..Helm::default()
        };
        self.focus_lamp = None;
        self.focus_port = false;
        self.amp = 0.;
        self.acc = 0.;
        self.keys.fill(false);
        self.muzzle = 0.;
        self.mending = f.repairing;
        self.reef = (2 - f.sail) as f32 * 0.39;
        self.rig.reset();
        self.pilot_view = None;
        self.notification = None;
        self.highlight = None;
        self.callout = None;
        self.bell = None;
        self.silence(0.68);
    }
    pub fn reset(&mut self, seed: u32) {
        self.leave_demo();
        self.self_steer = false;
        self.live = Game::new(seed);
        self.cut();
        self.page = Page::Sail;
        self.voyage_start = 0;
        self.shot_hits = 0;
        self.knot = 0;
        self.christened = false;
        self.idle = 0.;
    }
    pub fn snapshot(&mut self) -> Vec<u8> {
        let (song, start) = self.songs.stamp();
        let data = wire::snapshot(self.live.frame(), song, start, self.songs.chorus);
        self.meter.packet = data.len();
        data
    }
    pub fn restore(&mut self, data: &[u8]) -> bool {
        let Some(s) = wire::unseal(data) else {
            return false;
        };
        self.leave_demo();
        self.live = Game::restore(&s.state);
        self.cut();
        self.christened = true;
        self.saved_at = s.state.tick;
        self.intro = false;
        self.collected = self.collected.max(s.state.banked);
        self.visits = self.visits.max(s.state.voyages);
        self.best = self
            .best
            .max(s.state.total_score.saturating_add(s.state.night_score));
        self.toast("航海を再開");
        true
    }
    pub fn orders(&mut self) -> Vec<u8> {
        self.crew.seq = self.crew.seq.wrapping_add(1);
        wire::controls(self.helm, self.crew.seq, self.songs.tap)
    }
    pub fn voyage_state(&self) -> &Frame {
        // Wire positions and the bank counter must describe the same tick.
        if self.crew.role == Role::Captain {
            self.live.frame()
        } else {
            &self.display
        }
    }
    pub fn command(&mut self, seat: u8, data: &[u8]) -> bool {
        if self.crew.role != Role::Captain
            || !(1..=3).contains(&seat)
            || self.crew.mask & (1 << seat) == 0
        {
            return false;
        }
        if let Some(x) = wire::read_orders(data) {
            self.crew.helpers[seat as usize - 1].accept(x)
        } else {
            false
        }
    }
    pub fn receive(&mut self, data: &[u8]) -> bool {
        if self.crew.role != Role::Guest {
            return false;
        }
        let Some(s) = wire::unseal(data) else {
            return false;
        };
        let prev = self
            .crew
            .stream
            .latest()
            .unwrap_or_else(|| self.live.frame());
        if s.state.seed != prev.seed {
            if !prev.dawn()
                || s.state.seed != prev.seed.wrapping_mul(1664525).wrapping_add(1013904223)
                || s.state.tick <= prev.tick
                || s.state.night_lamps != 0
            {
                return false;
            }
            self.crew.stream = Stream::default();
            self.guest_chart = None;
            self.focus_lamp = None;
            self.focus_port = false;
            self.highlight("次の宵　新しい海図へ");
        }
        let t = s.state.tick;
        self.meter.packet = data.len();
        let fresh = self.crew.stream.latest().is_none();
        if self.crew.stream.push(s.state) {
            if fresh {
                self.display.clone_from(self.crew.stream.latest().unwrap());
                self.last_seq = self.display.events.last().map_or(0, |ev| ev.seq);
                self.helm.dim = false;
                self.rig.reset();
            }
            self.sync_song(s.song, s.start, t, s.chorus);
            true
        } else {
            false
        }
    }
    pub fn visit(&mut self, seed: u32, berth: u32) {
        if self.crew.role != Role::Solo || self.home.is_some() {
            return;
        }
        self.park(Game::from_berth(seed, berth));
    }
    fn park(&mut self, other: Game) {
        self.leave_demo();
        self.home = Some(Anchorage {
            game: std::mem::replace(&mut self.live, other),
            start: self.voyage_start,
            hits: self.shot_hits,
            knot: self.knot,
            helm: self.helm,
            christened: self.christened,
            target: self.focus_lamp,
            port: self.focus_port,
            steering: self.self_steer,
        });
        self.voyage_start = 0;
        self.shot_hits = 0;
        self.knot = 0;
        self.cut();
    }
    pub fn link(&mut self, role: Role, seat: u8, mask: u8, seed: u32) {
        if self.crew.role != role {
            self.leave_demo();
            self.crowd = 0;
            self.intro = false;
            self.idle = 0.;
            if (role == Role::Guest || self.live.frame().seed != seed && role != Role::Solo)
                && self.home.is_none()
            {
                self.park(Game::new(seed));
            }
            self.self_steer = false;
            self.reset_by = 0.;
            self.seat_signal = 0;
            self.bell = None;
            if role == Role::Solo
                && let Some(a) = self.home.take()
            {
                self.live = a.game;
                self.cut();
                self.voyage_start = a.start;
                self.shot_hits = a.hits;
                self.knot = a.knot;
                self.focus_lamp = a.target;
                self.focus_port = a.port;
                self.self_steer = a.steering;
                self.helm.sail = a.helm.sail;
                self.helm.dim = a.helm.dim;
                self.christened = a.christened;
                self.toast("元の船へ戻りました");
            }
            self.guest_chart = None;
            self.crew = Crew {
                role,
                ..Default::default()
            };
            self.page = Page::Sail;
            self.keys.fill(false);
        }
        if role == Role::Guest && self.crew.mask != 0 && mask == 0 {
            self.crew.stream = Stream::default();
            self.live = Game::new(seed);
            self.silence(0.35);
            self.loose();
        }
        for slot in 0..3 {
            if (self.crew.mask ^ mask) & (2 << slot) != 0 {
                self.crew.helpers[slot] = Crewmate::default();
            }
        }
        self.crew.mask = mask & 15;
        self.crew.seat = seat.min(3);
    }
    fn tick(&mut self) {
        let mut helm = self.helm;
        if let Some(g) = self.demo.as_mut() {
            self.prior.clone_from(g.frame());
            if self.crowd > 0 {
                g.step(Helm::default());
            } else if self.stress && !self.self_steer {
                g.step(helm);
                self.muzzle = (self.muzzle - DT).max(0.);
            } else {
                g.step(autopilot_with_chart(g.frame(), g.chart()));
            }
            return;
        }
        let frame = self.live.frame();
        self.prior.clone_from(frame);
        if self.self_steer {
            helm = autopilot_with_chart(frame, self.live.chart());
            self.helm.sail = helm.sail;
        }
        for (i, helper) in self.crew.helpers.iter_mut().enumerate() {
            if self.crew.mask & (2 << i) == 0 {
                continue;
            }
            if let Some(cmd) = helper.helm(DT) {
                if i < 2 {
                    helm.fire[i] = cmd.fire[i];
                    helm.aim[i] = cmd.aim[i];
                    helm.elevation[i] = cmd.elevation[i];
                } else {
                    // The keeper can assist without vetoing the captain or pilot.
                    helm.dim |= cmd.dim;
                    helm.repair |= cmd.repair;
                    if !frame.dawn() {
                        helm.gather |= cmd.gather;
                    }
                    if helm.repair {
                        helm.sail = helm.sail.min(1);
                    }
                }
            }
        }
        let was = frame.seed;
        self.live
            .step_with_chorus(helm, self.songs.voyage_bonus > 0. || self.crew.singing);
        if self.live.frame().seed != was {
            self.focus_lamp = None;
            self.focus_port = false;
            self.request_save = true;
            self.helm.sail = 2;
            self.helm.dim = false;
            self.self_steer = false;
            self.highlight("次の宵　新しい海図へ");
            if self.prefs.automatic_songs {
                self.sing(0, 0., false);
            }
        }
        self.muzzle = (self.muzzle - DT).max(0.);
    }
    pub fn advance(&mut self, delta: f32, aspect: f32) {
        let delta = if delta.is_finite() {
            delta.clamp(0., 0.25)
        } else {
            0.
        };
        self.meter.push(delta);
        self.elapsed += delta;
        self.idle += delta;
        if self.keys.iter().any(|k| *k) {
            self.idle = 0.;
        }
        if self.idle >= 60.
            && !self.christened
            && self.page == Page::Sail
            && !self.self_steer
            && !self.demo()
            && self.crew.role == Role::Solo
            && !self.hidden
            && self.crowd == 0
        {
            self.enter_demo(false);
        }
        if self.demo() {
            self.tour(delta);
        }
        self.read_helm(delta);
        let paused = self.paused();
        if !paused && self.crew.role == Role::Guest {
            self.crew.stream.sample(delta, &mut self.display);
            self.crew.age = self.crew.stream.age;
            let n = (self.display.seed, self.display.tide);
            if self.guest_chart.as_ref().is_none_or(|(a, _)| *a != n) {
                self.guest_chart = Some((n, Chart::for_voyage(n.0, n.1)));
            }
        } else if !paused {
            self.acc = (self.acc + delta).min(0.25);
            while self.acc >= DT - 1e-7 {
                self.tick();
                self.acc = (self.acc - DT).max(0.);
            }
            let f = self.demo.as_ref().unwrap_or(&self.live).frame();
            self.display.clone_from(f);
            let u = self.acc / DT;
            if self.prior.tick + 1 == f.tick {
                // Keep the authoritative tick and new events, interpolate only visible transforms.
                wire::blend(&mut self.display, &self.prior, 1. - u);
            }
        }
        self.phase += delta;
        if self.phase > 0.08 {
            self.phase = 0.;
            let f = &self.display;
            let near = f
                .enemies
                .iter()
                .map(|v| v.pos().distance(f.ship.pos()))
                .fold(500., f32::min);
            let danger = ((290. - near) / 210.).clamp(0., 1.);
            self.sounds.push(Sound::Scene {
                speed: if paused {
                    0.
                } else {
                    (f.ship.speed / 10.).clamp(0., 1.)
                },
                storm: f.storm,
                danger,
                cargo: f.cargo,
            });
            let place = self.place();
            self.sounds.push(place);
        }
        self.fade_effects(delta);
        self.rig.motion = !self.prefs.reduced;
        let chart = self.guest_chart.as_ref().map_or_else(
            || self.demo.as_ref().unwrap_or(&self.live).chart(),
            |(_, g)| g,
        );
        self.camera = if self.crowd > 0 {
            self.rig
                .festival(chart, aspect, self.crowd, self.festival_time, delta)
        } else {
            self.rig.camera(&self.display, chart, aspect, delta, false)
        };
        self.effects();
        self.singing(delta);
    }
    /// Where the ship is, for the recorded shore, harbour and tavern of the optional pak.
    fn place(&self) -> Sound {
        let ship = self.display.ship.pos();
        let shore = self
            .map()
            .islands
            .iter()
            .map(|i| ship.distance(i.pos) - i.radius)
            .fold(f32::INFINITY, f32::min);
        let near = |distance: f32, close: f32, far: f32| {
            1. - ((distance - close) / (far - close)).clamp(0., 1.)
        };
        Sound::Place {
            coast: near(shore, 6., 48.),
            harbour: near(ship.distance(PORT), 30., 115.),
            night: if self.display.dawn() { 0. } else { 1. },
            tavern: if self.page == Page::Tavern { 1. } else { 0. },
        }
    }
    fn fade_effects(&mut self, delta: f32) {
        self.amp *= (-2.8 * delta).exp();
        self.reef +=
            ((2 - self.display.sail) as f32 * 0.39 - self.reef) * (1. - (-2.82 * delta).exp());
        let fade = |text: &mut Option<(String, f32)>| {
            if let Some((_, life)) = text {
                *life -= delta;
                if *life <= 0. {
                    *text = None;
                }
            }
        };
        fade(&mut self.notification);
        fade(&mut self.highlight);
        if self.callout.is_some_and(|(_, end)| end <= self.elapsed) {
            self.callout = None;
        }
        if self
            .bell
            .as_ref()
            .is_some_and(|call| self.elapsed - call.start > 6.)
        {
            self.bell = None;
        }
    }
    pub fn watchkeepers(&self) -> atelier::ship::crew::Act {
        let bell = self.bell.as_ref();
        atelier::ship::crew::Act {
            occupied: self.crew.mask | 1,
            song: self.songs.id,
            beat: self
                .songs
                .id
                .map_or(0., |id| songs::pulse(id as usize, self.songs.clock).0),
            chorus: self.songs.chorus,
            accent: (self.songs.excellent / 0.28).clamp(0., 1.),
            ensemble: if self.crew.singing {
                1.
            } else {
                (self.songs.voyage_bonus / 5.).clamp(0., 1.)
            },
            signal: bell
                .filter(|b| self.elapsed - b.start < 1.8)
                .map_or(0, |b| b.kind),
            horn: bell.map_or(0., |b| b.power(self.elapsed)),
            pan: bell.map_or(0., |b| b.pan),
        }
    }
    pub fn draw(&mut self, ctx: &Context, gpu: &mut Renderer, target: &wgpu::TextureView) {
        let (w, h) = gpu.resolution();
        let mut ink = std::mem::take(&mut self.ink);
        ink.begin(w, h, self.prefs.ui);
        if self.page == Page::Sail {
            ink.safe_bottom = ink.h * self.control_margin;
        }
        crate::hud::draw(self, &mut ink);
        let picture = Picture {
            frame: &self.display,
            chart: self.map(),
            camera: self.camera,
            neighbors: &self.crew.peers,
            crowd: self.crowd,
            stress: self.stress,
            hit: self.amp,
            reef: self.reef,
            photosensitive: self.prefs.reduced,
            act: self.watchkeepers(),
            signal_tag: self.bell.as_ref().map_or(0, |b| b.tag),
            signal_age: self.elapsed - self.wave_start,
            festival_time: self.festival_time,
        };
        self.meter.stats = gpu.render(ctx, target, &picture, ink.vertices());
        self.ink = ink;
    }
    pub fn inject_scene(&mut self, frame: &Frame, chart_camera: Camera) {
        let dt = (frame.time - self.display.time).max(0.);
        if dt > 0.25 {
            self.reef = (2 - frame.sail) as f32 * 0.39;
        }
        self.display.clone_from(frame);
        self.fade_effects(dt.min(0.25));
        let key = (frame.seed, frame.tide);
        if self.guest_chart.as_ref().is_none_or(|(old, _)| *old != key) {
            self.guest_chart = Some((key, Chart::for_voyage(key.0, key.1)));
        }
        self.helm.sail = frame.sail;
        self.helm.dim = frame.dimmed;
        self.camera = chart_camera;
        self.effects();
        self.sounds.clear();
    }
    pub fn target(&self) -> (Option<usize>, Vec2) {
        let f = &self.display;
        if self.focus_port || f.dawn() || f.cargo == chart::MAX_CARGO {
            return (None, PORT);
        }
        let k = self.focus_lamp.filter(|&i| !f.taken[i]).or_else(|| {
            if f.cargo > 0 {
                None
            } else {
                f.nearest_with_chart(self.map())
            }
        });
        (k, k.map_or(PORT, |idx| self.map().stations[idx]))
    }
}

#[cfg(test)]
mod trials;
