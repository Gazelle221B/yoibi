//! The living bed: swell, wind, rain, hull, timber and canvas. No part of it repeats.
use crate::Scene;
use crate::dsp::{BLOCK, Bus, Drift, Ramp, Rng, Svf, mix, noise_scale, place, smooth};
use crate::grain::{Bank, Grain, Source};

/// One wave travelling past the ship: a slow gather, a crest, then foam draining away.
struct Swell {
    rng: Rng,
    t: f32,
    step: f32,
    size: f32,
    pan: [f32; 2],
    deep: Svf,
    foam: Svf,
    body: Ramp,
    hiss: Ramp,
}
impl Swell {
    fn new(seed: u32, t: f32) -> Self {
        Self {
            rng: Rng::new(seed),
            t,
            step: 1.0 / 7.0,
            size: 0.8,
            pan: [-0.5, 0.5],
            deep: Svf::new(),
            foam: Svf::new(),
            body: Ramp::new(0.0),
            hiss: Ramp::new(0.0),
        }
    }
    fn render(&mut self, storm: f32, keep: f32, grain: f32, rate: f32, dry: &mut Bus) {
        self.t += self.step * BLOCK as f32 / rate;
        if self.t >= 1.0 {
            self.t = 0.0;
            self.step = 1.0 / (self.rng.range(5.2, 10.5) * mix(1.0, 0.62, storm));
            self.size = self.rng.range(0.45, 1.0);
            let from = self.rng.range(-0.9, 0.9);
            self.pan = [from, (from + self.rng.range(-0.8, 0.8)).clamp(-0.95, 0.95)];
        }
        let t = self.t;
        let body = smooth(0.0, 0.55, t).powi(2) * smooth(1.0, 0.52, t);
        let hiss = smooth(0.34, 0.62, t).powi(2) * smooth(1.0, 0.6, t).powi(2);
        self.body
            .aim(body * self.size * mix(0.068, 0.22, storm) * 2.2 * keep);
        self.hiss
            .aim(hiss * self.size * mix(0.015, 0.058, storm) * 1.5 * keep);
        self.deep
            .tune(mix(190.0, 640.0, body) * mix(1.0, 1.5, storm), 0.6, rate);
        self.foam.tune(mix(2300.0, 4200.0, hiss), 0.55, rate);
        let (l, r) = place(mix(self.pan[0], self.pan[1], t));
        for i in 0..BLOCK {
            let n = self.rng.noise() * grain;
            let x = self.deep.low(n) * 2.9 * self.body.at(i)
                + self.foam.band(n) * 1.6 * self.hiss.at(i);
            dry.l[i] += x * l;
            dry.r[i] += x * r;
        }
    }
}

