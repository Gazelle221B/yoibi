//! Layered one-shot events: drums, wood, water, iron, glass and fire are all scored as grains.
use crate::dsp::{BLOCK, Bus, HUSH, Rng, Svf, fall, noise_scale, place, sine, soft, wrap};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Sine with optional phase modulation.
    Tone,
    Low,
    Band,
    High,
    /// Stick-slip pulses through a wooden body.
    Creak,
}

/// The score of one layer. Times are seconds, frequencies Hz.
#[derive(Clone, Copy, Debug)]
pub struct Grain {
    source: Source,
    f0: f32,
    f1: f32,
    glide: f32,
    q: f32,
    body: f32,
    wait: f32,
    attack: f32,
    hold: f32,
    decay: f32,
    pub gain: f32,
    pub pan: f32,
    send: f32,
    drive: f32,
    index: f32,
    ratio: f32,
    flutter_rate: f32,
    flutter: f32,
}
impl Grain {
    const fn base(source: Source, f0: f32, f1: f32, glide: f32, q: f32) -> Self {
        Self {
            source,
            f0,
            f1,
            glide,
            q,
            body: 400.0,
            wait: 0.0,
            attack: 0.001,
            hold: 0.0,
            decay: 0.3,
            gain: 1.0,
            pan: 0.0,
            send: 0.1,
            drive: 0.0,
            index: 0.0,
            ratio: 1.0,
            flutter_rate: 0.0,
            flutter: 0.0,
        }
    }
    /// A sine that slides from `f0` towards `f1` with time constant `glide`.
    pub const fn tone(f0: f32, f1: f32, glide: f32) -> Self {
        Self::base(Source::Tone, f0, f1, glide, 1.0)
    }
    /// A steady partial.
    pub const fn partial(freq: f32) -> Self {
        Self::tone(freq, freq, 1.0)
    }
    pub const fn noise(source: Source, f0: f32, f1: f32, glide: f32, q: f32) -> Self {
        Self::base(source, f0, f1, glide, q)
    }
    /// `f0`/`f1` are slips per second, `body` the main resonance of the timber.
    pub const fn creak(f0: f32, f1: f32, glide: f32, body: f32) -> Self {
        let mut g = Self::base(Source::Creak, f0, f1, glide, 9.0);
        g.body = body;
        g
    }
    /// Attack and hold, then a fall of 60 dB in `decay` seconds.
    pub const fn env(mut self, attack: f32, hold: f32, decay: f32) -> Self {
        self.attack = attack;
        self.hold = hold;
        self.decay = decay;
        self
    }
    pub const fn gain(mut self, gain: f32) -> Self {
        self.gain = gain;
        self
    }
    pub const fn after(mut self, seconds: f32) -> Self {
        self.wait = seconds;
        self
    }
    pub const fn side(mut self, pan: f32) -> Self {
        self.pan = pan;
        self
    }
    /// Amount sent to the shared space.
    pub const fn wet(mut self, send: f32) -> Self {
        self.send = send;
        self
    }
    pub const fn drive(mut self, drive: f32) -> Self {
        self.drive = drive;
        self
    }
    pub const fn bend(mut self, index: f32, ratio: f32) -> Self {
        self.index = index;
        self.ratio = ratio;
        self
    }
    /// Irregular tremor, `rate` random points per second.
    pub const fn flutter(mut self, rate: f32, depth: f32) -> Self {
        self.flutter_rate = rate;
        self.flutter = depth;
        self
    }
}

#[derive(Clone, Copy)]
struct Voice {
    score: Grain,
    live: bool,
    wait: usize,
    age: usize,
    attack: usize,
    hold: usize,
    env: f32,
    env_fall: f32,
    slide: f32,
    slide_fall: f32,
    phase: f32,
    side: f32,
    f1: Svf,
    f2: Svf,
    level: f32,
    left: f32,
    right: f32,
    tremor: f32,
    tremor_a: f32,
    tremor_b: f32,
    last: f32,
}

