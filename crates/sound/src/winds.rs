//! Sustained voices: a breathy end-blown flute, a solo bow and a five-part string section.
use crate::dsp::{
    BLOCK, Bus, Drift, Ramp, Rng, Svf, ease, mix, noise_scale, place, saw, sine, wrap,
};

/// Pitch, articulation and vibrato common to the two solo voices.
struct Breath {
    pitch: f32,
    goal: f32,
    left: usize,
    age: usize,
    force: f32,
    swell: f32,
    vib: f32,
    sway: Drift,
}
impl Breath {
    fn new(seed: u32) -> Self {
        Self {
            pitch: 330.0,
            goal: 330.0,
            left: 0,
            age: 0,
            force: 0.0,
            swell: 0.0,
            vib: 0.0,
            sway: Drift::new(seed),
        }
    }
    fn play(&mut self, hz: f32, seconds: f32, force: f32, scoop: f32, rate: f32) {
        if self.swell < 0.06 {
            self.pitch = hz * scoop;
            self.age = 0;
        } else {
            // Slurred notes keep the breath but let the vibrato settle again.
            self.age = self.age.min((rate * 0.09) as usize);
        }
        self.goal = hz;
        self.left = (seconds * rate) as usize;
        self.force = force;
    }
    /// Advances one block and returns the pitch including vibrato.
    fn step(&mut self, glide: f32, depth: f32, rate: f32) -> f32 {
        let block_rate = rate / BLOCK as f32;
        self.pitch += (self.goal - self.pitch) * ease(glide, block_rate);
        let seconds = self.age as f32 / rate;
        let sway = self.sway.step(1.7 / block_rate);
        self.vib = wrap(self.vib + (4.5 + 0.9 * sway) / block_rate);
        let bloom = ((seconds - 0.28) * 1.6).clamp(0.0, 1.0);
        self.age += BLOCK;
        self.pitch * (1.0 + depth * bloom * sine(self.vib) + 0.0016 * (sway - 0.5))
    }
}

pub struct Flute {
    breath: Breath,
    phase: f32,
    step: Ramp,
    rng: Rng,
    air: [Svf; 3],
    gust: Drift,
    rise: f32,
    fade: f32,
    out: (f32, f32),
    grain: f32,
    rate: f32,
}
impl Flute {
    pub fn new(seed: u32, rate: f32) -> Self {
        Self {
            breath: Breath::new(seed),
            phase: 0.0,
            step: Ramp::new(330.0 / rate),
            rng: Rng::new(seed ^ 0x55aa),
            air: [Svf::new(); 3],
            gust: Drift::new(seed.wrapping_mul(77)),
            rise: ease(0.042, rate),
            fade: ease(0.11, rate),
            out: place(0.24),
            grain: noise_scale(rate),
            rate,
        }
    }
    pub fn play(&mut self, hz: f32, seconds: f32, force: f32) {
        self.breath.play(hz, seconds, force, 0.957, self.rate);
    }
    pub fn render(&mut self, dry: &mut Bus, send: &mut Bus) {
        let b = &mut self.breath;
        if b.left == 0 && b.swell < 1.0e-4 {
            b.swell = 0.0;
            return;
        }
        let hz = b.step(0.034, 0.0075, self.rate);
        self.step.aim(hz / self.rate);
        self.air[0].tune(hz, 11.0, self.rate);
        self.air[1].tune(hz * 3.02, 2.2, self.rate);
        self.air[2].tune(2700.0, 0.8, self.rate);
        let gust = 0.72 + 0.56 * self.gust.step(BLOCK as f32 * 11.0 / self.rate);
        let seconds = b.age as f32 / self.rate;
        // The first instant is mostly air, as the edge tone takes hold.
        let chiff = (1.0 - seconds * 9.0).clamp(0.0, 1.0);
        for i in 0..BLOCK {
            let (goal, k) = if b.left > 0 {
                b.left -= 1;
                (b.force, self.rise)
            } else {
                (0.0, self.fade)
            };
            b.swell += (goal - b.swell) * k;
            self.phase = wrap(self.phase + self.step.at(i));
            let s1 = sine(self.phase);
            let c1 = sine(self.phase + 0.25);
            let s2 = 2.0 * s1 * c1;
            let s3 = s1 * (3.0 - 4.0 * s1 * s1);
            let s4 = 2.0 * s2 * (1.0 - 2.0 * s1 * s1);
            let edge = 0.3 + 0.7 * b.swell;
            let tone = s1 + edge * (0.34 * s2 + 0.25 * s3 + 0.07 * s4);
            let n = self.rng.noise() * self.grain * gust;
            let air = self.air[0].band(n) * 5.5 + self.air[1].band(n) * 0.8;
            let hiss = self.air[2].band(n) * (0.10 + 1.3 * chiff);
            let x = b.swell * (tone * (0.21 - 0.09 * chiff) + air * 0.145 + hiss * 0.18);
            dry.l[i] += x * self.out.0;
            dry.r[i] += x * self.out.1;
            send.l[i] += x * 0.42;
            send.r[i] += x * 0.5;
        }
    }
}

