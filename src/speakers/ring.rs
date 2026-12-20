//! The stream between the feeder and the device: one writer, one reader, no locks.
//!
//! In the browser the reader is `web/audio-worklet.js`. It finds these words and samples in shared
//! memory, so their order here and the rules of [`Tap`] are a contract with that file.
use std::sync::atomic::{
    AtomicU32,
    Ordering::{Acquire, Relaxed, Release},
};

/// Frames the ring can hold: 340 ms at 48 kHz. A power of two, so that the counters may wrap.
pub const FRAMES: usize = 16_384;

/// Frames written so far.
const WRITTEN: usize = 0;
/// Frames played so far.
const TAKEN: usize = 1;
/// Callbacks of the device so far. They go on while there is nothing to play.
const BEATS: usize = 2;
/// Times the ring ran dry.
const GAPS: usize = 3;
/// Not 0 once either side is done.
const CLOSED: usize = 4;
/// The most frames the device takes at once.
const GULP: usize = 5;
/// Frames between leaving the ring and being heard, as far as the browser knows.
const DELAY: usize = 6;

pub struct Ring {
    words: [AtomicU32; 7],
    /// Left and right in turn, as the bits of an `f32`.
    samples: Box<[AtomicU32]>,
}

impl Ring {
    pub fn new() -> Self {
        Self {
            words: Default::default(),
            samples: (0..FRAMES * 2).map(|_| AtomicU32::new(0)).collect(),
        }
    }

    /// Adds interleaved stereo. The caller has made sure that it fits.
    pub fn push(&self, chunk: &[f32]) {
        let mut written = self.words[WRITTEN].load(Relaxed);
        for frame in chunk.as_chunks::<2>().0 {
            let at = written as usize % FRAMES * 2;
            self.samples[at].store(frame[0].to_bits(), Relaxed);
            self.samples[at + 1].store(frame[1].to_bits(), Relaxed);
            written = written.wrapping_add(1);
        }
        self.words[WRITTEN].store(written, Release);
    }

    /// Frames waiting to be played.
    pub fn filled(&self) -> usize {
        let taken = self.words[TAKEN].load(Acquire);
        self.words[WRITTEN].load(Acquire).wrapping_sub(taken) as usize
    }

    /// Frames the device has taken, which makes a clock that stops along with the sound.
    pub fn taken(&self) -> u32 {
        self.words[TAKEN].load(Relaxed)
    }
    pub fn beats(&self) -> u32 {
        self.words[BEATS].load(Relaxed)
    }
    pub fn gaps(&self) -> u32 {
        self.words[GAPS].load(Relaxed)
    }
    pub fn gulp(&self) -> usize {
        self.words[GULP].load(Relaxed) as usize
    }
    /// Frames between being written now and being heard. A device holds about as much as it takes
    /// at once.
    pub fn delay(&self) -> usize {
        self.filled() + self.gulp().max(self.words[DELAY].load(Relaxed) as usize)
    }
    pub fn closed(&self) -> bool {
        self.words[CLOSED].load(Acquire) != 0
    }
    pub fn close(&self) {
        self.words[CLOSED].store(1, Release);
    }

    /// Notes what the reader cannot see: how many frames the device takes at once, and how long it
    /// holds them back.
    #[cfg(target_arch = "wasm32")]
    pub fn describe(&self, gulp: u32, delay: u32) {
        self.words[GULP].store(gulp, Relaxed);
        self.words[DELAY].store(delay, Relaxed);
    }
    /// Addresses of the words and the samples in shared memory.
    #[cfg(target_arch = "wasm32")]
    pub fn addresses(&self) -> [u32; 2] {
        [
            self.words.as_ptr() as usize as u32,
            self.samples.as_ptr() as usize as u32,
        ]
    }
}

/// The reader inside a native device callback. It neither allocates, locks nor waits.
#[cfg(not(target_arch = "wasm32"))]
pub struct Tap {
    ring: std::sync::Arc<Ring>,
    flowing: bool,
    level: f32,
}

/// Frames that must be waiting before sound starts, or starts again after a gap.
#[cfg(not(target_arch = "wasm32"))]
const HEAD: u32 = 512;
/// Change of level per frame. Sound fades within 128 frames wherever it starts or runs out.
#[cfg(not(target_arch = "wasm32"))]
const STEP: f32 = 1.0 / 128.0;

#[cfg(not(target_arch = "wasm32"))]
impl Tap {
    pub fn new(ring: std::sync::Arc<Ring>) -> Self {
        Self {
            ring,
            flowing: false,
            level: 0.0,
        }
    }