/// A fixed pool of voices with click-free stealing.
pub struct Bank {
    voices: Vec<Voice>,
    rng: Rng,
    rate: f32,
    tail: [f32; 2],
    tail_fall: f32,
}
impl Bank {
    pub fn new(size: usize, seed: u32, rate: f32) -> Self {
        let idle = Voice {
            score: Grain::partial(100.0),
            live: false,
            wait: 0,
            age: 0,
            attack: 1,
            hold: 0,
            env: 0.0,
            env_fall: 0.0,
            slide: 0.0,
            slide_fall: 0.0,
            phase: 0.0,
            side: 0.0,
            f1: Svf::new(),
            f2: Svf::new(),
            level: 0.0,
            left: 0.0,
            right: 0.0,
            tremor: 0.0,
            tremor_a: 0.0,
            tremor_b: 0.0,
            last: 0.0,
        };
        Self {
            voices: vec![idle; size],
            rng: Rng::new(seed),
            rate,
            tail: [0.0; 2],
            tail_fall: fall(0.02, rate),
        }
    }

    pub fn add(&mut self, score: Grain) {
        if score.gain <= 1.0e-5 {
            return;
        }
        let rate = self.rate;
        // Prefer a free voice, else the least audible one. Voices still waiting count as half loud.
        let mut slot = 0;
        let mut least = f32::MAX;
        for (i, v) in self.voices.iter().enumerate() {
            if !v.live {
                slot = i;
                break;
            }
            let heard = if v.age == 0 { 0.5 } else { v.env } * v.score.gain;
            if heard < least {
                least = heard;
                slot = i;
            }
        }
        let v = &mut self.voices[slot];
        if v.live {
            self.tail[0] += v.last * v.left;
            self.tail[1] += v.last * v.right;
        }
        // Bring every noise band to a similar loudness whatever its width, at any sample rate.
        let centre = (score.f0.max(20.0) * score.f1.max(20.0)).sqrt();
        let level = match score.source {
            Source::Tone => 1.0,
            Source::Low => (9000.0 / (centre * 1.57)).clamp(0.5, 160.0).sqrt() * noise_scale(rate),
            Source::Band => {
                (9000.0 / (centre * 1.57 / score.q.max(0.3)))
                    .clamp(0.5, 160.0)
                    .sqrt()
                    * noise_scale(rate)
            }
            Source::High => 1.1,
            Source::Creak => 3.4 * (rate / 48_000.0),
        };
        let (left, right) = place(score.pan);
        *v = Voice {
            live: true,
            wait: (score.wait.max(0.0) * rate) as usize,
            age: 0,
            attack: ((score.attack * rate) as usize).max(8),
            hold: ((score.attack + score.hold) * rate) as usize,
            env: 0.0,
            env_fall: fall(score.decay, rate),
            slide: score.f0 - score.f1,
            slide_fall: (-1.0 / (score.glide.max(1.0e-4) * rate)).exp(),
            phase: 0.0,
            side: 0.0,
            f1: Svf::at(score.body, score.q, rate),
            f2: Svf::at(score.body * 2.37, score.q * 0.8, rate),
            level,
            left,
            right,
            tremor: 0.0,
            tremor_a: self.rng.unit() * 0.4,
            tremor_b: self.rng.unit(),
            last: 0.0,
            score,
        };
    }

    pub fn render(&mut self, dry: &mut Bus, send: &mut Bus) {
        for i in 0..BLOCK {
            dry.l[i] += self.tail[0];
            dry.r[i] += self.tail[1];
            self.tail[0] *= self.tail_fall;
            self.tail[1] *= self.tail_fall;
        }
        for t in &mut self.tail {
            if t.abs() < 1.0e-7 {
                *t = 0.0;
            }
        }
        let rate = self.rate;
        let rng = &mut self.rng;
        for v in self.voices.iter_mut().filter(|v| v.live) {
            if v.wait >= BLOCK {
                v.wait -= BLOCK;
                continue;
            }
            let start = std::mem::take(&mut v.wait);
            v.run(start, rate, rng, dry, send);
        }
    }

    #[cfg(test)]
    pub fn idle(&self) -> bool {
        self.voices.iter().all(|v| !v.live)
    }
}

