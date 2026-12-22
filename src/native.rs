//! The native pilot's chair. Saves live beside the portable build and the
//! last good journal stays intact if writing a new one fails.
use crate::capture::block;
use std::{
    fs,
    path::PathBuf,
    sync::{
        Arc,
        mpsc::{self, Receiver},
    },
    thread,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::{DeviceEvent, DeviceId, ElementState, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{Fullscreen, Window, WindowId},
};
use yoibi::{
    deck::Deck,
    gpu::{self, Context},
    play::{Key, Page, Voyage},
    world,
};

struct Options {
    size: PhysicalSize<u32>,
    seed: u32,
    fullscreen: bool,
    vsync: bool,
    smoke: Option<u64>,
    resume: bool,
    save: Option<PathBuf>,
    pilot: bool,
    quiet: bool,
    meter: bool,
}
fn options(argv: &[String]) -> Options {
    let has = |k: &str| argv.iter().any(|a| a == k);
    let arg = |k: &str| argv.windows(2).find(|a| a[0] == k).map(|a| a[1].as_str());
    let num = |k: &str, n: u32| arg(k).and_then(|s| s.parse().ok()).unwrap_or(n);
    let smoke = has("--smoke").then(|| num("--smoke", 240).clamp(10, 7200) as u64);
    let folder = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_owned()))
        .unwrap_or_default();
    let save = if has("--no-save") {
        None
    } else if let Some(p) = arg("--save") {
        Some(PathBuf::from(p))
    } else if smoke.is_none() && !has("--seed") && !has("--fresh") {
        Some(folder.join("voyage.save"))
    } else {
        None
    };
    Options {
        size: PhysicalSize::new(
            num("--width", 1600).clamp(640, 7680),
            num("--height", 900).clamp(360, 4320),
        ),
        seed: num("--seed", 2026),
        fullscreen: has("--fullscreen"),
        vsync: !has("--uncapped"),
        smoke,
        resume: !has("--fresh") && !has("--seed"),
        save,
        pilot: has("--pilot"),
        quiet: has("--mute") || smoke.is_some(),
        meter: has("--stats"),
    }
}
struct Playing {
    window: Arc<Window>,
    device: wgpu::Instance,
    deck: Deck,
    art: Receiver<(u32, Vec<u8>)>,
    focused: bool,
    occluded: bool,
    stamp: Instant,
    count: u64,
    last_present: Option<Instant>,
    cadence: Vec<f64>,
    paused_by_window: bool,
    cursor: Option<[f32; 2]>,
    menu_cursor: bool,
}
fn prior(path: &std::path::Path) -> std::io::Result<Option<Vec<u8>>> {
    use std::io::{Error, ErrorKind, Read};
    match fs::File::open(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
        Ok(file) => {
            let mut bytes = Vec::new();
            file.take(10000).read_to_end(&mut bytes)?;
            if Voyage::valid_checkpoint(&bytes) {
                Ok(Some(bytes))
            } else {
                Err(Error::new(ErrorKind::InvalidData, "Invalid voyage file"))
            }
        }
    }
}
fn replace_file(path: &std::path::Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut name = path.as_os_str().to_owned();
    name.push(format!(".{}.tmp", std::process::id()));
    let tmp = PathBuf::from(name);
    let mut file = fs::File::create_new(&tmp)?;
    let result = (|| {
        file.write_all(data)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
fn journal(path: &std::path::Path, data: &[u8]) -> std::io::Result<()> {
    let previous = path.with_extension("previous.save");
    match prior(path) {
        Ok(Some(bytes)) => replace_file(&previous, &bytes)?,
        Ok(None) => {}
        // A game resumed from the backup must never replace that backup with
        // the unreadable primary. Preserve both if neither is recoverable.
        Err(e) if e.kind() == std::io::ErrorKind::InvalidData && prior(&previous)?.is_some() => {}
        Err(e) => return Err(e),
    }
    replace_file(path, data)
}
impl Playing {
    fn create(el: &ActiveEventLoop, opt: &Options) -> Result<Self, String> {
        let smoke = opt.smoke.is_some();
        let mut attrs = Window::default_attributes()
            .with_title("宵火航路  •  YOIBI")
            .with_visible(false)
            .with_inner_size(opt.size)
            .with_min_inner_size(PhysicalSize::new(640, 360));
        if opt.fullscreen && !smoke {
            attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(None)));
        }
        let window = Arc::new(el.create_window(attrs).map_err(|e| e.to_string())?);
        let size = window.inner_size();
        let models = thread::spawn(world::meshes_with_pak);
        let device = gpu::instance();
        let surface = device
            .create_surface(window.clone())
            .map_err(|e| e.to_string())?;
        let ctx = block(Context::request(&device, Some(&surface)))?;
        let baked = models.join().map_err(|_| "shipyard failed")?;
        let mut deck = Deck::bind(
            ctx,
            surface,
            baked,
            opt.seed,
            (size.width, size.height),
            opt.vsync,
            rayon::current_num_threads() as u32,
        )?;
        println!(
            "{}  {} x {}",
            deck.game.meter.renderer, size.width, size.height
        );
        if opt.resume
            && let Some(path) = &opt.save
        {
            for p in [path.to_path_buf(), path.with_extension("previous.save")] {
                if let Ok(Some(bytes)) = prior(&p)
                    && deck.game.load_game(&bytes)
                {
                    println!("Resumed at tick {}", deck.game.display.tick);
                    break;
                }
            }
        }
        if opt.quiet {
            deck.game.muted = true;
            deck.game.volume();
        }
        deck.game.show_perf = opt.meter;
        deck.game.self_steer = opt.pilot;
        if !smoke {
            window.set_visible(true);
            window.set_cursor_visible(false);
        }
        let (tx, art) = mpsc::channel();
        thread::spawn(move || {
            let home = std::env::current_exe()
                .ok()
                .and_then(|d| d.parent().map(|p| p.to_owned()))
                .unwrap_or_default();
            for (i, name) in ["inn", "stamp", "flight"].iter().enumerate() {
                let path = format!("assets/plates/{name}.png");
                if let Ok(data) = fs::read(home.join(&path)).or_else(|_| fs::read(&path))
                    && let Some(rgba) = yoibi::assets::painting(&data)
                    && tx.send((i as u32, rgba)).is_err()
                {
                    return;
                }
            }
        });
        Ok(Self {
            window,
            device,
            deck,
            art,
            focused: true,
            occluded: false,
            stamp: Instant::now(),
            count: 0,
            last_present: None,
            cadence: Vec::with_capacity(opt.smoke.unwrap_or(0) as usize),
            paused_by_window: false,
            cursor: None,
            menu_cursor: false,
        })
    }
    fn save(&mut self, opt: &Options) {
        if let Some(path) = &opt.save
            && let Some(data) = self.deck.game.save_game()
            && let Err(e) = journal(path, &data)
        {
            self.deck
                .game
                .toast(if e.kind() == std::io::ErrorKind::InvalidData {
                    "以前の記録を読めないため上書きを停止"
                } else {
                    "保存できません　空き容量と保存先を確認"
                });
            eprintln!("Save failed: {e}");
        }
        self.deck.game.request_save = false;
        self.deck.game.docked.clear();
    }
    fn draw(&mut self, opt: &Options) -> Result<bool, String> {
        let now = Instant::now();
        let mut dt = now.duration_since(self.stamp).as_secs_f32();
        self.stamp = now;
        while let Ok((id, art)) = self.art.try_recv() {
            if id == 0 {
                self.deck.plate(3, &art);
            }
            self.deck.plate(id, &art);
        }
        if opt.smoke.is_some() {
            dt = 1. / 60.;
            let v = &mut self.deck.game;
            if let Some(key) = match self.count {
                2 | 10 => Some(Key::KeyM),
                11 | 85 => Some(Key::KeyT),
                13 => Some(Key::F10),
                15 => Some(Key::Digit1),
                18 | 52 => Some(Key::ArrowUp),
                21 | 54 => Some(Key::Enter),
                46 => Some(Key::Space),
                87 => Some(Key::KeyG),
                103 => Some(Key::KeyV),
                120 => Some(Key::KeyH),
                150 | 165 => Some(Key::F1),
                180 => Some(Key::F3),
                200 => Some(Key::KeyK),
                _ => None,
            } {
                v.key(key, true);
                v.key(key, false);
            }
            if self.count == 130 {
                self.deck.resize(960, 540);
            }
            if self.count == 145 {
                let s = self.window.inner_size();
                self.deck.resize(s.width, s.height);
            }
        }
        let menu = self.deck.game.page != Page::Sail;
        if self.menu_cursor != menu && opt.smoke.is_none() {
            self.window.set_cursor_visible(menu);
            self.window.set_cursor(winit::window::CursorIcon::Default);
            self.menu_cursor = menu;
        }
        let before = self.deck.presented;
        if !self.deck.frame(dt)? {
            self.deck.replace_surface(
                self.device
                    .create_surface(self.window.clone())
                    .map_err(|e| e.to_string())?,
            );
        }
        self.count += 1;
        if opt.smoke.is_some() && self.count >= 240 && before != self.deck.presented {
            let end = Instant::now();
            if let Some(previous) = self.last_present.replace(end) {
                self.cadence.push((end - previous).as_secs_f64() * 1000.);
            }
        }
        if self.deck.game.request_save {
            self.save(opt);
        }
        if self.deck.game.exit || opt.smoke.is_some_and(|n| self.count >= n) {
            self.save(opt);
            println!(
                "Presented {} frames, skipped {}, tick {}, pictures {}, audio {}, {}",
                self.deck.presented,
                self.count - self.deck.presented,
                self.deck.game.display.tick,
                self.deck.game.cover,
                self.deck.audio.ready(),
                self.deck.audio.status()
            );
            if opt.smoke.is_some() && self.deck.presented == 0 {
                return Err("No frame presented in smoke run".into());
            }
            if !self.cadence.is_empty() {
                let n = self.cadence.len();
                let mean = self.cadence.iter().sum::<f64>() / n as f64;
                self.cadence.sort_unstable_by(f64::total_cmp);
                let percentile = |pct: usize| self.cadence[(n * pct).div_ceil(100) - 1];
                let (w, h) = self.deck.gpu.resolution();
                println!(
                    "present mode=hidden surface={w}x{h} vsync={} samples={n} mean_ms={mean:.3} hz={:.2} p50_ms={:.3} p95_ms={:.3} p99_ms={:.3} max_ms={:.3}",
                    opt.vsync,
                    1000. / mean,
                    percentile(50),
                    percentile(95),
                    percentile(99),
                    percentile(100)
                );
            }
            if opt.smoke.is_some() && self.deck.game.display.tick == 0 {
                return Err("No ticks in smoke run".into());
            }
            return Ok(true);
        }
        Ok(false)
    }
    fn event(
        &mut self,
        el: &ActiveEventLoop,
        event: WindowEvent,
        opt: &Options,
    ) -> Result<(), String> {
        let smoke = opt.smoke.is_some();
        let game = &mut self.deck.game;
        match event {
            WindowEvent::CloseRequested => {
                self.save(opt);
                el.exit();
            }
            WindowEvent::Resized(size) => {
                self.deck.resize(size.width, size.height);
                self.stamp = Instant::now();
            }
            WindowEvent::Focused(f) if !smoke => {
                self.focused = f;
                self.stamp = Instant::now();
                if !f {
                    game.loose();
                    if game.page == Page::Sail {
                        game.page = Page::Pause;
                        self.paused_by_window = true;
                    }
                } else if self.paused_by_window {
                    self.paused_by_window = false;
                    game.page = Page::Sail;
                }
            }
            WindowEvent::Occluded(hide) if !smoke => {
                self.occluded = hide;
                self.stamp = Instant::now();
            }
            WindowEvent::KeyboardInput { event, .. } if !event.repeat && !smoke => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    if code == KeyCode::F11 && event.state.is_pressed() {
                        self.window
                            .set_fullscreen(if self.window.fullscreen().is_none() {
                                Some(Fullscreen::Borderless(None))
                            } else {
                                None
                            });
                    } else if let Some(key) = Key::parse(&format!("{code:?}")) {
                        game.key(key, event.state.is_pressed());
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } if !smoke => {
                let s = self.window.inner_size();
                let (x, y) = (
                    position.x as f32 / s.width.max(1) as f32,
                    position.y as f32 / s.height.max(1) as f32,
                );
                self.cursor = Some([x, y]);
                if game.page != Page::Sail {
                    let mode = game.pointer(x, y, false);
                    self.window.set_cursor(if mode == 3 {
                        winit::window::CursorIcon::Pointer
                    } else {
                        winit::window::CursorIcon::Default
                    });
                }
            }
            WindowEvent::CursorLeft { .. } => {
                self.cursor = None;
                game.pointer(-1., -1., false);
            }
            WindowEvent::MouseInput { state, button, .. } if !smoke => {
                if game.page != Page::Sail && state.is_pressed() {
                    if button == MouseButton::Left
                        && let Some([x, y]) = self.cursor
                    {
                        game.pointer(x, y, true);
                    }
                    return Ok(());
                }
                let key = match button {
                    MouseButton::Left => Key::Mouse0,
                    MouseButton::Right => Key::Mouse2,
                    MouseButton::Middle => Key::Mouse1,
                    _ => return Ok(()),
                };
                game.key(key, state == ElementState::Pressed);
            }
            WindowEvent::MouseWheel { delta, .. } if !smoke => game.scroll(match delta {
                MouseScrollDelta::LineDelta(_, y) => -y,
                MouseScrollDelta::PixelDelta(p) => -p.y as f32 / 60.,
            }),
            WindowEvent::RedrawRequested if !smoke && !self.occluded && self.draw(opt)? => {
                el.exit()
            }
            _ => (),
        }
        Ok(())
    }
}
struct App {
    opt: Options,
    playing: Option<Playing>,
    error: Option<String>,
}
impl App {
    fn fail(&mut self, el: &ActiveEventLoop, e: String) {
        self.error = Some(e);
        el.exit();
    }
}
impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.playing.is_none() {
            match Playing::create(el, &self.opt) {
                Ok(p) => self.playing = Some(p),
                Err(e) => self.fail(el, e),
            }
        }
    }
    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if let Some(p) = &mut self.playing
            && let Err(e) = p.event(el, event, &self.opt)
        {
            self.fail(el, e);
        }
    }
    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        if let Some(p) = &mut self.playing
            && p.focused
            && self.opt.smoke.is_none()
            && let DeviceEvent::MouseMotion { delta: (x, y) } = event
        {
            p.deck.game.look(x as f32, y as f32);
        }
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if el.exiting() {
            return;
        }
        if let Some(p) = &mut self.playing {
            if self.opt.smoke.is_some() {
                match p.draw(&self.opt) {
                    Ok(true) => el.exit(),
                    Err(e) => self.fail(el, e),
                    _ => (),
                }
            } else if !p.occluded {
                if !p.focused {
                    el.set_control_flow(ControlFlow::WaitUntil(
                        Instant::now() + Duration::from_millis(95),
                    ));
                } else {
                    el.set_control_flow(ControlFlow::Poll);
                }
                p.window.request_redraw();
            } else {
                el.set_control_flow(ControlFlow::Wait);
            }
        }
    }
}
pub fn run(argv: &[String]) -> Result<(), String> {
    let events = EventLoop::new().map_err(|e| e.to_string())?;
    events.set_control_flow(ControlFlow::Poll);
    let mut app = App {
        opt: options(argv),
        playing: None,
        error: None,
    };
    events.run_app(&mut app).map_err(|e| e.to_string())?;
    if let Some(e) = app.error {
        return Err(e);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_flags_leave_the_default_slot_alone() {
        for flag in ["--fresh", "--seed", "--smoke"] {
            let args = vec![flag.to_string(), "17".into()];
            assert!(options(&args).save.is_none());
        }
        let args = ["--fresh", "--save", "session.save"].map(String::from);
        assert_eq!(options(&args).save, Some("session.save".into()));
    }

    #[test]
    fn never_rotate_a_broken_primary_over_the_last_readable_save() {
        let root = std::env::temp_dir().join(format!(
            "yoibi-resume-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let path = root.join("voyage.save");
        let old = path.with_extension("previous.save");
        let a = Voyage::new(12).save_game().unwrap();
        let b = Voyage::new(13).save_game().unwrap();
        journal(&path, &a).unwrap();
        journal(&path, &b).unwrap();
        assert_eq!(fs::read(&old).unwrap(), a);
        fs::write(&path, b"broken").unwrap();
        journal(&path, &b).unwrap();
        assert_eq!(fs::read(&old).unwrap(), a);
        assert_eq!(fs::read(&path).unwrap(), b);
        fs::write(&path, b"broken").unwrap();
        fs::write(&old, b"unknown").unwrap();
        assert_eq!(
            journal(&path, &b).unwrap_err().kind(),
            std::io::ErrorKind::InvalidData
        );
        assert_eq!(fs::read(&path).unwrap(), b"broken");
        assert_eq!(fs::read(&old).unwrap(), b"unknown");
        fs::remove_file(path).unwrap();
        fs::remove_file(old).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
