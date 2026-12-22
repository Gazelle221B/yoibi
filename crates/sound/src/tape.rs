//! Plays clips: exact at their own rate, band-limited at any other, faded at equal power.
use crate::clip::{CLIP_RATE, Clip};
use crate::dsp::{BLOCK, Bus, Ramp, ease, mix, sine};
use std::f32::consts::{FRAC_1_SQRT_2, PI};

/// Filter positions between two frames. Blending neighbours leaves errors near -94 dB.
const PHASES: usize = 256;
/// Zero crossings on each side of the filter: 70 dB of rejection, flat to 17.5 kHz at 44.1 kHz.
const REACH: f32 = 24.0;
const SHAPE: f32 = 7.0;
/// Frames needed at most for one block, reached at 8 kHz.
const SCRATCH: usize = 688;
/// Frames over which a clip that ends abruptly is eased to nothing.
const EDGE: f32 = 144.0;

/// Reads clips at the pace of the device.
pub struct Tape {
    /// Clip frames per output frame.
    step: f64,
    taps: usize,
    /// `PHASES + 1` rows of `taps` weights. Empty when no resampling is needed.
    rows: Vec<f32>,
}
impl Tape {
    pub fn new(rate: f32) -> Self {
        let step = CLIP_RATE as f64 / rate as f64;
        if step == 1.0 {
            return Self {
                step,
                taps: 0,
                rows: Vec::new(),
            };
        }
        // Below the clip's rate the filter also removes what the device cannot carry.
        let cut = (1.0 / step).min(1.0) as f32;
        let half = ((REACH / cut / 4.0).ceil() * 4.0) as usize;
        let taps = half * 2;
        let pass = 0.91 * cut;
        let mut rows = Vec::with_capacity((PHASES + 1) * taps);
        for phase in 0..=PHASES {
            let row = rows.len();
            for tap in 0..taps {
                let x = tap as f32 - (half as f32 - 1.0) - phase as f32 / PHASES as f32;
                let a = PI * pass * x;
                let sinc = if a.abs() < 1.0e-4 { 1.0 } else { a.sin() / a };
                let edge = x / half as f32;
                rows.push(sinc * bessel(SHAPE * (1.0 - edge * edge).max(0.0).sqrt()));
            }
            let sum: f32 = rows[row..].iter().sum();
            rows[row..].iter_mut().for_each(|w| *w /= sum);
        }
        Self { step, taps, rows }
    }

    /// Writes one block from position `at` in frames and moves it on. A mono clip is centred at
    /// equal power, so it measures as loud as it does alone.
    pub(crate) fn read(&self, clip: &Clip, at: &mut f64, out: &mut Bus) {
        self.read_with(clip, at, out, gather);
    }

    /// The same for a clip whose end runs straight into its start, forever. `at` stays inside it.
    pub(crate) fn read_loop(&self, clip: &Clip, at: &mut f64, out: &mut Bus) {
        let frames = clip.frames() as f64;
        *at = at.rem_euclid(frames);
        self.read_with(clip, at, out, gather_loop);
        *at = at.rem_euclid(frames);
    }

    fn read_with(&self, clip: &Clip, at: &mut f64, out: &mut Bus, gather: Gather) {
        let start = at.floor();
        if self.rows.is_empty() {
            gather(clip, start as i64, &mut out.l, &mut out.r);
            *at += BLOCK as f64;
            return;
        }
        let (mut l, mut r) = ([0.0f32; SCRATCH], [0.0f32; SCRATCH]);
        let first = start as i64 - (self.taps as i64 / 2 - 1);
        let count = ((BLOCK as f64 * self.step) as usize + 2 + self.taps).min(SCRATCH);
        gather(clip, first, &mut l[..count], &mut r[..count]);
        let lead = *at - start;
        for i in 0..BLOCK {
            let here = lead + i as f64 * self.step;
            let whole = here as usize;
            let phase = (here - whole as f64) as f32 * PHASES as f32;
            let row = (phase as usize).min(PHASES - 1);
            let blend = phase - row as f32;
            let (a, b) = self.rows[row * self.taps..(row + 2) * self.taps].split_at(self.taps);
            out.l[i] = weigh(&l[whole..whole + self.taps], a, b, blend);
            out.r[i] = if clip.stereo() {
                weigh(&r[whole..whole + self.taps], a, b, blend)
            } else {
                out.l[i]
            };
        }
        *at += BLOCK as f64 * self.step;
    }
}