/// Noise layers that differ between the ears.
struct Side {
    rng: Rng,
    rumble: Svf,
    wash: Svf,
    hull: Svf,
    spray: Svf,
    wind: Svf,
    whistle: Svf,
    rain: Svf,
    breath: Drift,
    gust: Drift,
    gurgle: Drift,
    levels: [Ramp; 7],
}
impl Side {
    fn new(seed: u32, rate: f32) -> Self {
        Self {
            rng: Rng::new(seed),
            rumble: Svf::at(88.0, 0.6, rate),
            wash: Svf::at(430.0, 0.5, rate),
            hull: Svf::at(640.0, 0.8, rate),
            spray: Svf::at(3100.0, 0.6, rate),
            wind: Svf::new(),
            whistle: Svf::new(),
            rain: Svf::at(5400.0, 0.5, rate),
            breath: Drift::new(seed ^ 0x1111),
            gust: Drift::new(seed ^ 0x2222),
            gurgle: Drift::new(seed ^ 0x3333),
            levels: [Ramp::new(0.0); 7],
        }
    }
    fn render(&mut self, scene: &Scene, heard: f32, grain: f32, rate: f32, out: &mut [f32; BLOCK]) {
        let turn = BLOCK as f32 / rate;
        let breath = self.breath.step(0.21 * turn);
        let gust = self.gust.step(mix(0.17, 0.5, scene.storm) * turn);
        let gurgle = self.gurgle.step(mix(5.0, 12.0, scene.speed) * turn);
        let (speed, storm) = (scene.speed, scene.storm);
        let run = speed.powf(1.4);
        let blow = 0.16 + 0.34 * speed + 0.85 * storm;
        self.hull
            .tune(mix(420.0, 900.0, speed) * (0.8 + 0.4 * gurgle), 0.9, rate);
        self.wind.tune(
            mix(210.0, 560.0, gust) * (1.0 + 0.5 * storm),
            1.4 + 1.8 * storm,
            rate,
        );
        self.whistle
            .tune(mix(680.0, 1250.0, gust * 0.7 + breath * 0.3), 9.0, rate);
        // Recorded swell, wind and rain take over most of theirs. The water along the hull
        // follows the ship's speed, which no recording does, so it stays.
        let (swell, air, rain) = (1.0 - 0.55 * heard, 1.0 - 0.6 * heard, 1.0 - 0.75 * heard);
        for (ramp, level) in self.levels.iter_mut().zip([
            mix(0.027, 0.080, storm) * (0.6 + 0.8 * breath) * 6.4 * swell,
            mix(0.0125, 0.030, storm) * (0.6 + 0.8 * breath) * 3.2 * swell,
            0.072 * run * (0.35 + 0.95 * gurgle) * 3.0,
            0.018 * run * (0.4 + 0.9 * breath) * 1.8,
            0.030 * blow * (0.2 + 1.1 * gust * gust) * 4.6 * air,
            0.016 * (storm * storm + 0.12 * speed) * gust * gust * 10.0 * air,
            0.034 * smooth(0.3, 1.0, storm) * (0.8 + 0.3 * gust) * 1.3 * rain,
        ]) {
            ramp.aim(level);
        }
        for (i, out) in out.iter_mut().enumerate() {
            let a = self.rng.noise() * grain;
            let b = self.rng.noise() * grain;
            *out += self.rumble.low(a) * self.levels[0].at(i)
                + self.wash.low(b) * self.levels[1].at(i)
                + self.hull.band(a) * self.levels[2].at(i)
                + self.spray.band(b) * self.levels[3].at(i)
                + self.wind.band(b) * self.levels[4].at(i)
                + self.whistle.band(a) * self.levels[5].at(i)
                + self.rain.band(a) * self.levels[6].at(i);
        }
    }
}

pub struct Sea {
    rate: f32,
    rng: Rng,
    swells: [Swell; 4],
    sides: [Side; 2],
    events: Bank,
    creak: f32,
    canvas: f32,
    bow: f32,
    drop: f32,
    heard: f32,
}
impl Sea {
    pub fn new(rate: f32) -> Self {
        Self {
            rate,
            rng: Rng::new(0x0cea_4001),
            swells: [(1, 0.46), (2, 0.05), (3, 0.72), (4, 0.28)]
                .map(|(i, t)| Swell::new(0x5ea0_0000 + i * 7919, t)),
            sides: [Side::new(0x1eaf, rate), Side::new(0x2b0a, rate)],
            events: Bank::new(48, 0x3c4d, rate),
            creak: 2.2,
            canvas: 4.5,
            bow: 1.0,
            drop: 0.0,
            heard: 0.0,
        }
    }