/// A dark solo bow, between a cello and a two-stringed fiddle.
pub struct Bow {
    breath: Breath,
    phase: [f32; 2],
    step: Ramp,
    rng: Rng,
    tone: Svf,
    body: [Svf; 3],
    rise: f32,
    fade: f32,
    out: (f32, f32),
    grain: f32,
    rate: f32,
}
impl Bow {
    pub fn new(seed: u32, rate: f32) -> Self {
        Self {
            breath: Breath::new(seed),
            phase: [0.0, 0.37],
            step: Ramp::new(165.0 / rate),
            rng: Rng::new(seed ^ 0xa5a5),
            tone: Svf::new(),
            body: [
                Svf::at(270.0, 2.2, rate),
                Svf::at(690.0, 2.6, rate),
                Svf::at(1650.0, 2.4, rate),
            ],
            rise: ease(0.075, rate),
            fade: ease(0.16, rate),
            out: place(-0.22),
            grain: noise_scale(rate),
            rate,
        }
    }
    pub fn play(&mut self, hz: f32, seconds: f32, force: f32) {
        self.breath.play(hz, seconds, force, 0.975, self.rate);
    }
    pub fn render(&mut self, dry: &mut Bus, send: &mut Bus) {
        let b = &mut self.breath;
        if b.left == 0 && b.swell < 1.0e-4 {
            b.swell = 0.0;
            return;
        }
        let hz = b.step(0.048, 0.0085, self.rate);
        self.step.aim(hz / self.rate);
        self.tone.tune(hz * (2.2 + 5.0 * b.swell), 0.7, self.rate);
        for i in 0..BLOCK {
            let (goal, k) = if b.left > 0 {
                b.left -= 1;
                (b.force, self.rise)
            } else {
                (0.0, self.fade)
            };
            b.swell += (goal - b.swell) * k;
            let step = self.step.at(i);
            self.phase[0] = wrap(self.phase[0] + step);
            self.phase[1] = wrap(self.phase[1] + step * 1.0023);
            let rosin = self.rng.noise() * self.grain * 0.10;
            let raw = 0.6 * saw(self.phase[0], step) + 0.4 * saw(self.phase[1], step * 1.0023);
            let x = self.tone.low(raw + rosin);
            let wood = self.body[0].band(x) * 0.9
                + self.body[1].band(x) * 0.8
                + self.body[2].band(x) * 0.7;
            let x = (x * 0.35 + wood) * b.swell * 0.39;
            dry.l[i] += x * self.out.0;
            dry.r[i] += x * self.out.1;
            send.l[i] += x * 0.42;
            send.r[i] += x * 0.36;
        }
    }
}

const PARTS: usize = 5;
const DETUNE: [f32; 3] = [-0.0041, 0.0003, 0.0036];

#[derive(Clone, Copy)]
struct Desk {
    midi: u8,
    hz: f32,
    phase: [f32; 3],
    swell: f32,
    goal: f32,
    tone: [Svf; 2],
    drift: Drift,
}

