//! The shared acoustic space, and the output stage that keeps peaks below full scale.
use crate::dsp::{BLOCK, Bus, HUSH, Ramp, Svf, ease, fall, mix, place, sine, wrap};
use std::f32::consts::TAU;

const LINES: usize = 8;
/// Mutually unrelated delays in milliseconds.
const DELAYS: [f32; LINES] = [31.7, 37.9, 42.3, 49.1, 56.3, 63.7, 72.1, 81.1];
const SMEAR: [f32; 2] = [5.3, 8.9];

struct Diffuser {
    line: Vec<f32>,
    pos: usize,
}
impl Diffuser {
    fn new(milliseconds: f32, rate: f32) -> Self {
        Self {
            line: vec![0.0; ((milliseconds * 0.001 * rate) as usize).max(2)],
            pos: 0,
        }
    }
    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        let held = self.line[self.pos];
        let inner = x - 0.62 * held;
        self.line[self.pos] = inner + HUSH;
        self.pos += 1;
        if self.pos == self.line.len() {
            self.pos = 0;
        }
        held + 0.62 * inner
    }
}

/// Eight delay lines in a lossless loop with air absorption: open water between tall islands.
pub struct Space {
    lines: [Vec<f32>; LINES],
    pos: [usize; LINES],
    keep: [f32; LINES],
    air: [f32; LINES],
    smear: [[Diffuser; 2]; 2],
    cut: [Svf; 2],
    damp: f32,
    sway: [f32; 2],
    rate: f32,
}
impl Space {
    pub fn new(rate: f32) -> Self {
        let length = DELAYS.map(|d| (d * 0.001 * rate) as usize + 2);
        Self {
            lines: length.map(|n| vec![0.0; n + 24]),
            pos: [0; LINES],
            keep: length.map(|n| fall(3.1, rate / n as f32)),
            air: [0.0; LINES],
            smear: [1.0, 1.13].map(|side| SMEAR.map(|d| Diffuser::new(d * side, rate))),
            cut: [Svf::at(130.0, 0.6, rate); 2],
            damp: ease(1.0 / (std::f32::consts::TAU * 3600.0), rate),
            sway: [0.0, 0.4],
            rate,
        }
    }

    pub fn render(&mut self, send: &Bus, dry: &mut Bus) {
        for i in 0..BLOCK {
            let mut input = [0.0; 2];
            for (side, x) in [send.l[i], send.r[i]].into_iter().enumerate() {
                let x = self.cut[side].high(x);
                let [a, b] = &mut self.smear[side];
                input[side] = b.run(a.run(x));
            }
            self.sway[0] = wrap(self.sway[0] + 0.37 / self.rate);
            self.sway[1] = wrap(self.sway[1] + 0.53 / self.rate);
            let mut out = [0.0f32; LINES];
            for (n, out) in out.iter_mut().enumerate() {
                let line = &self.lines[n];
                let pos = self.pos[n];
                let held = if n == 1 || n == 6 {
                    // Two lines drift slowly, which dissolves any ringing.
                    let offset = 9.0 + 8.0 * sine(self.sway[n & 1]);
                    let whole = offset as usize;
                    let part = offset - whole as f32;
                    let a = line[(pos + whole) % line.len()];
                    let b = line[(pos + whole + 1) % line.len()];
                    a + (b - a) * part
                } else {
                    line[pos]
                };
                self.air[n] += (held - self.air[n]) * self.damp;
                *out = self.air[n] * self.keep[n];
            }
            let shared = out.iter().sum::<f32>() * (2.0 / LINES as f32);
            for (n, out) in out.iter().enumerate() {
                let line = &mut self.lines[n];
                line[self.pos[n]] = input[n & 1] + out - shared + HUSH;
                self.pos[n] += 1;
                if self.pos[n] == line.len() {
                    self.pos[n] = 0;
                }
            }
            dry.l[i] += 0.36 * (out[0] - out[2] + out[4] - out[7] * 0.6);
            dry.r[i] += 0.36 * (out[1] - out[3] + out[5] - out[6] * 0.6);
        }
    }
}

/// Longest delay between the ears: a little less than a real head, so voices stay easy to follow.
const HEAD: f32 = 0.000_42;
/// Holds that delay at the highest supported rate.
const EARS: usize = 256;

