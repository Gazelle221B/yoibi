//! Small signal blocks shared by every instrument. Nothing here allocates while running.
use std::f32::consts::{FRAC_PI_4, PI, TAU};

/// Frames rendered at once. Control values are updated on this grid and ramped inside it.
pub const BLOCK: usize = 64;

/// Keeps decaying feedback paths away from denormal numbers. Far below audibility.
pub const HUSH: f32 = 1.0e-20;

/// One block of stereo signal.
#[derive(Clone)]
pub struct Bus {
    pub l: [f32; BLOCK],
    pub r: [f32; BLOCK],
}
impl Bus {
    pub const fn new() -> Self {
        Self {
            l: [0.0; BLOCK],
            r: [0.0; BLOCK],
        }
    }
    pub fn clear(&mut self) {
        self.l.fill(0.0);
        self.r.fill(0.0);
    }
}

/// xorshift32. Each instrument owns a stream so one sound never disturbs another.
#[derive(Clone, Copy, Debug)]
pub struct Rng(u32);
impl Rng {
    pub const fn new(seed: u32) -> Self {
        Self(if seed == 0 { 0x9e37_79b9 } else { seed })
    }
    #[inline]
    pub fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    /// 0..1
    #[inline]
    pub fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 * (1.0 / 16_777_216.0)
    }
    /// -1..1
    #[inline]
    pub fn noise(&mut self) -> f32 {
        self.next() as i32 as f32 * (1.0 / 2_147_483_648.0)
    }
    pub fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }
    pub fn chance(&mut self, probability: f32) -> bool {
        self.unit() < probability
    }
}

/// Sine of a phase measured in turns, accurate to about -105 dB.
#[inline]
pub fn sine(turns: f32) -> f32 {
    let x = turns - ((turns + 512.5) as i32 as f32 - 512.0);
    let x = if x > 0.25 {
        0.5 - x
    } else if x < -0.25 {
        -0.5 - x
    } else {
        x
    };
    let z = x * TAU;
    let s = z * z;
    z * (1.0 + s * (-1.0 / 6.0 + s * (1.0 / 120.0 + s * (-1.0 / 5040.0 + s / 362_880.0))))
}

/// Band-limited sawtooth (polyBLEP). `phase` is 0..1.
#[inline]
pub fn saw(phase: f32, step: f32) -> f32 {
    let y = 2.0 * phase - 1.0;
    if phase < step {
        let t = phase / step;
        y - (t + t - t * t - 1.0)
    } else if phase > 1.0 - step {
        let t = (phase - 1.0) / step;
        y - (t * t + t + t + 1.0)
    } else {
        y
    }
}

/// Smooth saturation that reaches exactly 1.0 at an input of 3.0.
#[inline]
pub fn soft(x: f32) -> f32 {
    let x = x.clamp(-3.0, 3.0);
    let s = x * x;
    x * (27.0 + s) / (27.0 + 9.0 * s)
}

#[inline]
pub fn wrap(phase: f32) -> f32 {
    if phase >= 1.0 { phase - 1.0 } else { phase }
}

#[inline]
pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn smooth(low: f32, high: f32, x: f32) -> f32 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Per-step factor that falls by 60 dB in `seconds`.
pub fn fall(seconds: f32, rate: f32) -> f32 {
    (-6.907_755 / (seconds.max(1.0e-4) * rate)).exp()
}

/// Per-step fraction of a one-pole glide with time constant `seconds`.
pub fn ease(seconds: f32, rate: f32) -> f32 {
    1.0 - (-1.0 / (seconds.max(1.0e-4) * rate)).exp()
}

/// Equal-power stereo gains.
pub fn place(pan: f32) -> (f32, f32) {
    let a = (pan.clamp(-1.0, 1.0) + 1.0) * FRAC_PI_4;
    (a.cos(), a.sin())
}

pub fn hz(midi: f32) -> f32 {
    440.0 * ((midi - 69.0) / 12.0).exp2()
}

/// Noise is drawn per sample, so its density in a band thins out as the rate rises.
pub fn noise_scale(rate: f32) -> f32 {
    (rate / 48_000.0).sqrt()
}

