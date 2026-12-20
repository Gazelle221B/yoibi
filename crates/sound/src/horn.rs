//! Brass fog horns. A ship's tag decides how hers is built and how it is blown, so a crew can
//! learn to tell a friend by ear, and the chart can draw the same call without hearing it.
//!
//! Each horn is three bells on one air line. The physics kept here are the ones the ear checks:
//! the partials of a blown bell are locked to exact multiples; harder blowing adds treble faster
//! than loudness; a bell radiates poorly below its own cutoff; and pitch follows pressure, rising
//! into the note and sagging out of it. Long bores disperse, which spreads the partials' phases
//! along a parabola and turns a buzz into a round tone.
use crate::dsp::{BLOCK, Bus, Rng, Svf, ease, hz, mix, noise_scale, sine, smooth};
use crate::space::Ears;
use crate::tape::Fade;

/// Every call is over after this many seconds, its echo aside.
pub const HORN_SECONDS: f32 = 3.6;

const BELLS: usize = 3;
const PARTIALS: usize = 16;
const ALL: usize = BELLS * PARTIALS;
const LANES: usize = 8;

/// Keys that live within the score's own mode, from D2 to E3.
const ROOTS: [f32; 8] = [38.0, 40.0, 42.0, 43.0, 45.0, 47.0, 50.0, 52.0];
/// The upper bells above the root, in whole-number ratios and open enough for the deep ones.
const CHORDS: [[f32; 2]; 8] = [
    [3.0 / 2.0, 2.0],
    [3.0 / 2.0, 5.0 / 2.0],
    [2.0, 3.0],
    [4.0 / 3.0, 2.0],
    [2.0, 5.0 / 2.0],
    [3.0 / 2.0, 9.0 / 4.0],
    [2.0, 12.0 / 5.0],
    [5.0 / 3.0, 5.0 / 2.0],
];

/// How the valve is worked. Blasts are (start, length) in seconds.
struct Custom {
    blasts: &'static [(f32, f32)],
    /// Pitch ratio before and after the sweep, and the seconds in which it happens.
    sweep: (f32, f32),
    over: (f32, f32),
}
const CUSTOMS: [Custom; 8] = [
    // One long blast.
    Custom {
        blasts: &[(0.0, 1.9)],
        sweep: (1.0, 1.0),
        over: (0.0, 1.0),
    },
    Custom {
        blasts: &[(0.0, 0.26), (0.82, 1.4)],
        sweep: (1.0, 1.0),
        over: (0.0, 1.0),
    },
    Custom {
        blasts: &[(0.0, 1.25), (1.95, 0.28)],
        sweep: (1.0, 1.0),
        over: (0.0, 1.0),
    },
    // The diaphone: its piston slows as the air runs out, and the note drops by a fourth.
    Custom {
        blasts: &[(0.0, 1.95)],
        sweep: (1.0, 0.75),
        over: (1.50, 1.64),
    },
    // Warmed up from a whole tone below.
    Custom {
        blasts: &[(0.0, 1.85)],
        sweep: (8.0 / 9.0, 1.0),
        over: (0.42, 0.86),
    },
    Custom {
        blasts: &[(0.0, 0.22), (0.62, 0.22), (1.24, 1.05)],
        sweep: (1.0, 1.0),
        over: (0.0, 1.0),
    },
    Custom {
        blasts: &[(0.0, 0.72), (1.32, 0.72)],
        sweep: (1.0, 1.0),
        over: (0.0, 1.0),
    },
    // Pushed up a tone at the end, like a question.
    Custom {
        blasts: &[(0.0, 1.85)],
        sweep: (1.0, 9.0 / 8.0),
        over: (1.18, 1.40),
    },
];

#[derive(Clone, Copy)]
struct Bell {
    hz: f32,
    level: f32,
    lag: f32,
}

/// Everything that a tag decides.
#[derive(Clone, Copy)]
struct Build {
    custom: usize,
    bells: [Bell; BELLS],
    /// Stretches the custom in time.
    tempo: f32,
    attack: f32,
    release: f32,
    /// How far pitch falls short when the pressure does.
    scoop: f32,
    /// Trembles per second in the air supply.
    flutter: f32,
    /// How much treble full pressure brings out.
    brass: f32,
    /// Below this frequency the bell keeps its sound to itself.
    mouth: f32,
    /// Turns of phase per squared partial number.
    curl: f32,
    norm: f32,
}

