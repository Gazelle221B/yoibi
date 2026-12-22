//! Small, explicit boundary between browser services and the game's Rust world.
//! The animation callback never waits for the thread pool or the graphics device.
use crate::{
    deck::Deck,
    gpu::{self, Context},
    play::{Key, Page, Role},
    speakers::Sound,
    world::{self, Meshes, Other},
};
use glam::Vec2;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use wasm_bindgen::prelude::*;

use web_sys::HtmlCanvasElement as Canvas;

#[wasm_bindgen]
pub struct Shipyard {
    rx: Receiver<Meshes>,
    done: Option<Meshes>,
    workers: u32,
}
#[wasm_bindgen]
impl Shipyard {
    /// `extra` is the optional pak, when the page carries one.
    #[wasm_bindgen(constructor)]
    pub fn new(workers: u32, extra: Option<Vec<u8>>) -> Self {
        console_error_panic_hook::set_once();
        let (tx, rx) = channel();
        rayon::spawn(move || {
            let models = world::meshes_with(extra.as_deref());
            if !models.bought.is_empty() {
                web_sys::console::log_1(
                    &format!("Extra ships: {} models from yoibi.pak", models.bought.len()).into(),
                );
            }
            for reason in &models.refused {
                web_sys::console::warn_1(&format!("Extra ships: {reason}").into());
            }
            let _ = tx.send(models);
        });
        Self {
            rx,
            done: None,
            workers,
        }
    }
    pub fn ready(&mut self) -> Result<bool, JsError> {
        if self.done.is_none() {
            match self.rx.try_recv() {
                Ok(m) => self.done = Some(m),
                Err(TryRecvError::Empty) => return Ok(false),
                Err(TryRecvError::Disconnected) => {
                    return Err(JsError::new("Shipyard worker stopped"));
                }
            }
        }
        Ok(true)
    }
    pub async fn launch(mut self, canvas: Canvas, seed: u32) -> Result<Ocean, JsError> {
        let models = self
            .done
            .take()
            .ok_or_else(|| JsError::new("The shipyard is still working"))?;
        let instance = gpu::instance();
        let surface = instance.create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone()))?;
        let ctx = Context::request(&instance, Some(&surface))
            .await
            .map_err(|e| JsError::new(&e))?;
        let size = (canvas.width(), canvas.height());
        let deck = Deck::bind(ctx, surface, models, seed, size, true, self.workers)
            .map_err(|e| JsError::new(&e))?;
        Ok(Ocean {
            deck,
            canvas,
            instance,
        })
    }
}
#[wasm_bindgen]
pub struct Ocean {
    deck: Deck,
    canvas: Canvas,
    instance: wgpu::Instance,
}
#[wasm_bindgen]
impl Ocean {
    pub fn resize(&mut self, w: u32, h: u32) {
        self.deck.resize(w, h);
    }
    pub fn key(&mut self, code: &str, down: bool) -> bool {
        if let Some(k) = Key::parse(code) {
            self.deck.game.key(k, down);
            true
        } else {
            false
        }
    }
    pub fn loose(&mut self) {
        self.deck.game.loose();
    }
    pub fn scroll(&mut self, d: f32) {
        self.deck.game.scroll(d);
    }
    pub fn controls(&mut self, bottom: f32) {
        if bottom.is_finite() {
            self.deck.game.control_margin = bottom.clamp(0., 0.32);
        }
    }
    pub fn pointer(&mut self, x: f32, y: f32, press: bool) -> u8 {
        self.deck.game.pointer(x, y, press)
    }
    pub fn look(&mut self, dx: f32, dy: f32) {
        self.deck.game.look(dx, dy);
    }
    pub fn show(&mut self, msg: &str) {
        self.deck
            .game
            .toast(msg.chars().take(48).collect::<String>());
    }
    pub fn open_game(&mut self) {
        let v = &mut self.deck.game;
        v.page = Page::Sail;
        v.interact();
        v.loose();
    }
    pub fn paint(&mut self, id: u32, bytes: &[u8]) {
        self.deck.plate(id, bytes);
    }
    /// 1 save, 2 network menu, 4 return to port, 8 bank, 16 signal, 32 songbook,
    /// 64 motion allowed, 128 muted, 256 on-canvas menu. Only the UI requests are consumed here.
    pub fn frame(&mut self, dt: f32, dock_paused: bool) -> Result<u32, JsError> {
        // Keep the live renderer gauge running while a solo crew is at the dock.
        let simulation = if dock_paused && self.deck.game.crew.role == Role::Solo {
            self.deck.game.meter.push(dt);
            0.
        } else {
            dt
        };
        if !self.deck.frame(simulation).map_err(|e| JsError::new(&e))? {
            let s = self
                .instance
                .create_surface(wgpu::SurfaceTarget::Canvas(self.canvas.clone()))?;
            self.deck.replace_surface(s);
        }
        Ok(self.take_flags())
    }
    /// Advance the authority and the audio clock while the canvas is hidden.
    pub fn underway(&mut self, dt: f32) -> u32 {
        if self.deck.game.crew.role == Role::Solo {
            return 0;
        }
        self.deck.advance(dt);
        self.take_flags()
    }
    fn take_flags(&mut self) -> u32 {
        let v = &mut self.deck.game;
        let flags = v.request_save as u32
            | ((v.to_bridge as u32) << 1)
            | ((v.exit as u32) << 2)
            | (((!v.docked.is_empty()) as u32) << 3)
            | (((v.seat_signal > 0) as u32) << 4)
            | (((v.page == Page::Tavern) as u32) << 5)
            | (((!v.prefs.reduced) as u32) << 6)
            | ((v.muted as u32) << 7)
            | (((v.page != Page::Sail) as u32) << 8)
            | (((v.page == Page::Tavern && v.book_maker() == "ACE Music") as u32) << 9);
        v.to_bridge = false;
        v.exit = false;
        flags
    }
    pub fn save(&mut self) -> Vec<u8> {
        self.deck.game.checkpoint().unwrap_or_default()
    }
    pub fn resume(&mut self, bytes: &[u8]) -> bool {
        self.deck.game.load_game(bytes)
    }
    pub fn position(&self) -> Vec<f64> {
        let v = &self.deck.game;
        let f = v.voyage_state();
        vec![
            f.ship.x as f64,
            f.ship.z as f64,
            f.ship.yaw as f64,
            f.ship.speed as f64,
            f.cargo as f64,
            f.ship.hp as f64,
            f.dimmed as u8 as f64,
            f.total_score as f64,
            f.voyages as f64,
            f.tick as f64,
            f.seed as f64,
            v.songs.id.map_or(-1., |s| s as f64),
            v.songs.clock as f64,
            f.losses as f64,
            f.kills as f64,
            v.collected as f64,
            f.night_lamps as f64,
            f.night_score as f64,
            f.storm as f64,
            f.squall_ticks as f64,
            f.tide as f64,
            chart::storm_center(f.storm_time()).x as f64,
            chart::storm_center(f.storm_time()).y as f64,
            v.map().stations[0].x as f64,
            v.map().stations[0].y as f64,
            v.crew.singing as u8 as f64,
            f.dawn_tick as f64,
            f.next_dusk_ticks as f64,
        ]
    }
    pub fn readout(&self) -> Vec<f64> {
        let v = &self.deck.game;
        let m = &v.meter;
        let st = &m.stats;
        vec![
            m.fps as f64,
            m.frame_ms as f64,
            m.high_ms as f64,
            st.draws as f64,
            st.triangles as f64,
            st.particles as f64,
            st.simulated as f64,
            st.visible as f64,
            st.threads as f64,
            m.packet as f64,
            m.workers as f64,
            m.audio as u8 as f64,
            v.crew.age as f64,
            v.crew.peers.len() as f64,
            v.crew.links as f64,
            v.crew.bonus as f64,
            v.crew.seat as f64,
            v.crew.mask as f64,
            v.songs.chorus as f64,
            v.songs.marks as f64,
            st.lights as f64,
            st.job_ms as f64,
            v.festival_time as f64,
        ]
    }
    pub fn page(&self) -> String {
        format!("{:?}", self.deck.game.page)
    }
    pub fn audio(&self) -> String {
        self.deck.audio.status()
    }
    pub fn adapter(&self) -> String {
        self.deck.game.meter.renderer.clone()
    }
    pub fn dock(&mut self) -> Vec<f64> {
        let docks = &mut self.deck.game.docked;
        if docks.is_empty() {
            return vec![];
        }
        let d = docks.remove(0);
        vec![
            d.tick as f64,
            d.seed as f64,
            d.cargo as f64,
            d.points as f64,
            d.voyage as f64,
            d.night_lamps as f64,
            d.night_score as f64,
        ]
    }
    pub fn ship_tag(&mut self, tag: u32) {
        self.deck.game.crew.tag = tag;
    }
    pub fn align_sea(&mut self, tide: u32, phase: f32) {
        let v = &mut self.deck.game;
        if v.crew.role == Role::Captain {
            v.live.align_sea(tide, phase);
        }
    }
    pub fn fleet_chorus(&mut self, active: bool) {
        let v = &mut self.deck.game;
        if active && !v.crew.singing {
            v.sounds.push(Sound::Cue(sound::Cue::Bell, 0., 0.55));
        }
        v.crew.singing = active;
    }
    pub fn visit(&mut self, seed: u32, berth: u32) {
        self.deck.game.visit(seed, berth);
    }
    pub fn link(&mut self, role: u8, seat: u8, mask: u8, seed: u32) {
        self.deck.game.link(
            match role {
                1 => Role::Captain,
                2 => Role::Guest,
                _ => Role::Solo,
            },
            seat,
            mask,
            seed,
        );
    }
    pub fn snapshot(&mut self) -> Vec<u8> {
        self.deck.game.snapshot()
    }
    pub fn orders(&mut self) -> Vec<u8> {
        self.deck.game.orders()
    }
    pub fn receive(&mut self, bytes: &[u8]) -> bool {
        self.deck.game.receive(bytes)
    }
    pub fn command(&mut self, seat: u8, bytes: &[u8]) -> bool {
        self.deck.game.command(seat, bytes)
    }
    pub fn signal(&mut self) -> u8 {
        std::mem::take(&mut self.deck.game.seat_signal)
    }
    pub fn horn(&mut self, tag: u32, kind: u8, pan: f32, gain: f32) {
        self.deck.game.hear(tag, kind, pan, gain);
    }
    pub fn distant(&mut self, id: u8, at: f32, pan: f32, gain: f32) {
        let song = (id as usize) < crate::songs::LENGTH.len();
        if song && at.is_finite() && pan.is_finite() && gain.is_finite() {
            self.deck.game.sounds.push(Sound::Distant(
                id,
                at.clamp(0., 60.),
                pan.clamp(-1., 1.),
                gain.clamp(0., 0.55),
            ));
        }
    }
    pub fn traffic(&mut self, bytes: u32, links: u32, bonus: u32) {
        let c = &mut self.deck.game.crew;
        c.traffic = bytes;
        c.links = links;
        c.bonus = bonus;
    }
    /// Collision proxies travel once per chart. Moving ships use the fleet connection.
    pub fn shoals(&self) -> Vec<f32> {
        self.deck
            .game
            .map()
            .islands
            .iter()
            .flat_map(|i| [i.pos.x, i.pos.y, i.radius])
            .collect()
    }
    pub fn escorted(&mut self, active: bool) {
        self.deck.game.crew.escorted = active;
    }
    pub fn neighbors(&mut self, data: &[f64]) {
        let c = &mut self.deck.game.crew;
        c.peers.clear();
        for q in data.chunks_exact(9).take(12) {
            if !q.iter().all(|p| p.is_finite()) || q[0].abs() > 1600. || q[1].abs() > 1600. {
                continue;
            }
            c.peers.push(Other {
                pos: Vec2::new(q[0] as f32, q[1] as f32),
                yaw: q[2] as f32,
                speed: q[3].clamp(-10., 35.) as f32,
                cargo: q[4].clamp(0., 4.) as u8,
                hp: q[5].clamp(0., 100.) as f32,
                lit: q[6] as f32,
                linked: q[7] != 0.,
                tag: q[8] as u32,
            });
        }
    }
}
