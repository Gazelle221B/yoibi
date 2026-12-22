//! Plays in the browser, together with `web/audio.js` and `web/audio-worklet.js`.
//!
//! The page's main thread must never wait for a lock, so everything here only tries. It owns the
//! [`Bridge`]. The mixer runs in a worker of its own, not in the Rayon pool: a pool thread that
//! waits for a join may pick up any job, and would never return from one that lasts for the whole
//! game. Decoding is short enough for the pool.
use super::desk::Errand;
use super::feeder::{Line, Source, line};
use super::ring::{FRAMES, Ring};
use super::{Delivery, EXTRA, Extras};
use js_sys::{Array, Function, JsString};
use sound::Clip;
use std::cell::RefCell;
use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError};
use std::time::Duration;
use wasm_bindgen::prelude::*;

/// Recordings on their way to the decoder. The desk never asks for more than two at once.
const PARCELS: usize = 8;
const NAP: Duration = Duration::from_millis(3);
/// Nap after a third of a second in which the device has not called, as in a hidden tab.
const REST: Duration = Duration::from_millis(20);

type Parcel = (u8, Vec<u8>);

/// What the main thread holds while `web/audio.js` has an open AudioContext.
struct Bridge {
    /// The worklet reads this memory until its context has closed, so it has to stay until then.
    ring: Arc<Ring>,
    line: Option<Line>,
    /// Fetches a file for a number, or gives up the fetch when there is no name.
    courier: Function,
    parcels: SyncSender<Parcel>,
    post: Sender<Delivery>,
    mail: Receiver<Delivery>,
    stock: Sender<Extras>,
    extras: Receiver<Extras>,
}

/// What the worker needs.
struct Shift {
    source: Source,
    ring: Arc<Ring>,
    parcels: Receiver<Parcel>,
    post: Sender<Delivery>,
    stock: Sender<Extras>,
}

thread_local! {
    static BRIDGE: RefCell<Option<Bridge>> = const { RefCell::new(None) };
}
static SHIFTS: Mutex<Vec<Shift>> = Mutex::new(Vec::new());

/// Held for an instant by either side, so trying again is enough.
fn shifts() -> MutexGuard<'static, Vec<Shift>> {
    loop {
        match SHIFTS.try_lock() {
            Ok(guard) => return guard,
            Err(TryLockError::Poisoned(e)) => return e.into_inner(),
            Err(TryLockError::WouldBlock) => std::hint::spin_loop(),
        }
    }
}

pub struct Outlet;

impl Outlet {
    pub fn new() -> Self {
        Self
    }
    pub fn now(&self) -> f64 {
        let clock = web_sys::window().and_then(|window| window.performance());
        clock.map_or(0.0, |clock| clock.now() / 1000.0)
    }
    /// The line of a context that has opened since the last call. Each one also asks for the
    /// optional pak, which a page without one answers with a miss.
    pub fn opened(&mut self) -> Option<Result<Line, String>> {
        let line = BRIDGE.with_borrow_mut(|bridge| bridge.as_mut()?.line.take())?;
        let courier = BRIDGE.with_borrow(|bridge| bridge.as_ref().map(|b| b.courier.clone()));
        let file = JsValue::from_str("yoibi.pak");
        if let Some(courier) = courier
            && courier.call2(&JsValue::NULL, &EXTRA.into(), &file).is_err()
        {
            miss(EXTRA, "fetch failed".into());
        }
        Some(Ok(line))
    }
    pub fn arrival(&mut self) -> Option<Delivery> {
        BRIDGE.with_borrow(|bridge| bridge.as_ref()?.mail.try_recv().ok())
    }
    pub fn extras(&mut self) -> Option<Extras> {
        BRIDGE.with_borrow(|bridge| bridge.as_ref()?.extras.try_recv().ok())
    }
    pub fn run(&mut self, errand: Errand) {
        let (id, file) = match errand {
            Errand::Load(id) => (id, JsValue::from_str(crate::songs::FILES[id as usize])),
            Errand::Drop(id) => (id, JsValue::UNDEFINED),
        };
        // The bridge must be free again before any JavaScript runs.
        let courier = BRIDGE.with_borrow(|bridge| bridge.as_ref().map(|b| b.courier.clone()));
        if let Some(courier) = courier
            && courier.call2(&JsValue::NULL, &id.into(), &file).is_err()
        {
            miss(id, "fetch failed".into());
        }
    }
}

