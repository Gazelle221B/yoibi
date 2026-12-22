//! Recorded one-shots from the optional pak: guns, water, timber, gulls. Each is set in front of
//! the listener like a voice, and further ones are darker and wetter, as songs from other ships.
use crate::clip::Clip;
use crate::dsp::{BLOCK, Bus, Rng, Svf, ease, mix, place};
use crate::space::Ears;
use crate::stock::{POOLS, Pool, VARIANTS};
use crate::tape::Tape;
use std::f32::consts::FRAC_1_SQRT_2;

/// Sounds at once. A broadside is eight guns and as many splashes.
const VOICES: usize = 20;

struct Voice {
    clip: Option<Clip>,
    at: f64,
    gain: f32,
    pan: f32,
    wet: f32,
    live: bool,
    ears: Ears,
    haze: [Svf; 2],
    /// Low-pass applied, in Hz, or none.
    clear: Option<f32>,
}

pub struct Samples {
    stock: [[Option<Clip>; VARIANTS]; POOLS],
    last: [usize; POOLS],
    voices: [Voice; VOICES],
    /// Recent use of each pool, so that broadsides build without piling up.
    worn: [f32; POOLS],
    rest: f32,
    rng: Rng,
    rate: f32,
}

impl Samples {
    pub fn new(rate: f32) -> Self {
        Self {
            stock: Default::default(),
            last: [usize::MAX; POOLS],
            voices: std::array::from_fn(|_| Voice {
                clip: None,
                at: 0.0,
                gain: 0.0,
                pan: 0.0,
                wet: 0.0,
                live: false,
                ears: Ears::new(rate),
                haze: [Svf::new(); 2],
                clear: None,
            }),
            worn: [0.0; POOLS],
            rest: 1.0 - ease(0.09, rate / BLOCK as f32),
            rng: Rng::new(0x5a3b_1e01),
            rate,
        }
    }

    /// Keeps a take. A clip that is replaced may be freed here.
    pub fn stock(&mut self, pool: Pool, take: u8, clip: Clip) {
        if let Some(place) = self.stock[pool as usize].get_mut(take as usize) {
            *place = Some(clip);
        }
    }

    pub fn has(&self, pool: Pool) -> bool {
        self.stock[pool as usize].iter().any(Option::is_some)
    }

    /// Plays one take of `pool`, never the one before when there is a choice. `gain` is 0..1,
    /// `far` 0..1 is the distance: further is darker and wetter. False when there is none.
    pub fn fire(&mut self, pool: Pool, pan: f32, gain: f32, far: f32) -> bool {
        let takes = &self.stock[pool as usize];
        let count = takes.iter().filter(|t| t.is_some()).count();
        if count == 0 || gain <= 0.0 {
            return count > 0;
        }
        let mut pick = (self.rng.unit() * count as f32) as usize % count;
        let index = |n: usize| takes.iter().enumerate().filter(|(_, t)| t.is_some()).nth(n);
        if count > 1 && index(pick).map(|(i, _)| i) == Some(self.last[pool as usize]) {
            pick = (pick + 1) % count;
        }
        let Some((i, Some(clip))) = index(pick) else {
            return false;
        };
        let clip = clip.clone();
        self.last[pool as usize] = i;
        let worn = &mut self.worn[pool as usize];
        let level = gain / (1.0 + *worn).sqrt();
        *worn += 1.0;
        // A free voice, or else the one that will be missed least.
        let slot = (0..VOICES)
            .min_by(|a, b| {
                let rank = |v: &Voice| {
                    if v.live {
                        let left = v
                            .clip
                            .as_ref()
                            .map_or(0.0, |c| 1.0 - v.at / c.frames() as f64);
                        v.gain * left.max(0.0) as f32
                    } else {
                        -1.0
                    }
                };
                rank(&self.voices[*a]).total_cmp(&rank(&self.voices[*b]))
            })
            .unwrap_or(0);
        let distance = far.clamp(0.0, 1.0);
        let rate = self.rate;
        let voice = &mut self.voices[slot];
        voice.ears.face(pan);
        voice.haze = [Svf::new(); 2];
        voice.clear = (distance > 0.08)
            .then(|| (16_000.0 * (1.0 - distance).powf(1.6) + 900.0).min(0.42 * rate));
        if let Some(clear) = voice.clear {
            for (haze, spread) in voice.haze.iter_mut().zip([0.94, 1.08]) {
                haze.tune(clear * spread, 0.62, rate);
            }
        }
        voice.clip = Some(clip);
        voice.at = 0.0;
        voice.gain = level;
        voice.pan = pan;
        voice.wet = mix(0.10, 0.6, distance);
        voice.live = true;
        true
    }