/// Modified Bessel function of order zero, for the Kaiser window.
fn bessel(x: f32) -> f32 {
    let (mut sum, mut term) = (1.0f32, 1.0f32);
    for k in 1..24 {
        term *= (x / (2 * k) as f32).powi(2);
        sum += term;
    }
    sum
}

/// Sum of `x` times the blend of two weight rows, eight at a time so it can be vectorized.
#[inline]
fn weigh(x: &[f32], a: &[f32], b: &[f32], blend: f32) -> f32 {
    let mut lanes = [0.0f32; 8];
    let [x, a, b] = [x, a, b].map(|part| part.as_chunks::<8>().0);
    for ((x, a), b) in x.iter().zip(a).zip(b) {
        for k in 0..8 {
            lanes[k] += x[k] * (a[k] + (b[k] - a[k]) * blend);
        }
    }
    lanes.iter().sum()
}

type Gather = fn(&Clip, i64, &mut [f32], &mut [f32]);

/// Copies frames from `first` on, around and around.
fn gather_loop(clip: &Clip, first: i64, l: &mut [f32], r: &mut [f32]) {
    const UNIT: f32 = 1.0 / 32_767.0;
    let frames = clip.frames() as i64;
    let mut at = first.rem_euclid(frames) as usize;
    let pcm = clip.pcm();
    for (l, r) in l.iter_mut().zip(r.iter_mut()) {
        if clip.stereo() {
            *l = pcm[at * 2] as f32 * UNIT;
            *r = pcm[at * 2 + 1] as f32 * UNIT;
        } else {
            *l = pcm[at] as f32 * (UNIT * FRAC_1_SQRT_2);
            *r = *l;
        }
        at += 1;
        if at == frames as usize {
            at = 0;
        }
    }
}

/// Copies frames from `first` on. Anything outside the clip is silence.
fn gather(clip: &Clip, first: i64, l: &mut [f32], r: &mut [f32]) {
    l.fill(0.0);
    r.fill(0.0);
    let frames = clip.frames();
    let skip = (-first).clamp(0, l.len() as i64) as usize;
    let from = first.max(0) as usize;
    let count = frames.saturating_sub(from).min(l.len() - skip);
    if count == 0 {
        return;
    }
    let (l, r) = (&mut l[skip..skip + count], &mut r[skip..skip + count]);
    const UNIT: f32 = 1.0 / 32_767.0;
    if clip.stereo() {
        let pcm = &clip.pcm()[from * 2..(from + count) * 2];
        for ((frame, l), r) in pcm.as_chunks::<2>().0.iter().zip(&mut *l).zip(&mut *r) {
            *l = frame[0] as f32 * UNIT;
            *r = frame[1] as f32 * UNIT;
        }
    } else {
        let pcm = &clip.pcm()[from..from + count];
        for ((x, l), r) in pcm.iter().zip(&mut *l).zip(&mut *r) {
            *l = *x as f32 * (UNIT * FRAC_1_SQRT_2);
            *r = *l;
        }
    }
    if frames - (from + count) < EDGE as usize {
        for i in 0..count {
            let ease = ((frames - from - i) as f32 / EDGE).min(1.0);
            l[i] *= ease;
            r[i] *= ease;
        }
    }
}

/// Seconds that a caller may ask a fade to take. Nothing starts or stops faster than 8 ms.
pub fn span(seconds: f32) -> f32 {
    if seconds.is_nan() {
        0.5
    } else {
        seconds.clamp(0.008, 30.0)
    }
}