/// Prepares everything for a context of `rate` Hz that takes `gulp` frames at once, and leaves a
/// shift for the worker. Returns the addresses of the ring's words and samples and its length.
#[wasm_bindgen(js_name = speakersOpen)]
pub fn open(rate: u32, gulp: u32, courier: Function) -> Result<Vec<u32>, JsError> {
    BRIDGE.with_borrow_mut(|bridge| {
        if bridge.is_some() {
            return Err(JsError::new("The speakers are open already"));
        }
        let (line, source) = line(rate);
        let ring = line.ring.clone();
        ring.describe(gulp, gulp);
        let (parcels, inbox) = sync_channel(PARCELS);
        let (post, mail) = channel();
        let (stock, extras) = channel();
        shifts().push(Shift {
            source,
            ring: ring.clone(),
            parcels: inbox,
            post: post.clone(),
            stock: stock.clone(),
        });
        let [words, samples] = ring.addresses();
        *bridge = Some(Bridge {
            ring,
            line: Some(line),
            courier,
            parcels,
            post,
            mail,
            stock,
            extras,
        });
        Ok(vec![words, samples, FRAMES as u32])
    })
}

/// Notes how many frames pass between the ring and the ear.
#[wasm_bindgen(js_name = speakersDelay)]
pub fn delay(frames: u32) {
    BRIDGE.with_borrow(|bridge| {
        if let Some(bridge) = bridge {
            bridge.ring.describe(bridge.ring.gulp() as u32, frames);
        }
    });
}

/// Takes a file that the courier has fetched.
#[wasm_bindgen(js_name = speakersDeliver)]
pub fn deliver(id: u8, ogg: Vec<u8>) {
    let sent = BRIDGE.with_borrow(|bridge| {
        let bridge = bridge.as_ref()?;
        bridge.parcels.try_send((id, ogg)).ok()
    });
    if sent.is_none() {
        miss(id, "nobody decodes".into());
    }
}

/// Takes word that a file could not be fetched.
#[wasm_bindgen(js_name = speakersMiss)]
pub fn miss(id: u8, reason: String) {
    BRIDGE.with_borrow(|bridge| {
        if let Some(bridge) = bridge {
            if id == EXTRA {
                let _ = bridge.stock.send(Err(reason));
            } else {
                let _ = bridge.post.send((id, Err(reason)));
            }
        }
    });
}

/// Ends the worker's shift and releases the ring. The context must have closed before.
#[wasm_bindgen(js_name = speakersClose)]
pub fn close() {
    if let Some(bridge) = BRIDGE.take() {
        bridge.ring.close();
    }
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(thread_local_v2, js_namespace = ["import", "meta"], js_name = url)]
    static MAIN: JsString;
}

/// The module and the address of its script, with which another worker can join this program.
#[wasm_bindgen(js_name = speakersProgram)]
pub fn program() -> Array {
    Array::of2(&wasm_bindgen::module(), &MAIN.with(Clone::clone))
}

/// Feeds the open ring until it closes. Only for the worker of `web/audio.js`, which this blocks.
#[wasm_bindgen(js_name = speakersFeed)]
pub fn feed() {
    let shift = {
        let mut shifts = shifts();
        // A worker that could not start has left its shift behind.
        shifts.retain(|shift| !shift.ring.closed());
        shifts.pop()
    };
    let Some(Shift {
        source,
        ring,
        parcels,
        post,
        stock,
    }) = shift
    else {
        return;
    };
    let (mut beats, mut still) = (0, Duration::ZERO);
    source.run(|idle| {
        while let Ok((id, bytes)) = parcels.try_recv() {
            if id == EXTRA {
                let stock = stock.clone();
                rayon::spawn(move || {
                    let _ = stock.send(super::extra::unpack(&bytes));
                });
                continue;
            }
            let post = post.clone();
            rayon::spawn(move || {
                let _ = post.send((id, Clip::decode(&bytes)));
            });
        }
        if idle {
            if ring.beats() != beats {
                (beats, still) = (ring.beats(), Duration::ZERO);
            }
            let nap = if still < REST * 16 { NAP } else { REST };
            std::thread::sleep(nap);
            still += nap;
        }
        true
    });
}
