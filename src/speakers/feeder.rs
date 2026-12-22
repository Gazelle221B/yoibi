//! Keeps the ring filled. The mixer lives here, on a thread where it may release memory or be a
//! little late without anybody hearing it.
use super::Sound;
use super::ring::{FRAMES, Ring};
use sound::{Clip, Mixer};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel};

/// A sound and the recording it plays, if it plays one.
type Order = (Sound, Option<Clip>);

/// Orders on their way to the mixer. A busy frame sends about thirty.
const ORDERS: usize = 256;
/// Frames rendered at a time. Orders take effect between two chunks.
const CHUNK: usize = 128;
/// Seconds rendered ahead of the device while all goes well, and the most after gaps.
const LEAD: f32 = if cfg!(target_arch = "wasm32") {
    0.045
} else {
    0.030
};
const MOST: f32 = 0.17;
/// Seconds without a gap after which less is rendered ahead again.
const CALM: usize = 20;

/// The game's end of one open device.
pub struct Line {
    orders: SyncSender<Order>,
    pub ring: Arc<Ring>,
    pub rate: u32,
}
impl Line {
    /// Passes a sound on without waiting. False when the mixer has fallen far behind.
    pub fn tell(&self, sound: Sound, clip: Option<&Clip>) -> bool {
        self.orders.try_send((sound, clip.cloned())).is_ok()
    }
}

/// The mixer's end of the same device.
pub struct Source {
    orders: Receiver<Order>,
    ring: Arc<Ring>,
    rate: u32,
}

/// Why a source has stopped.
pub enum End {
    /// The game let go of its line.
    Left,
    /// The ring was closed, or `tend` gave up.
    Closed,
}

pub fn line(rate: u32) -> (Line, Source) {
    let (sender, orders) = sync_channel(ORDERS);
    let ring = Arc::new(Ring::new());
    let line = Line {
        orders: sender,
        ring: ring.clone(),
        rate,
    };
    (line, Source { orders, ring, rate })
}

impl Source {
    /// Renders until the line ends. `tend` is called all the time and says whether to go on. It
    /// gets `true` when there is nothing to do, and should then let a few milliseconds pass.
    ///
    /// Nothing is rendered before the first order, so that a muted game is silent from the start.
    pub fn run(self, mut tend: impl FnMut(bool) -> bool) -> End {
        let Source { orders, ring, rate } = self;
        let mut mixer = Box::new(Mixer::new(rate));
        let mut chunk = [0.0; CHUNK * 2];
        let [lead, most] = [LEAD, MOST].map(|seconds| (rate as f32 * seconds) as usize);
        let (mut ahead, mut calm, mut gaps, mut begun) = (lead, 0, ring.gaps(), false);
        loop {
            loop {
                match orders.try_recv() {
                    Ok(order) => carry_out(&mut mixer, order),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => return End::Left,
                }
                begun = true;
            }
            if ring.gaps() != gaps {
                gaps = ring.gaps();
                ahead += ahead / 2;
                calm = 0;
            } else if calm > CALM * rate as usize {
                ahead -= ahead / 4;
                calm = 0;
            }
            let least = lead.max(ring.gulp() + lead / 2);
            ahead = ahead.min(most).max(least).min(FRAMES - CHUNK);
            let idle = !begun || ring.filled() + CHUNK > ahead;
            if !idle {
                mixer.render(&mut chunk);
                ring.push(&chunk);
                calm += CHUNK;
            }
            if ring.closed() || !tend(idle) {
                return End::Closed;
            }
        }
    }

    #[cfg(test)]
    pub fn order(&self) -> Option<Order> {
        self.orders.try_recv().ok()
    }
}