/// Pitch of each bell and level of each partial at one moment.
struct Moment {
    hz: [f32; BELLS],
    level: [[f32; PARTIALS]; BELLS],
    pressure: f32,
}

impl Build {
    fn new(tag: u32) -> Self {
        // Neighbouring tags must not lead to neighbouring horns.
        let mut h = tag ^ 0x5ea1_0a7e;
        h = (h ^ (h >> 16)).wrapping_mul(0x85eb_ca6b);
        h = (h ^ (h >> 13)).wrapping_mul(0xc2b2_ae35);
        let mut rng = Rng::new(h ^ (h >> 16));
        rng.next();
        let mut pick = |count: usize| (rng.next() >> 8) as usize % count;
        let (root, chord, custom) = (pick(8), pick(8), pick(CUSTOMS.len()));
        let root = hz(ROOTS[root]);
        let [second, third] = CHORDS[chord];
        // The bells speak in turn, upwards or downwards.
        let stagger = rng.range(0.0, 0.10);
        let down = rng.chance(0.5);
        let bells = std::array::from_fn(|i| Bell {
            // No two bells are filed to the same true pitch. This is the slow beat of the chord.
            hz: root * [1.0, second, third][i] * (1.0 + rng.range(-0.0022, 0.0022)),
            level: [1.0, 0.84, 0.68][i] * rng.range(0.66, 1.34),
            lag: stagger * if down { BELLS - 1 - i } else { i } as f32,
        });
        let mut build = Self {
            custom,
            bells,
            tempo: rng.range(0.86, 1.10),
            attack: rng.range(0.10, 0.18),
            release: rng.range(0.32, 0.46),
            scoop: rng.range(0.025, 0.06),
            flutter: rng.range(4.2, 6.8),
            brass: rng.range(0.80, 1.10),
            mouth: rng.range(260.0, 720.0),
            curl: rng.range(0.018, 0.05) * if rng.chance(0.5) { 1.0 } else { -1.0 },
            norm: 1.0,
        };
        // Equal loudness for every ship: the ear favours treble, about as the BS.1770 shelf does.
        let mut power = 0.0;
        for bell in bells {
            for (n, level) in build.partials(&bell, bell.hz, 1.0).into_iter().enumerate() {
                let x = (bell.hz * (n + 1) as f32 / 1500.0).powi(2);
                power += 0.5 * level * level * (1.0 + 1.5 * x / (1.0 + x));
            }
        }
        build.norm = 1.0 / power.max(1.0e-9).sqrt();
        build
    }

    /// Air pressure at the bells, 0..1, `t` seconds after the valve opens.
    fn pressure(&self, t: f32) -> f32 {
        let blown = CUSTOMS[self.custom]
            .blasts
            .iter()
            .map(|(start, length)| {
                let t = t - start * self.tempo;
                let full = self.attack + length * self.tempo;
                smooth(0.0, self.attack, t) * (1.0 - smooth(full, full + self.release, t))
            })
            .fold(0.0, f32::max);
        blown * (1.0 - 0.035 * (1.0 + sine(t * self.flutter)))
    }

    fn partials(&self, bell: &Bell, hz: f32, pressure: f32) -> [f32; PARTIALS] {
        let fall = 0.36 + 0.44 * pressure * self.brass;
        let mut source = self.norm * bell.level * pressure;
        std::array::from_fn(|n| {
            let x = hz * (n + 1) as f32 / self.mouth;
            let level = source * x / (1.0 + x * x).sqrt();
            source *= fall;
            level
        })
    }

    fn at(&self, t: f32) -> Moment {
        let Custom { sweep, over, .. } = &CUSTOMS[self.custom];
        let pressure = self.bells.map(|bell| self.pressure(t - bell.lag));
        let hz = std::array::from_fn(|i| {
            let bell = &self.bells[i];
            let t = (t - bell.lag) / self.tempo;
            let slack = 1.0 - pressure[i];
            bell.hz
                * mix(sweep.0, sweep.1, smooth(over.0, over.1, t))
                * (1.0 - self.scoop * slack * slack)
        });
        Moment {
            hz,
            level: std::array::from_fn(|i| self.partials(&self.bells[i], hz[i], pressure[i])),
            pressure: pressure.into_iter().fold(0.0, f32::max),
        }
    }
}