/// A gain that travels along a quarter sine in power. Sources that swap places over the same time
/// keep their combined power, whatever levels they set out from.
#[derive(Clone, Copy, Debug)]
pub struct Fade {
    from: f32,
    to: f32,
    t: f32,
    step: f32,
    gain: Ramp,
}
impl Fade {
    pub const fn at(level: f32) -> Self {
        Self {
            from: level * level,
            to: level * level,
            t: 1.0,
            step: 1.0,
            gain: Ramp::new(level),
        }
    }
    /// Sets out for `level` from wherever it is.
    pub fn go(&mut self, level: f32, seconds: f32, block_rate: f32) {
        self.from = self.power();
        self.to = level * level;
        self.t = 0.0;
        self.step = 1.0 / (span(seconds) * block_rate).max(1.0);
    }
    /// The same, unless it will be there in time anyway. Safe to repeat with every frame.
    pub fn settle(&mut self, level: f32, seconds: f32, block_rate: f32) {
        let blocks = (span(seconds) * block_rate).max(1.0);
        if self.to != level * level || 1.0 - self.t > self.step * blocks {
            self.go(level, seconds, block_rate);
        }
    }
    fn power(&self) -> f32 {
        if self.t >= 1.0 {
            return self.to;
        }
        let s = sine(self.t * 0.25);
        mix(self.from, self.to, s * s)
    }
    /// Moves one block on.
    pub fn step(&mut self) {
        self.t = (self.t + self.step).min(1.0);
        self.gain.aim(self.power().max(0.0).sqrt());
    }
    pub fn gain(&self) -> &Ramp {
        &self.gain
    }
    /// Arrived at nothing.
    pub fn gone(&self) -> bool {
        self.t >= 1.0 && self.gain.end() == 0.0
    }
    /// On the way to nothing, or there.
    pub fn leaving(&self) -> bool {
        self.to == 0.0
    }
}

/// One playing clip. When it ends its samples stay here until the next clip takes the place, so
/// that rendering never frees memory.
pub struct Track {
    clip: Option<Clip>,
    at: f64,
    live: bool,
    fade: Fade,
    level: Ramp,
    goal: f32,
    block_rate: f32,
}
impl Track {
    pub fn new(rate: f32) -> Self {
        Self {
            clip: None,
            at: 0.0,
            live: false,
            fade: Fade::at(0.0),
            level: Ramp::new(0.0),
            goal: 0.0,
            block_rate: rate / BLOCK as f32,
        }
    }
    /// Plays from `at`, a whole frame inside the clip.
    pub fn start(&mut self, clip: Clip, at: usize, gain: f32, seconds: f32) {
        self.clip = Some(clip);
        self.at = at as f64;
        self.live = true;
        self.fade = Fade::at(0.0);
        self.fade.go(1.0, seconds, self.block_rate);
        self.level = Ramp::new(gain);
        self.goal = gain;
    }
    /// Fades out, at the latest by the end of the clip.
    pub fn stop(&mut self, seconds: f32) {
        let seconds = span(seconds).min(self.left());
        self.fade.settle(0.0, seconds, self.block_rate);
    }
    /// Fades out in step with another that sets out to replace it at this moment.
    pub fn cross(&mut self, seconds: f32) {
        let seconds = span(seconds).min(self.left());
        self.fade.go(0.0, seconds, self.block_rate);
    }
    /// Changes the level of a playing clip, and calls it back if it was leaving.
    pub fn keep(&mut self, gain: f32, seconds: f32) {
        self.goal = gain;
        self.fade.settle(1.0, seconds, self.block_rate);
    }
    pub fn live(&self) -> bool {
        self.live
    }
    pub fn leaving(&self) -> bool {
        self.fade.leaving()
    }
    /// How loud it is set at this moment, 0 when idle.
    pub fn loudness(&self) -> f32 {
        if self.live {
            self.fade.gain().end() * self.level.end()
        } else {
            0.0
        }
    }
    pub fn level(&self) -> f32 {
        self.level.end()
    }
    /// Seconds of the clip still to come.
    pub fn left(&self) -> f32 {
        let frames = self.clip.as_ref().map_or(0, Clip::frames);
        ((frames as f64 - self.at) / CLIP_RATE as f64).max(0.0) as f32
    }
    pub fn length(&self) -> f32 {
        self.clip.as_ref().map_or(0.0, Clip::duration)
    }
    /// Whether this already plays `clip` within `slack` seconds of frame `at`.
    pub fn follows(&self, clip: &Clip, at: usize, slack: f32) -> bool {
        self.live
            && self.clip.as_ref().is_some_and(|own| own.is(clip))
            && (self.at - at as f64).abs() <= (slack * CLIP_RATE as f32) as f64
    }
    /// Replaces `out` with the next block.
    pub fn render(&mut self, tape: &Tape, out: &mut Bus) {
        let Some(clip) = self.clip.as_ref().filter(|_| self.live) else {
            out.clear();
            return;
        };
        tape.read(clip, &mut self.at, out);
        self.fade.step();
        let now = self.level.end();
        self.level
            .aim(now + (self.goal - now) * ease(0.12, self.block_rate));
        for i in 0..BLOCK {
            let g = self.fade.gain().at(i) * self.level.at(i);
            out.l[i] *= g;
            out.r[i] *= g;
        }
        self.live = self.at < clip.frames() as f64 && !self.fade.gone();
    }
}

