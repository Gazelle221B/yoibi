//! Plays on Windows through cpal, and finds another device when one goes away.
use super::desk::Errand;
use super::feeder::{End, Line, line};
use super::ring::Tap;
use super::{Delivery, Extras};
use cpal::platform::DeviceInner::Wasapi;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, FromSample, SampleFormat, SizedSample, Stream, StreamConfig};
use sound::Clip;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender, SyncSender, TrySendError, channel, sync_channel};
use std::thread::{self, Builder};
use std::time::{Duration, Instant};

/// How long a full ring lets the feeder sleep. The device wakes it earlier.
const NAP: Duration = Duration::from_millis(5);
/// Pause before a lost device is opened again.
const AGAIN: Duration = Duration::from_millis(700);
/// How often to look whether the player has chosen another default device.
const LOOK: Duration = Duration::from_secs(2);
/// A device that has not called for this long is lost.
const DEAD: Duration = Duration::from_secs(3);

type News = Result<Line, String>;

pub struct Outlet {
    news: Receiver<News>,
    post: Sender<Delivery>,
    mail: Receiver<Delivery>,
    extras: Receiver<Extras>,
    birth: Instant,
}

impl Outlet {
    pub fn new() -> Self {
        let (reporter, news) = sync_channel(2);
        let ours = reporter.clone();
        let thread = Builder::new().name("yoibi-sound".into());
        if let Err(e) = thread.spawn(move || keep_playing(&reporter)) {
            let _ = ours.try_send(Err(e.to_string()));
        }
        let (post, mail) = channel();
        // The pak is read once, whether or not a device opens.
        let (stock, extras) = channel();
        let unpack = move || {
            let _ = stock.send(super::extra::load());
        };
        let _ = Builder::new().name("yoibi-pak".into()).spawn(unpack);
        Self {
            news,
            post,
            mail,
            extras,
            birth: Instant::now(),
        }
    }

    pub fn now(&self) -> f64 {
        self.birth.elapsed().as_secs_f64()
    }
    /// A device that has opened since the last call, or why none has.
    pub fn opened(&mut self) -> Option<News> {
        self.news.try_recv().ok()
    }
    pub fn arrival(&mut self) -> Option<Delivery> {
        self.mail.try_recv().ok()
    }
    pub fn extras(&mut self) -> Option<Extras> {
        self.extras.try_recv().ok()
    }

    /// Loads off this thread. A load cannot be called back, but the desk sorts out late arrivals.
    pub fn run(&mut self, errand: Errand) {
        let Errand::Load(id) = errand else { return };
        let post = self.post.clone();
        let load = move || {
            let _ = post.send((id, load(crate::songs::FILES[id as usize])));
        };
        if let Err(e) = Builder::new().name("yoibi-clip".into()).spawn(load) {
            let _ = self.post.send((id, Err(e.to_string())));
        }
    }
}

/// Reads a recording from beside the program, or else from the folder it was started in.
fn load(file: &str) -> Result<Clip, String> {
    let place = Path::new("assets/songs").join(file);
    let installed = std::env::current_exe()
        .ok()
        .and_then(|program| Some(program.parent()?.join(&place)))
        .filter(|path| path.is_file());
    let path = installed.unwrap_or(place);
    let ogg = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    Clip::decode(&ogg)
}

/// The life of the sound thread. It ends with the game.
fn keep_playing(news: &SyncSender<News>) {
    loop {
        match play(news) {
            Ok(End::Left) => return,
            Ok(End::Closed) => {}
            Err(reason) => {
                if let Err(TrySendError::Disconnected(_)) = news.try_send(Err(reason)) {
                    return;
                }
            }
        }
        thread::sleep(AGAIN);
    }
}

/// Opens the default device and feeds it until it is lost. A stream has to stay on the thread that
/// made it, and opening one takes too long for the game's own.
fn play(news: &SyncSender<News>) -> Result<End, String> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or("音の出力先が見つからない")?;
    let offer = device.default_output_config().map_err(|e| e.to_string())?;
    let (line, source) = line(offer.sample_rate().0);
    let ring = line.ring.clone();
    let lost = Arc::new(AtomicBool::new(false));
    let open = match offer.sample_format() {
        SampleFormat::F32 => open::<f32>,
        SampleFormat::F64 => open::<f64>,
        SampleFormat::I16 => open::<i16>,
        SampleFormat::I32 => open::<i32>,
        SampleFormat::U8 => open::<u8>,
        other => return Err(format!("未対応の出力形式 {other}")),
    };
    let stream = open(&device, &offer.into(), Tap::new(ring.clone()), &lost)?;
    stream.play().map_err(|e| e.to_string())?;
    if news.send(Ok(line)).is_err() {
        return Ok(End::Left);
    }
    let (mut beats, mut called, mut looked) = (0, Instant::now(), Instant::now());
    let end = source.run(|idle| {
        if idle {
            thread::park_timeout(NAP);
        }
        let now = Instant::now();
        if ring.beats() != beats {
            beats = ring.beats();
            called = now;
        }
        if now - looked > LOOK {
            looked = now;
            let default = host.default_output_device();
            if !default.is_some_and(|default| same(&default, &device)) {
                return false;
            }
        }
        !lost.load(Relaxed) && now - called < DEAD
    });
    ring.close();
    Ok(end)
}

fn same(a: &Device, b: &Device) -> bool {
    matches!((a.as_inner(), b.as_inner()), (Wasapi(a), Wasapi(b)) if a == b)
}

fn open<T: SizedSample + FromSample<f32>>(
    device: &Device,
    config: &StreamConfig,
    mut tap: Tap,
    lost: &Arc<AtomicBool>,
) -> Result<Stream, String> {
    let (channels, lost) = (config.channels as usize, lost.clone());
    let feeder = thread::current();
    device
        .build_output_stream(
            config,
            move |out: &mut [T], _| {
                tap.pour(out, channels, T::from_sample);
                feeder.unpark();
            },
            move |_| lost.store(true, Relaxed),
            None,
        )
        .map_err(|e| e.to_string())
}