/// Lowest band of [`horn_profile`] and the octaves from one to the next.
const LOWEST: f32 = 65.0;
const SPACING: f32 = 0.4;
/// Levels this far below the fullest tone are drawn as nothing.
const DEPTH: f32 = 44.0;

/// Centre frequency in Hz of one band of [`horn_profile`]: 65 Hz, then 0.4 octaves a step, up to
/// 4.2 kHz at band 15.
pub fn horn_band(band: usize) -> f32 {
    LOWEST * (band as f32 * SPACING).exp2()
}

/// The column of a horn's spectrogram `seconds` after its call begins.
///
/// Sixteen bands from low to high, see [`horn_band`]. Each is 0..1 on a decibel scale, where 0 is
/// 44 dB below the fullest tone. This is computed from the same model that
/// [`Mixer::horn`](crate::Mixer::horn) plays, so the picture is the sound. It is pure and costs a
/// few microseconds: draw a whole call by sampling 0 to [`HORN_SECONDS`]. Outside of that range
/// every band is 0.
pub fn horn_profile(tag: u32, seconds: f32) -> [f32; 16] {
    if !(0.0..HORN_SECONDS).contains(&seconds) {
        return [0.0; 16];
    }
    let now = Build::new(tag).at(seconds);
    let mut power = [0.0f32; 16];
    for (hz, levels) in now.hz.iter().zip(&now.level) {
        for (n, level) in levels.iter().enumerate() {
            // A partial between two bands lights both, so sweeps glide instead of jumping.
            let place = (hz * (n + 1) as f32 / LOWEST).log2() / SPACING;
            let near = place.round() as i32;
            for band in (near - 1).max(0)..=(near + 1).min(15) {
                let off = place - band as f32;
                power[band as usize] += 0.5 * level * level * (-3.0 * off * off).exp();
            }
        }
    }
    power.map(|p| (1.0 + 10.0 * (p.max(1.0e-12) * 1.6).log10() / DEPTH).clamp(0.0, 1.0))
}

struct Voice {
    tag: u32,
    live: bool,
    build: Build,
    age: usize,
    fade: Fade,
    phase: [f32; BELLS],
    level: [f32; ALL],
    air: Svf,
    rng: Rng,
    ears: Ears,
    gain: f32,
}

/// Four ships may call at once. The fifth place lets one be cut short without a click.
pub struct Horns {
    voices: [Voice; 5],
    pressure: f32,
    grain: f32,
    rate: f32,
}
impl Horns {
    pub fn new(rate: f32) -> Self {
        Self {
            voices: std::array::from_fn(|_| Voice {
                tag: 0,
                live: false,
                build: Build::new(0),
                age: 0,
                fade: Fade::at(0.0),
                phase: [0.0; BELLS],
                level: [0.0; ALL],
                air: Svf::new(),
                rng: Rng::new(1),
                ears: Ears::new(rate),
                gain: 0.0,
            }),
            pressure: 0.0,
            grain: noise_scale(rate),
            rate,
        }
    }

    pub fn blow(&mut self, tag: u32, pan: f32, gain: f32) {
        if gain == 0.0 {
            return;
        }
        let block_rate = self.rate / BLOCK as f32;
        let just = (0.2 * self.rate) as usize;
        for voice in self.voices.iter_mut().filter(|v| v.live && v.tag == tag) {
            // One press may be reported twice. A later one starts the call over.
            if voice.age < just && !voice.fade.leaving() {
                voice.ears.turn(pan);
                return;
            }
            voice.fade.settle(0.0, 0.08, block_rate);
        }
        if self.voices.iter().filter(|v| v.live).count() == self.voices.len() - 1
            && let Some(oldest) = self
                .voices
                .iter_mut()
                .filter(|v| v.live && !v.fade.leaving())
                .max_by_key(|v| v.age)
        {
            oldest.fade.go(0.0, 0.08, block_rate);
        }
        let Some(voice) = self.voices.iter_mut().min_by(|a, b| {
            let heard = |v: &Voice| (v.live, v.fade.gain().end());
            heard(a)
                .partial_cmp(&heard(b))
                .unwrap_or(std::cmp::Ordering::Equal)
        }) else {
            return;
        };
        voice.tag = tag;
        voice.live = true;
        voice.build = Build::new(tag);
        voice.age = 0;
        voice.fade = Fade::at(1.0);
        voice.phase = [0.0; BELLS];
        voice.level = [0.0; ALL];
        voice.air = Svf::new();
        voice.rng = Rng::new(tag ^ 0x00f0_6b07);
        voice.ears.face(pan);
        voice.gain = gain;
    }