/// The free track, or else the one that will be missed least.
pub fn berth<'a>(tracks: impl Iterator<Item = &'a Track>) -> usize {
    tracks
        .enumerate()
        .min_by(|(_, a), (_, b)| {
            (a.live(), a.loudness())
                .partial_cmp(&(b.live(), b.loudness()))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map_or(0, |(i, _)| i)
}

/// Turns seconds into a frame of the clip, or nothing when less than `rest` seconds follow it.
pub fn frame(clip: &Clip, seconds: f32, rest: f32) -> Option<usize> {
    let seconds = if seconds.is_nan() { 0.0 } else { seconds };
    let at = (seconds.max(0.0) as f64 * CLIP_RATE as f64).round() as usize;
    (at.saturating_add((rest * CLIP_RATE as f32) as usize) < clip.frames()).then_some(at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    fn tone(hz: f64, seconds: f64) -> Clip {
        let pcm: Vec<i16> = (0..(seconds * 48_000.0) as usize)
            .map(|i| ((i as f64 * hz / 48_000.0 * TAU).sin() * 16_000.0).round() as i16)
            .collect();
        Clip::from_pcm(&pcm, false).unwrap()
    }
    fn play(clip: &Clip, rate: f32, blocks: usize) -> Vec<f32> {
        let tape = Tape::new(rate);
        let (mut at, mut out) = (4800.0, Vec::new());
        for _ in 0..blocks {
            let mut bus = Bus::new();
            tape.read(clip, &mut at, &mut bus);
            out.extend(bus.l);
        }
        out
    }
    /// Amplitude of one frequency, and the RMS of everything else.
    fn split(x: &[f32], hz: f64, rate: f64) -> (f64, f64) {
        let n = x.len() as f64;
        let (mut s, mut c) = (0.0, 0.0);
        for (i, v) in x.iter().enumerate() {
            let (a, b) = (i as f64 * hz / rate * TAU).sin_cos();
            s += *v as f64 * a * 2.0 / n;
            c += *v as f64 * b * 2.0 / n;
        }
        let rest: f64 = x
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let (a, b) = (i as f64 * hz / rate * TAU).sin_cos();
                (*v as f64 - s * a - c * b).powi(2)
            })
            .sum();
        (s.hypot(c), (rest / n).sqrt())
    }

    #[test]
    fn a_clip_is_exact_at_its_own_rate() {
        let clip = tone(997.0, 0.5);
        let out = play(&clip, 48_000.0, 100);
        for (i, x) in out.iter().enumerate() {
            let want = clip.pcm()[4800 + i] as f32 / 32_767.0 * FRAC_1_SQRT_2;
            assert!((x - want).abs() < 1.0e-7);
        }
    }

    #[test]
    fn every_rate_keeps_pitch_level_and_clarity() {
        let full = 16_000.0 / 32_767.0 * FRAC_1_SQRT_2 as f64;
        for rate in [
            8_000.0, 22_050.0, 32_000.0, 44_100.0, 96_000.0, 192_000.0, 384_000.0,
        ] {
            // Whole periods at every rate, so nothing leaks between the two measures.
            for hz in [500.0, 0.36 * f64::min(rate, 48_000.0)] {
                let blocks = (rate as usize / 4).div_ceil(BLOCK);
                let x = play(&tone(hz, 1.0), rate as f32, blocks);
                let (level, rest) = split(&x[..rate as usize / 4], hz, rate);
                let loss = 20.0 * (level / full).log10();
                let noise = 20.0 * (rest / full).log10();
                println!("{rate:6} Hz, {hz:5.0} Hz tone: {loss:+.3} dB, residue {noise:.1} dB");
                assert!(loss.abs() < 0.1 && noise < -70.0, "{rate} {hz}");
            }
        }
        // What a slower device cannot carry must vanish, not fold back.
        let x = play(&tone(23_400.0, 1.0), 44_100.0, 170);
        let folded = (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
        assert!(20.0 * (folded as f64 / full).log10() < -60.0, "{folded}");
    }

    #[test]
    fn reading_past_either_end_is_silent_and_eased() {
        let clip = Clip::from_pcm(&[20_000; 1000], false).unwrap();
        for rate in [8_000.0, 44_100.0, 48_000.0] {
            let tape = Tape::new(rate);
            let (mut at, mut bus) = (900.0, Bus::new());
            tape.read(&clip, &mut at, &mut bus);
            assert!(bus.l.windows(2).all(|w| (w[1] - w[0]).abs() < 0.12));
            at = 5000.0;
            tape.read(&clip, &mut at, &mut bus);
            assert!(bus.l.iter().chain(&bus.r).all(|x| *x == 0.0), "{rate}");
        }
    }

    #[test]
    fn a_loop_runs_on_without_a_seam() {
        // Whole periods, so the end meets the start.
        let clip = tone(500.0, 0.25);
        for rate in [44_100.0, 48_000.0] {
            let tape = Tape::new(rate);
            let (mut at, mut out) = (11_000.0, Vec::new());
            for _ in 0..1000 {
                let mut bus = Bus::new();
                tape.read_loop(&clip, &mut at, &mut bus);
                out.extend(bus.l);
                assert!((0.0..clip.frames() as f64).contains(&at));
            }
            let step = (TAU * 500.0 / rate as f64) as f32 * 0.5;
            let largest = out
                .windows(2)
                .map(|w| (w[1] - w[0]).abs())
                .fold(0.0, f32::max);
            assert!(largest < step * 1.02, "{rate}: {largest} {step}");
        }
    }

    #[test]
    fn swapping_sources_keeps_their_power() {
        let mut fades = [Fade::at(1.0), Fade::at(0.0), Fade::at(0.0)];
        for block in 0..4000 {
            match block {
                100 => {
                    fades[0].go(0.0, 2.0, 750.0);
                    fades[1].go(1.0, 2.0, 750.0);
                }
                // Changed its mind half way.
                900 => {
                    fades[0].go(0.0, 1.0, 750.0);
                    fades[1].go(0.0, 1.0, 750.0);
                    fades[2].go(1.0, 1.0, 750.0);
                }
                _ => {}
            }
            fades.iter_mut().for_each(Fade::step);
            let power: f32 = fades.iter().map(|f| f.gain().end().powi(2)).sum();
            assert!((power - 1.0).abs() < 1.0e-3, "{block}: {power}");
        }
        assert!(fades[0].gone() && fades[1].gone() && !fades[2].leaving());
    }

    #[test]
    fn a_repeated_command_still_arrives() {
        let mut fade = Fade::at(1.0);
        for _ in 0..800 {
            fade.settle(0.0, 1.0, 750.0);
            fade.step();
        }
        assert!(fade.gone());
    }
}
