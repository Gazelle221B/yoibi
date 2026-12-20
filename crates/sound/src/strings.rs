//! Plucked strings: a delay-line string with a plectrum position, inside a small wooden body.
use crate::dsp::{BLOCK, Bus, HUSH, Rng, Svf, fall, mix, place};

const LOWEST: f32 = 30.0;

#[derive(Clone, Copy, Debug)]
pub struct Pluck {
    pub hz: f32,
    pub force: f32,
    /// Seconds to fall by 60 dB.
    pub ring: f32,
    /// 0 felt, 1 steel.
    pub bright: f32,
    pub pan: f32,
    pub send: f32,
    pub wait: f32,
}

struct Strand {
    line: Vec<f32>,
    live: bool,
    wait: usize,
    span: usize,
    pos: usize,
    last: f32,
    all_c: f32,
    all_x: f32,
    all_y: f32,
    damp: f32,
    keep: f32,
    heard: f32,
    left: f32,
    right: f32,
    send: f32,
    out: f32,
}

pub struct Plucks {
    strands: Vec<Strand>,
    body: [[Svf; 2]; 2],
    tail: [f32; 2],
    tail_fall: f32,
    rng: Rng,
    rate: f32,
}
impl Plucks {
    pub fn new(size: usize, seed: u32, rate: f32) -> Self {
        let length = (rate / LOWEST) as usize + 8;
        let body = [Svf::at(176.0, 1.3, rate), Svf::at(415.0, 1.8, rate)];
        Self {
            strands: (0..size)
                .map(|_| Strand {
                    line: vec![0.0; length],
                    live: false,
                    wait: 0,
                    span: 2,
                    pos: 0,
                    last: 0.0,
                    all_c: 0.0,
                    all_x: 0.0,
                    all_y: 0.0,
                    damp: 0.5,
                    keep: 0.0,
                    heard: 0.0,
                    left: 0.0,
                    right: 0.0,
                    send: 0.0,
                    out: 0.0,
                })
                .collect(),
            body: [body; 2],
            tail: [0.0; 2],
            tail_fall: fall(0.02, rate),
            rng: Rng::new(seed),
            rate,
        }
    }

    pub fn strike(&mut self, p: Pluck) {
        let mut slot = 0;
        let mut least = f32::MAX;
        for (i, s) in self.strands.iter().enumerate() {
            if !s.live {
                slot = i;
                break;
            }
            if s.heard < least {
                least = s.heard;
                slot = i;
            }
        }
        let rate = self.rate;
        let s = &mut self.strands[slot];
        if s.live {
            self.tail[0] += s.out * s.left;
            self.tail[1] += s.out * s.right;
        }
        let hz = p.hz.clamp(LOWEST + 1.0, rate * 0.2);
        let force = p.force.clamp(0.0, 1.0);
        // The loop holds an integer line, a two-tap damper and an all-pass for the fraction.
        let period = rate / hz;
        let damp = (mix(0.42, 0.07, p.bright) * (rate / 48_000.0)).min(0.5);
        let rest = period - damp;
        let mut span = rest as usize;
        let mut part = rest - span as f32;
        if part < 0.3 {
            span -= 1;
            part += 1.0;
        }
        let span = span.clamp(2, s.line.len());
        s.all_c = (1.0 - part) / (1.0 + part);
        s.damp = damp;
        s.keep = fall(p.ring, hz);
        // Plectrum: softened noise, with the notch of a string struck near its end.
        let soften = (mix(0.12, 0.8, force * (0.35 + 0.65 * p.bright)) * 48_000.0 / rate).min(1.0);
        let mut low = 0.0;
        for x in &mut s.line[..span] {
            low += (self.rng.noise() - low) * soften;
            *x = low;
        }
        let notch = ((span as f32 * self.rng.range(0.11, 0.17)) as usize).max(1);
        for i in (notch..span).rev() {
            s.line[i] -= 0.85 * s.line[i - notch];
        }
        let mean = s.line[..span].iter().sum::<f32>() / span as f32;
        let power = s.line[..span]
            .iter()
            .map(|x| (x - mean) * (x - mean))
            .sum::<f32>()
            / span as f32;
        let top = s.line[..span]
            .iter()
            .fold(1.0e-6f32, |a, x| a.max((x - mean).abs()));
        // Even loudness from noise of any shape, without a spike at the plectrum.
        let scale = force * (0.28 / power.sqrt().max(1.0e-6)).min(0.52 / top);
        for x in &mut s.line[..span] {
            *x = (*x - mean) * scale;
        }
        let (left, right) = place(p.pan);
        s.live = true;
        s.wait = (p.wait.max(0.0) * rate) as usize;
        s.span = span;
        s.pos = 0;
        s.last = 0.0;
        s.all_x = 0.0;
        s.all_y = 0.0;
        s.heard = force;
        s.left = left;
        s.right = right;
        s.send = p.send;
        s.out = 0.0;
    }