/// Five parts of three players. A changed note crossfades into a second desk.
pub struct Section {
    desks: [[Desk; 2]; PARTS],
    active: [usize; PARTS],
    out: [[f32; 2]; PARTS],
    level: Ramp,
    pulse: Ramp,
    bright: f32,
    rate: f32,
}
impl Section {
    pub fn new(seed: u32, rate: f32) -> Self {
        let mut rng = Rng::new(seed);
        let desks = std::array::from_fn(|_| {
            std::array::from_fn(|_| Desk {
                midi: 0,
                hz: 110.0,
                phase: std::array::from_fn(|_| rng.unit()),
                swell: 0.0,
                goal: 0.0,
                tone: [Svf::new(); 2],
                drift: Drift::new(rng.next()),
            })
        });
        // Basses near the centre, upper parts spread like a seated orchestra.
        let out = [0.12, 0.42, -0.38, 0.62, -0.66].map(|p| {
            let (l, r) = place(p);
            [l, r]
        });
        Self {
            desks,
            active: [0; PARTS],
            out,
            level: Ramp::new(0.0),
            pulse: Ramp::new(1.0),
            bright: 0.0,
            rate,
        }
    }
    pub fn chord(&mut self, notes: &[u8; PARTS], hz: impl Fn(f32) -> f32) {
        for (part, &midi) in notes.iter().enumerate() {
            let now = self.active[part];
            if self.desks[part][now].midi == midi {
                continue;
            }
            self.desks[part][now].goal = 0.0;
            let next = now ^ 1;
            let d = &mut self.desks[part][next];
            d.midi = midi;
            d.hz = hz(midi as f32);
            d.goal = 1.0;
            self.active[part] = next;
        }
    }
    /// `level` and `bright` glide, `pulse` is the bow stroke envelope of this block.
    pub fn shape(&mut self, level: f32, bright: f32, pulse: f32) {
        let k = ease(0.9, self.rate / BLOCK as f32);
        let now = self.level.end();
        self.level.aim(now + (level - now) * k);
        self.bright += (bright - self.bright) * k;
        self.pulse.aim(pulse);
    }
    pub fn render(&mut self, dry: &mut Bus, send: &mut Bus) {
        if self.level.end() < 1.0e-4 && self.level.at(0) < 1.0e-4 {
            return;
        }
        let rate = self.rate;
        let block_rate = rate / BLOCK as f32;
        let (slow, quick) = (ease(0.42, block_rate), ease(0.30, block_rate));
        let mut sum = Bus::new();
        for (part, pair) in self.desks.iter_mut().enumerate() {
            let [left, right] = self.out[part];
            // Low parts carry the weight, inner parts stay out of the melody's way.
            let weight = [0.34, 0.22, 0.17, 0.15, 0.12][part];
            for d in pair {
                let from = d.swell;
                d.swell += (d.goal - d.swell) * if d.goal > 0.0 { slow } else { quick };
                if d.goal == 0.0 && d.swell < 1.0e-4 {
                    d.swell = 0.0;
                    continue;
                }
                let sway = d.drift.step(0.9 / block_rate);
                let hz = d.hz * (1.0 + 0.0022 * (sway - 0.5));
                let steps = DETUNE.map(|c| hz * (1.0 + c) / rate);
                let cut = mix(260.0, 1500.0, self.bright) + hz * mix(1.2, 2.6, self.bright);
                for t in &mut d.tone {
                    t.tune(cut * (0.86 + 0.28 * sway), 0.62, rate);
                }
                let slope = (d.swell - from) / BLOCK as f32;
                for i in 0..BLOCK {
                    let mut v = [0.0f32; 3];
                    for (v, (p, s)) in v.iter_mut().zip(d.phase.iter_mut().zip(steps)) {
                        *p = wrap(*p + s);
                        *v = saw(*p, s);
                    }
                    let g = (from + slope * i as f32) * weight;
                    let l = d.tone[0].low(v[0] + 0.7 * v[1] + 0.25 * v[2]) * g;
                    let r = d.tone[1].low(v[2] + 0.7 * v[1] + 0.25 * v[0]) * g;
                    sum.l[i] += l * left * 0.6;
                    sum.r[i] += r * right * 0.6;
                }
            }
        }
        for i in 0..BLOCK {
            let g = self.level.at(i) * self.pulse.at(i);
            dry.l[i] += sum.l[i] * g;
            dry.r[i] += sum.r[i] * g;
            send.l[i] += sum.l[i] * g * 0.4;
            send.r[i] += sum.r[i] * g * 0.4;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::hz;

    fn crossings(x: &[f32]) -> usize {
        x.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count()
    }

    #[test]
    fn flute_holds_its_pitch_breathes_and_stops() {
        let mut f = Flute::new(4, 48_000.0);
        f.play(hz(69.0), 2.0, 0.8);
        let mut x = Vec::new();
        for _ in 0..4 * 48_000 / BLOCK {
            let (mut d, mut s) = (Bus::new(), Bus::new());
            f.render(&mut d, &mut s);
            x.extend_from_slice(&d.r);
        }
        let mut low = Svf::at(440.0, 4.0, 48_000.0);
        let clean: Vec<f32> = x[24_000..72_000].iter().map(|v| low.low(*v)).collect();
        let turns = crossings(&clean);
        assert!((436..=444).contains(&turns), "{turns}");
        assert!(x[180_000..].iter().all(|v| v.abs() < 1.0e-3));
    }

    #[test]
    fn section_crossfades_without_a_step() {
        let mut s = Section::new(8, 48_000.0);
        s.chord(&[40, 52, 55, 59, 66], hz);
        let (mut last, mut jump, mut peak) = (0.0f32, 0.0f32, 0.0f32);
        for block in 0..3000 {
            if block == 1500 {
                s.chord(&[37, 52, 57, 61, 64], hz);
            }
            s.shape(0.8, 0.3, 1.0);
            let (mut d, mut w) = (Bus::new(), Bus::new());
            s.render(&mut d, &mut w);
            for v in d.l {
                peak = peak.max(v.abs());
                jump = jump.max((v - last).abs());
                last = v;
            }
        }
        assert!(peak > 0.05 && peak < 0.6, "{peak}");
        assert!(jump < 0.045, "{jump}");
    }
}