    pub fn render(&mut self, tape: &Tape, dry: &mut Bus, send: &mut Bus) {
        for w in &mut self.worn {
            *w *= self.rest;
        }
        let mut part = Bus::new();
        for voice in self.voices.iter_mut().filter(|v| v.live) {
            let Some(clip) = &voice.clip else {
                voice.live = false;
                continue;
            };
            tape.read(clip, &mut voice.at, &mut part);
            voice.live = voice.at < clip.frames() as f64;
            if clip.stereo() {
                // Thunder fills the sky: it keeps its own width and leans only a little.
                let (l, r) = place(voice.pan * 0.5);
                let (l, r) = (l * std::f32::consts::SQRT_2, r * std::f32::consts::SQRT_2);
                for i in 0..BLOCK {
                    let (a, b) = (part.l[i] * voice.gain * l, part.r[i] * voice.gain * r);
                    let (a, b) = match voice.clear {
                        Some(_) => (voice.haze[0].low(a), voice.haze[1].low(b)),
                        None => (a, b),
                    };
                    dry.l[i] += a;
                    dry.r[i] += b;
                    send.l[i] += a * voice.wet;
                    send.r[i] += b * voice.wet;
                }
                continue;
            }
            let mut x = [0.0; BLOCK];
            for (i, x) in x.iter_mut().enumerate() {
                let both = (part.l[i] + part.r[i]) * FRAC_1_SQRT_2 * voice.gain;
                *x = match voice.clear {
                    Some(_) => {
                        let [first, second] = &mut voice.haze;
                        second.low(first.low(both))
                    }
                    None => both,
                };
            }
            voice.ears.render(&x, voice.wet, dry, send);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(level: i16, frames: usize) -> Clip {
        Clip::from_pcm(&vec![level; frames], false).unwrap()
    }
    fn loudness(samples: &mut Samples, tape: &Tape, blocks: usize) -> f32 {
        (0..blocks)
            .map(|_| {
                let (mut dry, mut send) = (Bus::new(), Bus::new());
                samples.render(tape, &mut dry, &mut send);
                dry.l.iter().chain(&dry.r).map(|x| x * x).sum::<f32>()
            })
            .sum()
    }

    #[test]
    fn nothing_plays_without_its_recording() {
        let tape = Tape::new(48_000.0);
        let mut samples = Samples::new(48_000.0);
        assert!(!samples.fire(Pool::Cannon, 0.0, 1.0, 0.0));
        samples.stock(Pool::Cannon, 3, clip(9000, 4800));
        assert!(samples.has(Pool::Cannon) && !samples.has(Pool::Splash));
        assert!(samples.fire(Pool::Cannon, 0.3, 1.0, 0.0));
        assert!(loudness(&mut samples, &tape, 100) > 1.0);
        // It ends by itself.
        assert_eq!(loudness(&mut samples, &tape, 10), 0.0);
        // Takes beyond the pool are ignored.
        samples.stock(Pool::Splash, VARIANTS as u8, clip(1, 10));
        assert!(!samples.has(Pool::Splash));
    }

    #[test]
    fn takes_do_not_repeat_and_far_ones_are_softer() {
        let tape = Tape::new(44_100.0);
        let mut samples = Samples::new(44_100.0);
        for take in 0..3 {
            samples.stock(Pool::Splash, take, clip(1000 * (take as i16 + 1), 9600));
        }
        let mut before = usize::MAX;
        for _ in 0..40 {
            samples.fire(Pool::Splash, 0.0, 1.0, 0.0);
            let now = samples.last[Pool::Splash as usize];
            assert_ne!(now, before);
            before = now;
        }
        let mut near = Samples::new(44_100.0);
        let mut far = Samples::new(44_100.0);
        for s in [&mut near, &mut far] {
            s.stock(Pool::Hit, 0, clip(8000, 9600));
        }
        near.fire(Pool::Hit, -0.5, 1.0, 0.0);
        far.fire(Pool::Hit, -0.5, 0.2, 0.8);
        let (a, b) = (
            loudness(&mut near, &tape, 60),
            loudness(&mut far, &tape, 60),
        );
        assert!(b < a * 0.1, "{a} {b}");
    }

    #[test]
    fn a_flood_of_shots_stays_within_the_voices() {
        let tape = Tape::new(48_000.0);
        let mut samples = Samples::new(48_000.0);
        samples.stock(Pool::Cannon, 0, clip(5000, 48_000));
        for _ in 0..100 {
            samples.fire(Pool::Cannon, 0.0, 1.0, 0.0);
        }
        assert_eq!(samples.voices.iter().filter(|v| v.live).count(), VOICES);
        let heard = loudness(&mut samples, &tape, 10);
        assert!(heard.is_finite() && heard > 0.0);
    }
}