    /// Fills `out`, interleaved for any number of `channels`. What is missing becomes silence.
    pub fn pour<T>(&mut self, out: &mut [T], channels: usize, cast: impl Fn(f32) -> T) {
        let words = &self.ring.words;
        words[BEATS].fetch_add(1, Relaxed);
        words[GULP].fetch_max((out.len() / channels.max(1)) as u32, Relaxed);
        let mut taken = words[TAKEN].load(Relaxed);
        let mut left = words[WRITTEN].load(Acquire).wrapping_sub(taken);
        self.flowing |= left >= HEAD;
        for frame in out.chunks_mut(channels.max(1)) {
            let (mut l, mut r) = (0.0, 0.0);
            if self.flowing {
                let at = taken as usize % FRAMES * 2;
                self.level = (self.level + STEP).min(left as f32 * STEP).min(1.0);
                l = f32::from_bits(self.ring.samples[at].load(Relaxed)) * self.level;
                r = f32::from_bits(self.ring.samples[at + 1].load(Relaxed)) * self.level;
                taken = taken.wrapping_add(1);
                left -= 1;
                if left == 0 {
                    self.flowing = false;
                    self.level = 0.0;
                    words[GAPS].fetch_add(1, Relaxed);
                }
            }
            match frame {
                [mono] => *mono = cast((l + r) * 0.5),
                [left, right, rest @ ..] => {
                    *left = cast(l);
                    *right = cast(r);
                    rest.iter_mut().for_each(|x| *x = cast(0.0));
                }
                [] => {}
            }
        }
        words[TAKEN].store(taken, Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn steady(frames: usize) -> Vec<f32> {
        [0.5, -0.25].repeat(frames)
    }

    #[test]
    fn what_goes_in_comes_out_in_order_across_the_seam() {
        let ring = Arc::new(Ring::new());
        // Just before both the end of the ring and the end of the counters.
        for word in [WRITTEN, TAKEN] {
            ring.words[word].store(u32::MAX - 99, Relaxed);
        }
        let mut tap = Tap::new(ring.clone());
        let mut out = vec![0.0; 2 * 700];
        let wave: Vec<f32> = (0..2 * 900).map(|i| i as f32).collect();
        ring.push(&wave);
        assert_eq!(ring.filled(), 900);
        tap.pour(&mut out, 2, |x| x);
        assert_eq!(out[2 * 128..], wave[2 * 128..2 * 700], "bit for bit");
        assert!(out[0] == 0.0 && out[21] > 0.0 && out[21] < 21.0, "fades in");
        assert_eq!((ring.filled(), ring.gaps(), ring.beats()), (200, 0, 1));
        assert_eq!(ring.gulp(), 700);
    }

    #[test]
    fn running_dry_fades_out_and_waits_for_a_head_start() {
        let ring = Arc::new(Ring::new());
        let mut tap = Tap::new(ring.clone());
        let mut out = vec![9.0; 2 * 1000];
        tap.pour(&mut out, 2, |x| x);
        assert!(out.iter().all(|x| *x == 0.0));
        assert_eq!(ring.gaps(), 0, "nothing was playing yet");
        ring.push(&steady(600));
        tap.pour(&mut out, 2, |x| x);
        assert_eq!((ring.filled(), ring.gaps()), (0, 1));
        let left: Vec<f32> = out.chunks(2).map(|f| f[0]).collect();
        assert!(left[300] == 0.5 && left[599] < 0.005 && left[600..].iter().all(|x| *x == 0.0));
        assert!(left.windows(2).all(|w| (w[0] - w[1]).abs() < 0.005));
        ring.push(&steady(511));
        tap.pour(&mut out, 2, |x| x);
        assert_eq!(ring.filled(), 511);
        ring.push(&steady(1));
        tap.pour(&mut out[..2 * 64], 2, |x| x);
        assert_eq!(ring.filled(), 448);
    }

    #[test]
    fn every_layout_of_speakers_is_served() {
        for channels in [1, 2, 6] {
            let ring = Arc::new(Ring::new());
            let mut tap = Tap::new(ring.clone());
            ring.push(&steady(1000));
            let mut out = vec![0i16; channels * 400];
            tap.pour(&mut out, channels, |x| (x * 1000.0) as i16);
            let last = &out[channels * 399..];
            match channels {
                1 => assert_eq!(last, [125]),
                _ => assert!(last[..2] == [500, -250] && last[2..].iter().all(|x| *x == 0)),
            }
        }
    }
}