    pub fn render(&mut self, dry: &mut Bus, send: &mut Bus) {
        let mut sum = Bus::new();
        let mut wet = [0.0f32; BLOCK];
        for i in 0..BLOCK {
            sum.l[i] = self.tail[0];
            sum.r[i] = self.tail[1];
            self.tail[0] = self.tail[0] * self.tail_fall + HUSH;
            self.tail[1] = self.tail[1] * self.tail_fall + HUSH;
        }
        for s in self.strands.iter_mut().filter(|s| s.live) {
            if s.wait >= BLOCK {
                s.wait -= BLOCK;
                continue;
            }
            let start = std::mem::take(&mut s.wait);
            let mut peak = 0.0f32;
            for i in start..BLOCK {
                let y = s.line[s.pos];
                let v = y + (s.last - y) * s.damp;
                s.last = y;
                let a = s.all_c * (v - s.all_y) + s.all_x;
                s.all_x = v;
                s.all_y = a;
                s.line[s.pos] = a * s.keep + HUSH;
                s.pos += 1;
                if s.pos >= s.span {
                    s.pos = 0;
                }
                s.out = y;
                peak = peak.max(y.abs());
                sum.l[i] += y * s.left;
                sum.r[i] += y * s.right;
                wet[i] += y * s.send;
            }
            s.heard = (s.heard * 0.97).max(peak);
            if s.heard < 4.0e-5 {
                s.live = false;
            }
        }
        for (x, out, wet_out, body) in [
            (&sum.l, &mut dry.l, &mut send.l, 0),
            (&sum.r, &mut dry.r, &mut send.r, 1),
        ] {
            let [low, mid] = &mut self.body[body];
            for i in 0..BLOCK {
                let x = x[i];
                out[i] += x * 0.82 + low.band(x) * 0.75 + mid.band(x) * 0.4;
                wet_out[i] += wet[i] * 0.7;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::{Rng, hz};

    /// Fundamental by parabolic interpolation of the autocorrelation peak near `expect`.
    fn pitch(x: &[f32], expect: f32, rate: f32) -> f32 {
        let centre = rate / expect;
        let (low, high) = ((centre * 0.94) as usize, (centre * 1.06) as usize + 2);
        let corr = |lag: usize| -> f32 {
            x[..x.len() - lag]
                .iter()
                .zip(&x[lag..])
                .map(|(a, b)| a * b)
                .sum()
        };
        let best = (low..=high)
            .max_by(|a, b| corr(*a).total_cmp(&corr(*b)))
            .unwrap();
        let (a, b, c) = (corr(best - 1), corr(best), corr(best + 1));
        rate / (best as f32 + 0.5 * (a - c) / (a - 2.0 * b + c))
    }

    #[test]
    fn strings_are_in_tune_at_every_rate() {
        for rate in [22_050.0, 44_100.0, 48_000.0, 96_000.0] {
            for midi in [40, 47, 52, 59, 64, 71, 76] {
                let f = hz(midi as f32);
                let mut p = Plucks::new(1, 11, rate);
                p.strike(Pluck {
                    hz: f,
                    force: 0.7,
                    ring: 4.0,
                    bright: 0.5,
                    pan: 0.0,
                    send: 0.0,
                    wait: 0.0,
                });
                let mut x = Vec::new();
                for _ in 0..(rate * 0.5) as usize / BLOCK {
                    let (mut d, mut s) = (Bus::new(), Bus::new());
                    p.render(&mut d, &mut s);
                    x.extend_from_slice(&d.l);
                }
                let got = pitch(&x[x.len() / 5..], f, rate);
                let cents = 1200.0 * (got / f).log2();
                assert!(cents.abs() < 7.0, "{rate} {midi}: {cents} cents");
            }
        }
    }

    #[test]
    fn strings_fall_silent_and_carry_no_offset() {
        let mut p = Plucks::new(2, 5, 48_000.0);
        let mut rng = Rng::new(9);
        for _ in 0..6 {
            p.strike(Pluck {
                hz: rng.range(60.0, 900.0),
                force: 1.0,
                ring: 1.0,
                bright: 1.0,
                pan: 0.0,
                send: 0.2,
                wait: 0.0,
            });
        }
        let mut sum = 0.0;
        for _ in 0..3000 {
            let (mut d, mut s) = (Bus::new(), Bus::new());
            p.render(&mut d, &mut s);
            sum += d.l.iter().sum::<f32>();
        }
        assert!((sum / (3000.0 * BLOCK as f32)).abs() < 1.0e-3);
        assert!(p.strands.iter().all(|s| !s.live));
    }
}
