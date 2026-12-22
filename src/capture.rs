//! Deterministic GPU captures and presentation-free regression benchmarks.
mod film;
use std::{
    future::Future,
    sync::Arc,
    task::{Context as Task, Poll, Wake, Waker},
    thread,
    time::Instant,
};
use yoibi::{
    gpu::{self, Context, Renderer},
    view::{Lens, Rig},
    world::{self, Picture},
};
struct Parker(thread::Thread);
impl Wake for Parker {
    fn wake(self: Arc<Self>) {
        self.0.unpark()
    }
}
pub fn block<T>(f: impl Future<Output = T>) -> T {
    let waker = Waker::from(Arc::new(Parker(thread::current())));
    let mut task = Task::from_waker(&waker);
    let mut f = std::pin::pin!(f);
    loop {
        match f.as_mut().poll(&mut task) {
            Poll::Ready(out) => return out,
            Poll::Pending => thread::park(),
        }
    }
}
fn sync(ctx: &Context) -> Result<(), String> {
    ctx.device
        .poll(wgpu::PollType::wait_indefinitely())
        .map(|_| ())
        .map_err(|e| e.to_string())
}
fn save(ctx: &Context, target: &wgpu::Texture, path: &str) -> Result<(), String> {
    let w = target.width();
    let h = target.height();
    let row = (w * 4).div_ceil(256) * 256;
    let buffer = ctx.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("camera film"),
        size: (row * h) as u64,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = ctx.device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(h),
            },
        },
        target.size(),
    );
    ctx.queue.submit([encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    buffer.slice(..).map_async(wgpu::MapMode::Read, move |v| {
        let _ = tx.send(v);
    });
    sync(ctx)?;
    rx.recv()
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    let pixels = buffer.slice(..).get_mapped_range();
    let mut rgb = Vec::with_capacity((w * h * 3) as usize);
    for line in pixels.chunks_exact(row as usize) {
        for p in line[..w as usize * 4].as_chunks::<4>().0 {
            rgb.extend_from_slice(&p[..3]);
        }
    }
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(&rgb).map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())?;
    println!("saved {path}");
    Ok(())
}
pub fn run(args: &[String]) -> Result<(), String> {
    let option = |k: &str| args.windows(2).find(|v| v[0] == k).map(|v| v[1].as_str());
    let flag = |k: &str| args.iter().any(|v| v == k);
    let number = |k: &str, d: u32| option(k).and_then(|s| s.parse().ok()).unwrap_or(d);
    let w = number("--width", 1920).clamp(160, 7680);
    let h = number("--height", 1080).clamp(90, 4320);
    let frames = number("--frames", if flag("--benchmark") { 600 } else { 1 }).clamp(1, 120000);
    let width = w as f32 / h as f32;
    let fps = number("--fps", 60).clamp(1, 60);
    let film_path = option("--film");
    let recording = film_path.is_some();
    let quality = number("--crf", 18).clamp(8, 32);
    let seed = number("--seed", 2026);
    let now = Instant::now();
    let models = thread::spawn(if flag("--procedural") {
        world::meshes
    } else {
        world::meshes_with_pak
    });
    let instance = gpu::instance();
    let ctx = block(Context::request(&instance, None))?;
    let info = ctx.adapter.get_info();
    println!("{} {:?} {}x{}", info.name, info.backend, w, h);
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let texture = gpu::target(
        &ctx.device,
        "surface",
        w,
        h,
        format,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
    );
    let view = texture.create_view(&Default::default());
    let m = models.join().map_err(|_| "mesh bakery")?;
    println!(
        "{} triangles / {} verts, ready {:.2}s",
        m.indices.len() / 3,
        m.verts.len(),
        now.elapsed().as_secs_f32()
    );
    let (deck, gunner) = (m.fit.crew, m.fit.gunner);
    let mut renderer = Renderer::new(&ctx, format, w, h, m);
    println!("GPU ready {:.2}s", now.elapsed().as_secs_f32());
    for scene in option("--scene").unwrap_or("start").split(',') {
        let mut film = film_path
            .map(|path| film::Film::new(&ctx, &path.replace("{scene}", scene), w, h, fps, quality))
            .transpose()?;
        let mut game = tide::Game::new(seed);
        let stress = matches!(scene, "storm" | "broadside" | "battle" | "prize");
        if stress {
            game.set_stress();
        }
        let mut rig = Rig {
            still: true,
            deck,
            gunner,
            ..Default::default()
        };
        let mut crowd = (number("--fleet", 0) as usize).min(world::MAX_SHIPS);
        let mut ticks = match scene {
            "book" => {
                rig.lens = Lens::Orbit;
                rig.free = 0.86;
                rig.zoom = 1.58;
                rig.tilt = -0.045;
                9
            }
            "orbit" => {
                rig.lens = Lens::Orbit;
                rig.free = 1.04;
                100
            }
            "port" => {
                rig.lens = Lens::Port;
                101
            }
            "helm" => {
                rig.lens = Lens::Helm;
                320
            }
            "bow" => {
                rig.lens = Lens::Deck;
                340
            }
            "lookout" => {
                rig.lens = Lens::Lens;
                1080
            }
            "aerial" => {
                rig.lens = Lens::Survey;
                550
            }
            "fleet" => {
                if crowd == 0 {
                    crowd = 100_000;
                }
                60
            }
            "broadside" => {
                rig.lens = Lens::Broadside(0);
                130
            }
            "storm" => 85,
            "battle" => 232,
            "prize" => {
                rig.lens = Lens::Broadside(1);
                726
            }
            "way" => 654,
            "lamp" => 1790,
            "home" => 4450,
            _ => 0,
        };
        if let Some(a) = option("--orbit") {
            rig.lens = Lens::Orbit;
            rig.free = a.parse().unwrap_or(0.);
        }
        if let Some(a) = option("--tilt") {
            rig.tilt = a.parse().unwrap_or(0.);
        }
        if let Some(a) = option("--zoom") {
            rig.zoom = a.parse().unwrap_or(1.);
        }
        ticks = number("--tick", ticks);
        let log_events = flag("--log-events");
        // Other players' ships sailing in two columns beside the flagship, for pictures of friends.
        let friends = number("--friends", 0).min(16);
        let pilot = |game: &mut tide::Game| {
            if scene == "prize" {
                // Replay the same helm and starboard guns as the playable drill.
                let tick = game.frame().tick;
                game.step(chart::Helm {
                    rudder: if tick < 105 { 1. } else { 0. },
                    sail: 2,
                    elevation: [0.16; 2],
                    fire: [false, tick >= 270],
                    ..Default::default()
                });
            } else {
                game.step(tide::autopilot_with_chart(game.frame(), game.chart()))
            }
            if log_events {
                let frame = game.frame();
                for e in frame.events.iter().filter(|e| e.time == frame.time) {
                    println!(
                        "tick={} time={:.3} event={:?} value={}",
                        frame.tick, frame.time, e.kind, e.value
                    );
                }
            }
        };
        for _ in 0..ticks {
            pilot(&mut game);
        }
        if let Some(stage) = option("--watch") {
            let mut state = game.frame().clone();
            let level = stage.parse::<u8>().unwrap_or(1).clamp(1, 6);
            state.night_lamps = (level - 1) * 4;
            if level == 6 {
                state.dawn_tick = state.tick.saturating_sub(number("--dawn-age", 1200) as u64);
            }
            game = tide::Game::restore(&state);
        }
        let mut game_ui = yoibi::play::Voyage::new(seed);
        game_ui.meter.renderer = format!("{}  /  {:?}", info.name, info.backend);
        game_ui.meter.workers = rayon::current_num_threads() as u32;
        game_ui.rig.deck = deck;
        game_ui.rig.gunner = gunner;
        game_ui.show_perf = flag("--stats");
        let intro = if scene == "title" { 0.6 } else { 8. };
        game_ui.elapsed = intro;
        game_ui.stress = stress;
        game_ui.crowd = crowd;
        // Capture includes GPU readback and encoder stalls. Keep the local
        // ship count visible without advertising encode time as live FPS.
        game_ui.hidden = crowd > 0 && recording && !game_ui.show_perf;
        if flag("--hud") {
            for (i, name) in ["inn", "stamp", "flight", "stamp"].iter().enumerate() {
                if let Ok(bytes) = std::fs::read(format!("assets/plates/{name}.png")) {
                    let (_, _, data) = yoibi::assets::unpack(&bytes);
                    renderer.plate(&ctx.queue, i as u32, &data);
                    game_ui.cover = true;
                }
            }
            game_ui.page = match scene {
                "chart" => yoibi::play::Page::Chart,
                "tavern" => yoibi::play::Page::Tavern,
                "guide" => yoibi::play::Page::Pilot,
                "menu" => yoibi::play::Page::Pause,
                "record" => yoibi::play::Page::Records,
                "options" => yoibi::play::Page::Options,
                _ => yoibi::play::Page::Sail,
            };
        }
        let song = number("--song", if scene == "tavern" { 3 } else { 0 });
        if (1..=yoibi::songs::LIST.len() as u32).contains(&song) {
            let track = (song - 1) as u8;
            game_ui.collected = yoibi::songs::LIST[track as usize].unlock;
            game_ui.selected = track;
            game_ui.songs.id = Some(track);
        }
        let cue = option("--song-seconds")
            .and_then(|v| v.parse::<f32>().ok())
            .filter(|s| s.is_finite() && *s >= 0.)
            .unwrap_or(if scene == "tavern" { 12. } else { 0. });
        let mut times = Vec::new();
        let mut stats = world::Stats::default();
        let warmup = number(
            "--warmup",
            if recording {
                0
            } else if frames > 2 {
                30
            } else {
                0
            },
        )
        .max(if crowd > 0 { 10 } else { 0 });
        let opening = option("--festival-age")
            .and_then(|s| s.parse::<f32>().ok())
            .unwrap_or(4.0);
        let shot = number("--shot", 1).clamp(1, 4);
        let ripple = option("--ripple")
            .and_then(|s| s.parse::<f32>().ok())
            .unwrap_or(999.);
        let arc = option("--arc")
            .and_then(|s| s.parse::<f32>().ok())
            .unwrap_or(if scene == "book" { -1.07 } else { 0. });
        let start_angle = rig.free;
        let initial = rig.zoom;
        let zoom_to = option("--zoom-to")
            .and_then(|s| s.parse::<f32>().ok())
            .unwrap_or(if scene == "book" { 1.05 } else { initial });
        let mut begin = Instant::now();
        for i in 0..frames + warmup {
            if i == warmup {
                sync(&ctx)?;
                if crowd > 0 && stats.lights as usize != crowd {
                    return Err("fleet is still building, increase --warmup".into());
                }
                begin = Instant::now();
            }
            let at = Instant::now();
            let k = i.saturating_sub(warmup);
            if k > 0 {
                for _ in (k - 1) * 60 / fps..k * 60 / fps {
                    pilot(&mut game);
                }
            }
            let phase = k as f32 / frames.saturating_sub(1).max(1) as f32;
            let ease = phase * phase * (3. - 2. * phase);
            rig.free = start_angle + arc * ease;
            rig.zoom = initial + (zoom_to - initial) * ease;
            let f = game.frame();
            let chart = game.chart();
            let sec = k as f32 / fps as f32;
            game_ui.elapsed = intro + sec;
            if let Some(id) = game_ui.songs.id {
                game_ui.songs.clock = (cue + sec) % yoibi::songs::LENGTH[id as usize];
            }
            game_ui.festival_time = (shot - 1) as f32 * 12. + opening + sec;
            game_ui.wave_start = game_ui.elapsed - ripple - sec;
            let camera = if crowd > 0 {
                rig.festival(chart, width, crowd, game_ui.festival_time, 1. / fps as f32)
            } else {
                rig.camera(f, chart, width, 1. / fps as f32, i == 0)
            };
            let ahead = chart::forward(f.ship.yaw);
            let beam = glam::Vec2::new(-ahead.y, ahead.x);
            let escort: Vec<world::Other> = (0..friends)
                .map(|i| {
                    let side = if i % 2 == 0 { 1. } else { -1. };
                    let rank = (i / 2 + 1) as f32;
                    world::Other {
                        pos: f.ship.pos() + beam * side * 24. * rank - ahead * 16. * rank,
                        yaw: f.ship.yaw,
                        speed: f.ship.speed,
                        lit: 1.,
                        cargo: (i % 5) as u8,
                        linked: true,
                        tag: i,
                        hp: 1.,
                    }
                })
                .collect();
            let picture = Picture {
                frame: f,
                chart,
                camera,
                neighbors: &escort,
                crowd,
                stress,
                hit: 0.,
                reef: (2 - f.sail) as f32 * 0.37,
                photosensitive: false,
                act: game_ui.watchkeepers(),
                signal_tag: 0,
                signal_age: game_ui.elapsed - game_ui.wave_start,
                festival_time: game_ui.festival_time,
            };
            if flag("--hud") {
                game_ui.inject_scene(f, camera);
                game_ui.rig.lens = rig.lens;
                game_ui.draw(&ctx, &mut renderer, &view);
                stats = game_ui.meter.stats;
            } else {
                stats = renderer.render(&ctx, &view, &picture, &[]);
            }
            if let Some(reel) = film.as_mut().filter(|_| i >= warmup) {
                reel.push(&ctx, &texture)?;
            } else if !flag("--pipelined") {
                sync(&ctx)?;
            }
            if i >= warmup {
                times.push(at.elapsed().as_secs_f64() * 1000.);
                if flag("--hud") && !recording && times.len() >= 12 && times.len() % 12 == 0 {
                    let mut window: Vec<_> = times.iter().rev().take(120).copied().collect();
                    window.sort_by(f64::total_cmp);
                    game_ui.meter.fps =
                        (1000. * window.len() as f64 / window.iter().sum::<f64>()) as f32;
                    game_ui.meter.high_ms = window[(window.len() * 95).div_ceil(100) - 1] as f32;
                }
            }
        }
        if let Some(mut reel) = film {
            reel.finish()?;
        }
        sync(&ctx)?;
        let duration = begin.elapsed().as_secs_f64();
        times.sort_by(f64::total_cmp);
        let q = |k: usize| times[(k * times.len()).div_ceil(100).saturating_sub(1)];
        println!(
            "scene={scene} tick={} mode={} frames={frames} fps={:.2} p50_ms={:.3} p95_ms={:.3} p99_ms={:.3} draws={} triangles={} particles={} modeled={} visible={} workers={} lights={} job_ms={:.3}",
            game.frame().tick,
            if recording {
                "encoded"
            } else if flag("--pipelined") {
                "queued"
            } else {
                "fenced"
            },
            frames as f64 / duration,
            q(50),
            q(95),
            q(99),
            stats.draws,
            stats.triangles,
            stats.particles,
            stats.simulated,
            stats.visible,
            stats.threads,
            stats.lights,
            stats.job_ms
        );
        if let Some(path) = option("--capture") {
            save(&ctx, &texture, &path.replace("{scene}", scene))?;
        }
    }
    Ok(())
}