    /// `heard` 0..1 says how much of the sea already comes from recordings.
    pub fn render(&mut self, scene: &Scene, heard: f32, dry: &mut Bus, send: &mut Bus) {
        let grain = noise_scale(self.rate);
        let keep = 1.0 - 0.55 * heard;
        for s in &mut self.swells {
            s.render(scene.storm, keep, grain, self.rate, dry);
        }
        let [left, right] = &mut self.sides;
        left.render(scene, heard, grain, self.rate, &mut dry.l);
        right.render(scene, heard, grain, self.rate, &mut dry.r);
        self.heard = heard;

        let dt = BLOCK as f32 / self.rate;
        let strain = (0.75 * scene.storm + 0.45 * scene.speed).min(1.0);
        self.creak -= dt;
        if self.creak <= 0.0 {
            self.creak = self.rng.range(3.2, 9.0) * mix(1.0, 0.36, strain);
            self.timber(strain);
        }
        self.canvas -= dt;
        if self.canvas <= 0.0 {
            self.canvas = self.rng.range(5.0, 13.0) * mix(1.0, 0.3, strain);
            self.flap(strain);
        }
        self.bow -= dt;
        if self.bow <= 0.0 {
            self.bow = self.rng.range(1.4, 3.6) * mix(1.5, 0.8, scene.speed);
            self.cut(scene);
        }
        self.drop -= dt;
        if scene.storm > 0.35 && self.drop <= 0.0 {
            // Heavy drops on the deck, close to the ear.
            self.drop = self.rng.range(0.03, 0.22) / scene.storm;
            let f = self.rng.range(1400.0, 3600.0);
            self.events.add(
                Grain::noise(Source::Band, f, f * 0.8, 0.02, 3.0)
                    .env(0.0008, 0.0, 0.035)
                    .gain(0.028 * scene.storm * self.rng.unit() * (1.0 - 0.7 * heard))
                    .side(self.rng.range(-1.0, 1.0))
                    .wet(0.05),
            );
        }
        self.events.render(dry, send);
    }

    /// Planks and mast working against each other.
    fn timber(&mut self, strain: f32) {
        let side = self.rng.range(-0.75, 0.75);
        let body = self.rng.range(210.0, 470.0);
        // Recorded timber joins in when there is some.
        let gain = self.rng.range(0.05, 0.095) * mix(0.8, 1.6, strain) * (1.0 - 0.5 * self.heard);
        let length = self.rng.range(0.18, 0.75);
        let (from, to) = (self.rng.range(17.0, 34.0), self.rng.range(24.0, 72.0));
        let g = Grain::creak(from, to, length, body)
            .env(length * 0.45, length * 0.3, 0.4)
            .gain(gain)
            .side(side)
            .wet(0.2);
        self.events.add(g);
        if self.rng.chance(0.4) {
            let answer = Grain::creak(to * 0.8, from, 0.2, body * 1.31)
                .env(0.08, 0.1, 0.3)
                .gain(gain * 0.6)
                .after(length + self.rng.range(0.2, 0.7))
                .side(-side * 0.6)
                .wet(0.24);
            self.events.add(answer);
        }
    }

    fn flap(&mut self, strain: f32) {
        let gain = self.rng.range(0.03, 0.06) * mix(0.7, 2.0, strain);
        let side = self.rng.range(-0.35, 0.35);
        let length = self.rng.range(0.25, 0.7);
        self.events.add(
            Grain::noise(Source::Low, 520.0, 210.0, 0.2, 0.9)
                .env(0.03, length, 0.5)
                .flutter(self.rng.range(15.0, 26.0), 0.95)
                .gain(gain)
                .side(side)
                .wet(0.12),
        );
        self.events.add(
            Grain::noise(Source::Band, 1500.0, 900.0, 0.3, 0.8)
                .env(0.03, length, 0.3)
                .flutter(self.rng.range(18.0, 30.0), 1.0)
                .gain(gain * 0.25)
                .side(side + 0.1)
                .wet(0.12),
        );
    }

    /// The bow opening a wave.
    fn cut(&mut self, scene: &Scene) {
        let force = scene.speed * self.rng.range(0.4, 1.0) + scene.storm * 0.3;
        let side = self.rng.range(-0.5, 0.5);
        self.events.add(
            Grain::noise(Source::Low, 320.0, 820.0, 0.16, 0.7)
                .env(0.13, 0.05, 1.0)
                .gain(0.07 * force)
                .side(side)
                .wet(0.08),
        );
        self.events.add(
            Grain::noise(Source::Band, 2100.0, 3300.0, 0.3, 0.6)
                .env(0.2, 0.06, 1.2)
                .flutter(24.0, 0.5)
                .gain(0.028 * force)
                .side(-side)
                .wet(0.08),
        );
    }
}