/// Sets a single voice in front of the listener. The far ear hears it later, softer and darker.
pub struct Ears {
    line: [f32; EARS],
    at: usize,
    pan: f32,
    goal: f32,
    late: [Ramp; 2],
    gain: [Ramp; 2],
    /// Share of the darkened signal at each ear.
    shade: [Ramp; 2],
    dark: [f32; 2],
    soften: f32,
    rate: f32,
}
impl Ears {
    pub fn new(rate: f32) -> Self {
        let mut ears = Self {
            line: [0.0; EARS],
            at: 0,
            pan: 0.0,
            goal: 0.0,
            late: [Ramp::new(0.0); 2],
            gain: [Ramp::new(0.0); 2],
            shade: [Ramp::new(0.0); 2],
            dark: [0.0; 2],
            soften: ease(1.0 / (TAU * 2200.0), rate),
            rate,
        };
        ears.face(0.0);
        ears
    }
    /// Starts a new sound at `pan`, with nothing left of the last one.
    pub fn face(&mut self, pan: f32) {
        (self.pan, self.goal) = (pan, pan);
        self.line.fill(0.0);
        self.dark = [0.0; 2];
        for (side, (late, gain, shade)) in self.aims().into_iter().enumerate() {
            self.late[side] = Ramp::new(late);
            self.gain[side] = Ramp::new(gain);
            self.shade[side] = Ramp::new(shade);
        }
    }
    /// Lets a sounding voice wander to `pan`.
    pub fn turn(&mut self, pan: f32) {
        self.goal = pan;
    }
    /// Delay in samples, gain and darkness for the left and right ear.
    fn aims(&self) -> [(f32, f32, f32); 2] {
        // Never quite to one side: even a ship hard abeam reaches both ears.
        let (l, r) = place(self.pan * 0.86);
        [(l, self.pan), (r, -self.pan)].map(|(gain, away)| {
            let away = away.max(0.0);
            ((HEAD * self.rate * away).round(), gain, 0.75 * away)
        })
    }
    pub fn render(&mut self, x: &[f32; BLOCK], wet: f32, dry: &mut Bus, send: &mut Bus) {
        let moved = (self.goal - self.pan) * ease(0.15, self.rate / BLOCK as f32);
        self.pan = if moved.abs() < 1.0e-5 {
            self.goal
        } else {
            self.pan + moved
        };
        for (side, (late, gain, shade)) in self.aims().into_iter().enumerate() {
            self.late[side].aim(late);
            self.gain[side].aim(gain);
            self.shade[side].aim(shade);
        }
        for (i, x) in x.iter().enumerate() {
            self.line[self.at] = *x;
            let mut heard = [0.0; 2];
            for (side, heard) in heard.iter_mut().enumerate() {
                let late = self.late[side].at(i);
                let whole = late as usize;
                let a = self.line[(self.at + EARS - whole) % EARS];
                let b = self.line[(self.at + EARS - whole - 1) % EARS];
                let near = mix(a, b, late - whole as f32);
                let dark = &mut self.dark[side];
                *dark += (near - *dark) * self.soften + HUSH;
                *heard = mix(near, *dark, self.shade[side].at(i)) * self.gain[side].at(i);
            }
            dry.l[i] += heard[0];
            dry.r[i] += heard[1];
            send.l[i] += heard[0] * wet;
            send.r[i] += heard[1] * wet;
            self.at = (self.at + 1) % EARS;
        }
    }
}

/// Peaks stay at or below this level, about -1 dBFS.
pub const CEILING: f32 = 0.89;
const AHEAD: usize = 3;

/// Look-ahead limiter. Gain moves in straight lines that are already low enough when a peak
/// arrives, so nothing is ever clipped. Adds three blocks of latency (4 ms at 48 kHz).
pub struct Output {
    rumble: [Svf; 2],
    held: [Bus; AHEAD],
    need: [f32; AHEAD],
    next: usize,
    gain: f32,
    recover: f32,
}
impl Output {
    pub fn new(rate: f32) -> Self {
        Self {
            rumble: [Svf::at(24.0, 0.7, rate); 2],
            held: [const { Bus::new() }; AHEAD],
            need: [1.0; AHEAD],
            next: 0,
            gain: 1.0,
            recover: ease(0.16, rate / BLOCK as f32),
        }
    }

    #[cfg(test)]
    pub fn gain(&self) -> f32 {
        self.gain
    }