/// Topology-preserving state variable filter. Stable while its cutoff moves.
#[derive(Clone, Copy, Debug)]
pub struct Svf {
    s1: f32,
    s2: f32,
    k: f32,
    a1: f32,
    a2: f32,
    a3: f32,
}
impl Svf {
    pub const fn new() -> Self {
        Self {
            s1: 0.0,
            s2: 0.0,
            k: 1.0,
            a1: 1.0,
            a2: 0.0,
            a3: 0.0,
        }
    }
    pub fn at(freq: f32, q: f32, rate: f32) -> Self {
        let mut f = Self::new();
        f.tune(freq, q, rate);
        f
    }
    pub fn tune(&mut self, freq: f32, q: f32, rate: f32) {
        let g = (PI * (freq / rate).clamp(1.0e-4, 0.45)).tan();
        self.k = 1.0 / q.max(0.1);
        self.a1 = 1.0 / (1.0 + g * (g + self.k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }
    /// Low, band (unity at its centre) and high outputs.
    #[inline]
    pub fn run(&mut self, x: f32) -> (f32, f32, f32) {
        let v3 = x - self.s2;
        let v1 = self.a1 * self.s1 + self.a2 * v3;
        let v2 = self.s2 + self.a2 * self.s1 + self.a3 * v3;
        self.s1 = 2.0 * v1 - self.s1 + HUSH;
        self.s2 = 2.0 * v2 - self.s2 + HUSH;
        (v2, v1 * self.k, x - self.k * v1 - v2)
    }
    #[inline]
    pub fn low(&mut self, x: f32) -> f32 {
        self.run(x).0
    }
    #[inline]
    pub fn band(&mut self, x: f32) -> f32 {
        self.run(x).1
    }
    #[inline]
    pub fn high(&mut self, x: f32) -> f32 {
        self.run(x).2
    }
}

/// A value that is ramped across each block so control changes never step.
#[derive(Clone, Copy, Debug)]
pub struct Ramp {
    from: f32,
    to: f32,
}
impl Ramp {
    pub const fn new(value: f32) -> Self {
        Self {
            from: value,
            to: value,
        }
    }
    pub fn aim(&mut self, value: f32) {
        self.from = self.to;
        self.to = value;
    }
    #[inline]
    pub fn at(&self, frame: usize) -> f32 {
        self.from + (self.to - self.from) * ((frame + 1) as f32 * (1.0 / BLOCK as f32))
    }
    pub fn end(&self) -> f32 {
        self.to
    }
}

/// Wandering 0..1 value: smooth segments between random points, never periodic.
#[derive(Clone, Copy, Debug)]
pub struct Drift {
    rng: Rng,
    a: f32,
    b: f32,
    t: f32,
}
impl Drift {
    pub fn new(seed: u32) -> Self {
        let mut rng = Rng::new(seed);
        for _ in 0..4 {
            rng.next();
        }
        let (a, b, t) = (rng.unit(), rng.unit(), rng.unit());
        Self { rng, a, b, t }
    }
    #[inline]
    pub fn step(&mut self, turns: f32) -> f32 {
        self.t += turns;
        if self.t >= 1.0 {
            self.t = (self.t - 1.0).min(0.999);
            self.a = self.b;
            self.b = self.rng.unit();
        }
        let t = self.t * self.t * (3.0 - 2.0 * self.t);
        mix(self.a, self.b, t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sine_matches_the_reference() {
        for i in -4000..4000 {
            let x = i as f32 * 0.001;
            assert!((sine(x) - (x * TAU).sin()).abs() < 2.0e-5, "{x}");
        }
    }

    #[test]
    fn filters_survive_fast_sweeps_and_silence() {
        let mut f = Svf::new();
        let mut rng = Rng::new(7);
        for i in 0..20_000 {
            f.tune(rng.range(0.0, 60_000.0), rng.range(0.0, 30.0), 44_100.0);
            let (l, b, h) = f.run(if i < 15_000 { rng.noise() } else { 0.0 });
            assert!(l.is_finite() && b.is_finite() && h.is_finite());
            assert!(l.abs() < 60.0);
        }
    }

    #[test]
    fn soft_saturation_is_bounded_and_monotonic() {
        let mut last = -1.1;
        for i in -500..=500 {
            let y = soft(i as f32 * 0.01);
            assert!(y >= last - 1.0e-6 && y.abs() <= 1.0 + 1.0e-6);
            last = y;
        }
    }
}