fn carry_out(mixer: &mut Mixer, (sound, clip): Order) {
    match (sound, clip) {
        (
            Sound::Scene {
                speed,
                storm,
                danger,
                cargo,
            },
            _,
        ) => mixer.set_scene(speed, storm, danger, cargo),
        (
            Sound::Place {
                coast,
                harbour,
                night,
                tavern,
            },
            _,
        ) => mixer.set_place(coast, harbour, night, tavern),
        (Sound::Stock(stock), Some(clip)) => mixer.stock(stock, clip),
        (Sound::Volume(master, music), _) => mixer.set_volume(master, music),
        (Sound::Cue(cue, pan, gain), _) => mixer.play(cue, pan, gain),
        (Sound::Horn(tag, pan, gain), _) => mixer.horn(tag, pan, gain),
        (Sound::Hush(fade), _) => mixer.hush(fade),
        (Sound::Sing(_, at, gain, fade), Some(clip)) => mixer.sing(clip, at, gain, fade),
        (Sound::Voice(_, pan, gain), Some(clip)) => mixer.call(clip, pan, gain),
        (Sound::Distant(_, at, pan, gain), Some(clip)) => mixer.distant(clip, at, pan, gain),
        // The desk never sends these without their recording.
        (Sound::Sing(..) | Sound::Voice(..) | Sound::Distant(..) | Sound::Stock(_), None) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::super::ring::Tap;
    use super::*;

    const GULP: usize = 480;

    /// Plays `source` for `seconds` on a device that the test itself drives.
    fn play(source: Source, seconds: f32, mut each: impl FnMut(usize)) -> (Vec<f32>, u32) {
        let (ring, mut tap) = (source.ring.clone(), Tap::new(source.ring.clone()));
        let calls = (seconds * source.rate as f32) as usize / GULP;
        let (mut heard, mut call) = (Vec::new(), 0);
        source.run(|idle| {
            if idle {
                let mut out = [0.0; GULP * 2];
                tap.pour(&mut out, 2, |x| x);
                heard.extend(out);
                each(call);
                call += 1;
            }
            call < calls
        });
        (heard, ring.gaps())
    }
    fn loudest(x: &[f32]) -> f32 {
        x.iter().fold(0.0, |most, x| most.max(x.abs()))
    }

    #[test]
    fn the_sea_flows_without_gaps_and_a_cannon_is_heard_soon() {
        for rate in [44_100, 48_000] {
            let shot = 2 * rate as usize / GULP;
            // The mixer always gives the same sea, so the cannon is all that differs.
            let [quiet, heard] = [false, true].map(|armed| {
                let (line, source) = line(rate);
                assert!(line.tell(Sound::Volume(1.0, 1.0), None));
                let (heard, gaps) = play(source, 3.0, |call| {
                    if armed && call == shot {
                        assert!(line.tell(Sound::Cue(sound::Cue::Cannon, 0.0, 1.0), None));
                    }
                });
                assert_eq!(gaps, 0);
                heard
            });
            assert!(loudest(&quiet) > 0.001);
            let first = quiet
                .iter()
                .zip(&heard)
                .position(|(a, b)| (a - b).abs() > 0.01)
                .expect("a cannon is loud");
            let late = (first / 2) as f32 / rate as f32 - (shot * GULP) as f32 / rate as f32;
            assert!((0.0..0.1).contains(&late), "heard after {late} s");
        }
    }
    #[test]
    fn nothing_sounds_before_the_first_order_or_when_muted() {
        let (line, source) = line(48_000);
        let (heard, gaps) = play(source, 2.0, |call| {
            if call == 50 {
                assert!(line.tell(Sound::Volume(0.0, 1.0), None));
            }
        });
        assert_eq!(gaps, 0);
        // The mixer opens softly while its volume closes. What slips through is far below hearing.
        assert!(loudest(&heard[..GULP * 100]) == 0.0 && loudest(&heard) < 0.02);
        assert_eq!(loudest(&heard[heard.len() / 2 + 48_000..]), 0.0);
    }

    #[test]
    fn gaps_make_it_more_careful_and_both_ends_can_finish() {
        let (line, source) = line(48_000);
        assert!(line.tell(Sound::Volume(1.0, 1.0), None));
        let (ring, mut tap) = (source.ring.clone(), Tap::new(source.ring.clone()));
        let (mut before, mut after, mut turns) = (0, 0, 0);
        let end = source.run(|idle| {
            if idle {
                turns += 1;
                match turns {
                    1 => {
                        before = ring.filled();
                        // The thread did not run for a while and the device took it all.
                        tap.pour(&mut vec![0.0; before * 2], 2, |x| x);
                    }
                    2 => after = ring.filled(),
                    _ => ring.close(),
                }
            }
            true
        });
        assert!(matches!(end, End::Closed));
        assert!(after > before, "{before} {after}");
        let (line, source) = super::line(48_000);
        drop(line);
        assert!(matches!(source.run(|_| true), End::Left));
    }
}