    pub fn render(&mut self, mixed: &mut Bus, volume: &Ramp, out: &mut [f32; BLOCK * 2]) {
        let mut peak = 0.0f32;
        for i in 0..BLOCK {
            mixed.l[i] = self.rumble[0].high(mixed.l[i]);
            mixed.r[i] = self.rumble[1].high(mixed.r[i]);
            peak = peak.max(mixed.l[i].abs()).max(mixed.r[i].abs());
        }
        let newest = if peak > CEILING { CEILING / peak } else { 1.0 };
        let (a, b, c) = (self.next, (self.next + 1) % AHEAD, (self.next + 2) % AHEAD);
        let aim = self.need[a]
            .min(self.need[b])
            .min((1.0 + 2.0 * self.need[c]) / 3.0)
            .min((2.0 + newest) / 3.0);
        let from = self.gain;
        self.gain = aim.min(from + (1.0 - from) * self.recover);
        let slope = (self.gain - from) / BLOCK as f32;
        let held = &self.held[a];
        for i in 0..BLOCK {
            let g = from + slope * (i + 1) as f32;
            let v = volume.at(i);
            out[i * 2] = (held.l[i] * g).clamp(-CEILING, CEILING) * v;
            out[i * 2 + 1] = (held.r[i] * g).clamp(-CEILING, CEILING) * v;
        }
        self.held[a].clone_from(mixed);
        self.need[a] = newest;
        self.next = b;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::Rng;

    #[test]
    fn space_decays_and_widens() {
        let mut s = Space::new(48_000.0);
        let mut energy = Vec::new();
        let (mut both, mut apart) = (0.0f32, 0.0f32);
        for block in 0..4500 {
            let mut send = Bus::new();
            if block == 0 {
                send.l[0] = 1.0;
                send.r[0] = 1.0;
            }
            let mut out = Bus::new();
            s.render(&send, &mut out);
            energy.push(out.l.iter().map(|x| x * x).sum::<f32>());
            both += out.l.iter().zip(&out.r).map(|(l, r)| l * r).sum::<f32>();
            apart += out
                .l
                .iter()
                .zip(&out.r)
                .map(|(l, r)| (l * l + r * r) * 0.5)
                .sum::<f32>();
        }
        let early: f32 = energy[40..400].iter().sum();
        let late: f32 = energy[4000..4360].iter().sum();
        assert!(early > 1.0e-4 && late < early * 1.0e-4, "{early} {late}");
        assert!((both / apart).abs() < 0.35);
    }

    #[test]
    fn ears_hear_a_side_by_level_time_and_colour() {
        let hear = |pan: f32, hz: f32| {
            let mut ears = Ears::new(48_000.0);
            ears.face(pan);
            let (mut l, mut r) = (Vec::new(), Vec::new());
            for block in 0..200 {
                let x = std::array::from_fn(|i| {
                    sine(((block * BLOCK + i) as f32 * hz) / 48_000.0 % 1.0)
                });
                let (mut dry, mut send) = (Bus::new(), Bus::new());
                ears.render(&x, 0.0, &mut dry, &mut send);
                l.extend(dry.l);
                r.extend(dry.r);
            }
            let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
            (rms(&l), rms(&r), l, r)
        };
        let middle = hear(0.0, 600.0);
        assert!(
            middle.2 == middle.3,
            "a voice ahead is the same in both ears"
        );
        assert!((middle.0.powi(2) + middle.1.powi(2) - 0.5).abs() < 0.01);
        let (low, high) = (hear(0.8, 300.0), hear(0.8, 6_000.0));
        assert!(low.1 > low.0 * 2.0, "louder on its own side");
        assert!(high.1 / high.0 > low.1 / low.0 * 1.3, "darker on the other");
        let late = (HEAD * 48_000.0 * 0.8).round() as usize;
        let start = |x: &[f32]| x.iter().position(|v| v.abs() > 1.0e-4).unwrap();
        assert!(start(&high.2) >= start(&high.3) + late, "and later");
        let other = hear(-0.8, 300.0);
        let apart = |a: &[f32], b: &[f32]| {
            a.iter()
                .zip(b)
                .fold(0.0f32, |most, (a, b)| most.max((a - b).abs()))
        };
        assert!(
            apart(&other.2, &low.3) < 1.0e-5 && apart(&other.3, &low.2) < 1.0e-5,
            "left mirrors right"
        );
    }

    #[test]
    fn a_turning_voice_does_not_click() {
        let mut ears = Ears::new(48_000.0);
        let (mut last, mut jump) = (0.0f32, 0.0f32);
        for block in 0..1500 {
            if block % 250 == 0 {
                ears.turn(if block % 500 == 0 { 1.0 } else { -1.0 });
            }
            let x = std::array::from_fn(|i| sine((block * BLOCK + i) as f32 / 160.0 % 1.0));
            let (mut dry, mut send) = (Bus::new(), Bus::new());
            ears.render(&x, 0.0, &mut dry, &mut send);
            for v in dry.l {
                jump = jump.max((v - last).abs());
                last = v;
            }
        }
        // A 300 Hz sine moves 0.039 per sample by itself.
        assert!(jump < 0.06, "{jump}");
    }

    #[test]
    fn limiter_bends_before_the_peak_instead_of_clipping() {
        let mut o = Output::new(48_000.0);
        let mut rng = Rng::new(4);
        let mut out = [0.0; BLOCK * 2];
        for block in 0..4000 {
            let loud = if block % 37 < 3 { 9.0 } else { 0.5 };
            let mut b = Bus::new();
            for i in 0..BLOCK {
                b.l[i] = rng.noise() * loud;
                b.r[i] = rng.noise() * loud;
            }
            let before = o.held[o.next].clone();
            let from = o.gain;
            o.render(&mut b, &Ramp::new(1.0), &mut out);
            for i in 0..BLOCK {
                let g = from + (o.gain - from) * (i + 1) as f32 / BLOCK as f32;
                assert!((before.l[i] * g).abs() <= CEILING * 1.0001);
                assert!(out[i * 2].abs() <= CEILING);
            }
        }
    }
}