impl Voice {
    fn run(&mut self, start: usize, rate: f32, rng: &mut Rng, dry: &mut Bus, send: &mut Bus) {
        let s = self.score;
        let inv = 1.0 / rate;
        if matches!(s.source, Source::Low | Source::Band | Source::High) {
            self.f1.tune(s.f1 + self.slide, s.q, rate);
        }
        let tremor_step = s.flutter_rate * inv;
        for i in start..BLOCK {
            if self.age < self.attack {
                self.env = (self.age + 1) as f32 / self.attack as f32;
            } else if self.age > self.hold {
                self.env *= self.env_fall;
            }
            self.age += 1;
            self.slide *= self.slide_fall;
            let freq = s.f1 + self.slide;
            let mut x = match s.source {
                Source::Tone => {
                    self.phase = wrap(self.phase + freq * inv);
                    if s.index > 0.0 {
                        self.side = wrap(self.side + freq * s.ratio * inv);
                        sine(self.phase + s.index * self.env * sine(self.side))
                    } else {
                        sine(self.phase)
                    }
                }
                Source::Low => self.f1.low(rng.noise()),
                Source::Band => self.f1.band(rng.noise()),
                Source::High => self.f1.high(rng.noise()),
                Source::Creak => {
                    self.phase += freq * inv;
                    let mut hit = HUSH;
                    if self.phase >= 1.0 {
                        // Slips are uneven in both time and force.
                        self.phase = (self.phase - 1.0).min(0.5) - rng.unit() * 0.35;
                        hit = 0.45 + 0.55 * rng.unit();
                    }
                    (self.f1.band(hit) + 0.6 * self.f2.band(hit)) * 10.0
                }
            } * self.level
                * self.env;
            if s.flutter > 0.0 {
                self.tremor += tremor_step;
                if self.tremor >= 1.0 {
                    self.tremor -= 1.0;
                    self.tremor_a = self.tremor_b;
                    self.tremor_b = rng.unit();
                }
                let t = self.tremor * self.tremor * (3.0 - 2.0 * self.tremor);
                x *= 1.0 - s.flutter * (self.tremor_a + (self.tremor_b - self.tremor_a) * t);
            }
            if s.drive > 0.0 {
                x = soft(x * s.drive);
            }
            self.last = x * s.gain;
            let (l, r) = (self.last * self.left, self.last * self.right);
            dry.l[i] += l;
            dry.r[i] += r;
            send.l[i] += l * s.send;
            send.r[i] += r * s.send;
        }
        // Driven layers stay loud longer than their envelope, so judge by the driven level.
        if self.age > self.hold && self.env * s.gain * s.drive.max(1.0) < 2.0e-5 {
            self.live = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Peak level and largest step between neighbouring samples, `last` carrying over.
    fn run(bank: &mut Bank, blocks: usize, last: &mut f32) -> (f32, f32) {
        let (mut peak, mut jump) = (0.0f32, 0.0f32);
        for _ in 0..blocks {
            let (mut dry, mut send) = (Bus::new(), Bus::new());
            bank.render(&mut dry, &mut send);
            for x in dry.l {
                assert!(x.is_finite());
                peak = peak.max(x.abs());
                jump = jump.max((x - *last).abs());
                *last = x;
            }
        }
        (peak, jump)
    }

    #[test]
    fn every_source_sounds_then_frees_its_voice() {
        for g in [
            Grain::tone(200.0, 60.0, 0.05).bend(2.0, 1.5).drive(2.0),
            Grain::noise(Source::Low, 900.0, 200.0, 0.1, 0.7),
            Grain::noise(Source::Band, 900.0, 200.0, 0.1, 3.0),
            Grain::noise(Source::High, 3000.0, 2000.0, 0.1, 0.7),
            Grain::creak(40.0, 25.0, 0.2, 320.0),
        ] {
            let mut bank = Bank::new(4, 3, 48_000.0);
            bank.add(g.env(0.002, 0.05, 0.3));
            let mut last = 0.0;
            let (peak, _) = run(&mut bank, 100, &mut last);
            assert!(peak > 0.15 && peak < 3.0, "{peak} {g:?}");
            run(&mut bank, 500, &mut last);
            assert!(bank.idle(), "{g:?}");
        }
    }

    #[test]
    fn stealing_a_voice_does_not_click() {
        let mut bank = Bank::new(1, 3, 48_000.0);
        let g = Grain::partial(110.0).env(0.01, 5.0, 1.0);
        let mut last = 0.0;
        bank.add(g);
        run(&mut bank, 47, &mut last);
        assert!(last.abs() > 0.2, "steal at a loud moment, not {last}");
        bank.add(g);
        let (_, jump) = run(&mut bank, 40, &mut last);
        assert!(jump < 0.04, "{jump}");
    }
}