    /// Air now flowing through the loudest horn, 0..1.
    pub fn pressure(&self) -> f32 {
        self.pressure
    }

    pub fn render(&mut self, dry: &mut Bus, send: &mut Bus) {
        self.pressure = 0.0;
        for voice in self.voices.iter_mut().filter(|voice| voice.live) {
            let pressure = voice.render(self.rate, self.grain, dry, send);
            self.pressure = self.pressure.max(pressure);
        }
    }
}

impl Voice {
    fn render(&mut self, rate: f32, grain: f32, dry: &mut Bus, send: &mut Bus) -> f32 {
        self.age += BLOCK;
        let t = self.age as f32 / rate;
        let now = self.build.at(t);
        let mut x = [0.0f32; BLOCK];
        self.reeds(&now, rate, &mut x);

        // Air hisses past the reed, most of all before the note has settled.
        let breath = now.pressure * mix(0.16, 0.05, smooth(0.05, 0.45, t)) * grain;
        let tone = now.hz[0] * 7.0;
        self.air.tune(tone, 0.9, rate);
        self.fade.step();
        for (i, x) in x.iter_mut().enumerate() {
            *x += self.air.band(self.rng.noise()) * breath;
            *x *= self.fade.gain().at(i) * self.gain * 0.21;
        }
        self.ears.render(&x, 0.5, dry, send);
        self.live = t < HORN_SECONDS && !self.fade.gone();
        now.pressure * self.fade.gain().end() * self.gain
    }

    /// Adds all partials. Each turns as a pair of numbers, eight at a time, and is set back on its
    /// true phase with every block, so nothing drifts.
    fn reeds(&mut self, now: &Moment, rate: f32, x: &mut [f32; BLOCK]) {
        let (mut sin, mut cos) = ([0.0f32; ALL], [0.0f32; ALL]);
        let (mut turn, mut lean) = ([0.0f32; ALL], [0.0f32; ALL]);
        let mut slope = [0.0f32; ALL];
        for bell in 0..BELLS {
            let step = now.hz[bell] / rate;
            for n in 0..PARTIALS {
                let k = bell * PARTIALS + n;
                let order = (n + 1) as f32;
                let phase = self.phase[bell] * order + self.build.curl * order * order;
                (sin[k], cos[k]) = (sine(phase), sine(phase + 0.25));
                (turn[k], lean[k]) = (sine(step * order), sine(step * order + 0.25));
                // Distance takes the treble, and no device is asked for more than it can carry.
                let far = 1.0 / (1.0 + (1.0 - self.gain) * now.hz[bell] * order / 900.0);
                let aim = if step * order < 0.45 {
                    now.level[bell][n] * far
                } else {
                    0.0
                };
                slope[k] = (aim - self.level[k]) / BLOCK as f32;
            }
            self.phase[bell] = (self.phase[bell] + step * BLOCK as f32).fract();
        }
        let [sin, cos] = [&mut sin, &mut cos].map(|v| v.as_chunks_mut::<LANES>().0);
        let [turn, lean, slope] = [&turn, &lean, &slope].map(|v| v.as_chunks::<LANES>().0);
        let level = self.level.as_chunks_mut::<LANES>().0;
        for group in 0..ALL / LANES {
            let (sin, cos, level) = (&mut sin[group], &mut cos[group], &mut level[group]);
            let (turn, lean, slope) = (&turn[group], &lean[group], &slope[group]);
            for x in x.iter_mut() {
                let mut sum = 0.0;
                for k in 0..LANES {
                    level[k] += slope[k];
                    let (s, c) = (sin[k], cos[k]);
                    sum += s * level[k];
                    sin[k] = s * lean[k] + c * turn[k];
                    cos[k] = c * lean[k] - s * turn[k];
                }
                *x += sum;
            }
        }
    }
}

/// How fast the rest of the mix makes way for a horn, and comes back.
pub fn yielding(now: f32, pressure: f32, block_rate: f32) -> f32 {
    let time = if pressure > now { 0.12 } else { 0.5 };
    let next = now + (pressure - now) * ease(time, block_rate);
    if next < 1.0e-4 { 0.0 } else { next }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    /// One horn straight ahead without its echo, left ear.
    fn call(tag: u32, rate: f32) -> Vec<f32> {
        let mut horns = Horns::new(rate);
        horns.blow(tag, 0.0, 1.0);
        let mut out = Vec::new();
        for _ in 0..(HORN_SECONDS * 1.05 * rate) as usize / BLOCK {
            let mut dry = Bus::new();
            horns.render(&mut dry, &mut Bus::new());
            out.extend(dry.l);
        }
        assert!(horns.voices.iter().all(|v| !v.live));
        out
    }
    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }
    fn picture(tag: u32) -> Vec<f32> {
        (0..72)
            .flat_map(|i| horn_profile(tag, i as f32 * 0.05))
            .collect()
    }

    /// Power near each band, weighed as the profile does it but measured from the sound.
    fn measure(x: &[f32]) -> [f32; 16] {
        let n = x.len();
        let mut power = [0.0f32; 16];
        for k in (40.0 * n as f32 / RATE) as usize..(6000.0 * n as f32 / RATE) as usize {
            let hz = k as f32 * RATE / n as f32;
            let (mut re, mut im) = (0.0f64, 0.0f64);
            for (i, v) in x.iter().enumerate() {
                let window = (std::f64::consts::PI * (i as f64 + 0.5) / n as f64)
                    .sin()
                    .powi(2);
                let (s, c) = (std::f64::consts::TAU * ((i * k) % n) as f64 / n as f64).sin_cos();
                re += *v as f64 * window * c;
                im += *v as f64 * window * s;
            }
            let place = (hz / LOWEST).log2() / SPACING;
            for (band, power) in power.iter_mut().enumerate() {
                let off = place - band as f32;
                if off.abs() < 1.5 {
                    *power += (re * re + im * im) as f32 * (-3.0 * off * off).exp();
                }
            }
        }
        power
    }

    #[test]
    fn the_picture_is_the_sound() {
        for tag in [1, 2, 77, 4_000_000_000] {
            let x = call(tag, RATE);
            let (mut drawn, mut heard) = (Vec::new(), Vec::new());
            for i in 0..12 {
                let t = 0.12 + i as f32 * 0.2;
                let from = (t * RATE) as usize - 1200;
                let power = measure(&x[from..from + 2400]);
                drawn.extend(horn_profile(tag, t));
                heard.extend(power.map(|p| 10.0 * p.max(1.0e-9).log10()));
            }
            // One common scale: the loudest measured band meets the loudest drawn one.
            let top = heard.iter().copied().fold(f32::MIN, f32::max);
            let high = drawn.iter().copied().fold(0.0, f32::max);
            let heard: Vec<f32> = heard
                .iter()
                .map(|db| (high + (db - top) / DEPTH).clamp(0.0, 1.0))
                .collect();
            let n = drawn.len() as f32;
            let (a, b) = (drawn.iter().sum::<f32>() / n, heard.iter().sum::<f32>() / n);
            let (mut ab, mut aa, mut bb, mut apart) = (0.0, 0.0, 0.0, 0.0);
            for (x, y) in drawn.iter().zip(&heard) {
                ab += (x - a) * (y - b);
                aa += (x - a) * (x - a);
                bb += (y - b) * (y - b);
                apart += (x - y).abs() / n;
            }
            let alike = ab / (aa * bb).sqrt();
            println!("tag {tag}: picture and sound correlate {alike:.3}, differ by {apart:.3}");
            assert!(alike > 0.93 && apart < 0.1, "{tag}: {alike} {apart}");
            assert!(high > 0.8, "{high}");
        }
    }

    #[test]
    fn every_ship_has_its_own_voice_at_the_same_loudness() {
        let pictures: Vec<Vec<f32>> = (1..=96).map(picture).collect();
        let mut closest = (f32::MAX, 0, 0);
        let mut sum = 0.0;
        for (i, a) in pictures.iter().enumerate() {
            for (j, b) in pictures.iter().enumerate().skip(i + 1) {
                let apart = a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum::<f32>()
                    / a.iter().zip(b).map(|(x, y)| x.max(*y)).sum::<f32>();
                sum += apart;
                if apart < closest.0 {
                    closest = (apart, i + 1, j + 1);
                }
            }
        }
        let mean = sum / (96.0 * 95.0 / 2.0);
        println!("96 ships: {mean:.2} apart on average, closest {closest:.2?}");
        assert!(closest.0 > 0.045 && mean > 0.3, "{mean} {closest:?}");

        let (mut least, mut most, mut peak) = (f32::MAX, 0.0f32, 0.0f32);
        for tag in 0..48 {
            let x = call(tag, RATE);
            assert!(x.iter().all(|v| v.is_finite()));
            let loudest = x.chunks(9600).map(rms).fold(0.0, f32::max);
            least = least.min(loudest);
            most = most.max(loudest);
            peak = peak.max(x.iter().fold(0.0, |a, v| a.max(v.abs())));
        }
        println!("level {least:.3} to {most:.3}, highest peak {peak:.2}");
        assert!(most / least < 1.5, "{least} {most}");
        assert!(peak < 0.72, "{peak}");
    }

    #[test]
    fn calls_begin_and_end_in_silence_without_a_seam() {
        for tag in 0..24 {
            let x = call(tag, RATE);
            assert!(x[..48].iter().all(|v| v.abs() < 3.0e-3), "{tag}");
            let end = (HORN_SECONDS * RATE) as usize;
            assert!(x[end - 480..].iter().all(|v| v.abs() < 1.0e-5), "{tag}");
            // Partials reach 8 kHz at most, so the second difference stays small.
            let bend = x
                .windows(3)
                .map(|w| (w[2] - 2.0 * w[1] + w[0]).abs())
                .fold(0.0, f32::max);
            assert!(bend < 0.08, "{tag}: {bend}");
        }
    }

    #[test]
    fn harder_blowing_is_brighter_and_pitch_follows_pressure() {
        for tag in 0..64 {
            let build = Build::new(tag);
            let bell = &build.bells[0];
            let bright = |p: f32| {
                let x = build.partials(bell, bell.hz, p);
                let centre: f32 = x.iter().enumerate().map(|(n, a)| n as f32 * a).sum();
                centre / x.iter().sum::<f32>()
            };
            assert!(bright(1.0) > bright(0.5) * 1.15 && bright(0.5) > bright(0.2));
            let (early, full) = (
                build.at(bell.lag + 0.02).hz[0],
                build.at(bell.lag + build.attack * 1.2).hz[0],
            );
            assert!(early < full * 0.985, "{tag}: {early} {full}");
        }
    }

    #[test]
    fn a_horn_is_the_same_horn_at_any_rate() {
        let usual = rms(&call(9, RATE));
        for rate in [22_050.0, 44_100.0, 96_000.0, 192_000.0] {
            let here = rms(&call(9, rate));
            assert!((here / usual - 1.0).abs() < 0.06, "{rate}: {here} {usual}");
        }
        assert!(rms(&call(9, 8_000.0)) > usual * 0.5);
    }

    #[test]
    fn profiles_are_bounded_for_any_question() {
        for seconds in [f32::NAN, -0.1, HORN_SECONDS, f32::INFINITY] {
            assert_eq!(horn_profile(3, seconds), [0.0; 16]);
        }
        for tag in [0, 1, u32::MAX] {
            assert!(picture(tag).iter().all(|v| (0.0..=1.0).contains(v)));
            assert_eq!(horn_profile(tag, 1.0), horn_profile(tag, 1.0));
        }
        assert!((horn_band(0) - 65.0).abs() < 0.01 && (horn_band(15) - 4160.0).abs() < 1.0);
    }

    #[test]
    fn a_crowded_harbour_keeps_its_places() {
        let mut horns = Horns::new(RATE);
        let (mut last, mut jump) = (0.0f32, 0.0f32);
        for block in 0..6000 {
            if block % 90 == 0 {
                horns.blow((block / 90 % 7) as u32, 0.0, 1.0);
                horns.blow((block / 90 % 7) as u32, 0.1, 1.0);
            }
            assert!(horns.voices.iter().filter(|v| v.live).count() <= 5);
            let mut dry = Bus::new();
            horns.render(&mut dry, &mut Bus::new());
            for x in dry.l {
                jump = jump.max((x - last).abs());
                last = x;
            }
        }
        assert!(jump < 0.35, "{jump}");
        assert!(horns.pressure() > 0.5);
    }
}
