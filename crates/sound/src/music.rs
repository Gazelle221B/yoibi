//! The score of YOIBI and the conductor that fits it to the voyage.
//!
//! Everything sways in 6/8. The calm theme lifts a fifth and settles on the ninth, so it never
//! quite lands; the hunt bends that same figure down to the flat second. Whole phrases of rest are
//! written in, and the order, key, soloist and ornaments move on with every pass.
use crate::Scene;
use crate::dsp::{BLOCK, Bus, Drift, Rng, ease, hz, mix, smooth};
use crate::grain::{Bank, Grain, Source};
use crate::strings::{Pluck, Plucks};
use crate::winds::{Bow, Flute, Section};

/// Ticks are sixteenths: twelve to a bar of 6/8.
const BAR: u32 = 12;
type Melody = &'static [(u8, u8)];
type Harmony = &'static [[u8; 5]];

/// Notes are (MIDI pitch, eighths); pitch 0 is a breath.
const LANTERN: Melody = &[
    (64, 3),
    (71, 3),
    (69, 1),
    (71, 1),
    (66, 4),
    (67, 2),
    (66, 1),
    (62, 3),
    (61, 5),
    (0, 1),
    (64, 3),
    (71, 3),
    (73, 1),
    (74, 1),
    (71, 4),
    (69, 2),
    (66, 1),
    (67, 2),
    (64, 1),
    (66, 5),
    (0, 1),
];
const LANTERN_HARMONY: Harmony = &[
    [40, 52, 55, 59, 66],
    [40, 52, 55, 59, 62],
    [43, 50, 54, 59, 62],
    [37, 52, 57, 61, 64],
    [40, 52, 59, 64, 67],
    [38, 54, 57, 59, 66],
    [36, 52, 55, 59, 66],
    [35, 54, 59, 64, 66],
];
const WAKE: Melody = &[
    (71, 2),
    (74, 1),
    (76, 3),
    (78, 1),
    (76, 1),
    (73, 4),
    (74, 2),
    (71, 1),
    (69, 3),
    (71, 5),
    (0, 1),
    (67, 2),
    (69, 1),
    (71, 3),
    (69, 1),
    (67, 1),
    (62, 4),
    (66, 2),
    (67, 1),
    (66, 3),
    (64, 5),
    (0, 1),
];
const WAKE_HARMONY: Harmony = &[
    [43, 52, 59, 64, 67],
    [45, 52, 57, 61, 64],
    [47, 54, 57, 62, 66],
    [43, 50, 57, 59, 62],
    [36, 52, 55, 59, 64],
    [35, 50, 55, 59, 62],
    [33, 50, 57, 62, 66],
    [40, 52, 59, 64, 66],
];
const HUNT: Melody = &[
    (64, 1),
    (71, 2),
    (69, 1),
    (71, 1),
    (65, 1),
    (67, 2),
    (65, 1),
    (64, 3),
    (64, 1),
    (71, 2),
    (72, 1),
    (74, 1),
    (71, 1),
    (69, 2),
    (65, 1),
    (67, 3),
    (71, 3),
    (72, 3),
    (74, 2),
    (72, 1),
    (69, 3),
    (67, 1),
    (69, 1),
    (67, 1),
    (65, 3),
    (64, 5),
    (0, 1),
];
const HUNT_HARMONY: Harmony = &[
    [40, 52, 55, 59, 64],
    [40, 53, 57, 60, 65],
    [36, 52, 55, 60, 64],
    [38, 50, 53, 57, 62],
    [36, 52, 57, 60, 64],
    [41, 53, 57, 60, 65],
    [38, 53, 57, 60, 62],
    [40, 52, 59, 64, 65],
];
/// After the hunt: the sky opens and the third turns major.
const EMBER: Melody = &[(71, 4), (69, 2), (66, 5), (0, 1), (68, 6), (0, 6)];
const EMBER_HARMONY: Harmony = &[
    [36, 52, 55, 59, 64],
    [38, 50, 57, 62, 66],
    [40, 52, 56, 59, 66],
    [40, 52, 56, 59, 64],
];
/// The hunt is counted 3+3+2+2+2 across the sway.
const ACCENT: [f32; 12] = [
    1.0, 0.0, 0.0, 0.62, 0.0, 0.0, 0.86, 0.0, 0.55, 0.0, 0.64, 0.0,
];
const KEYS: [i32; 4] = [0, -2, 3, 1];
/// Order of the calm movements. With keys and soloists also turning, half an hour passes before
/// the same plan returns, and its rests and ornaments will differ even then.
const FORMS: [[u8; 9]; 3] = [
    [0, 1, 2, 3, 4, 5, 6, 7, 8],
    [5, 6, 1, 7, 3, 4, 0, 2, 8],
    [2, 1, 7, 5, 4, 0, 6, 3, 8],
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lead {
    Rest,
    Strings,
    Flute,
    Bow,
    Both,
}

#[derive(Clone, Copy, Debug)]
struct Piece {
    bars: usize,
    lead: Lead,
    melody: Melody,
    harmony: Harmony,
    /// Density of the accompanying broken chords.
    weave: f32,
    pad: f32,
}
const fn piece(
    bars: usize,
    lead: Lead,
    melody: Melody,
    harmony: Harmony,
    weave: f32,
    pad: f32,
) -> Piece {
    Piece {
        bars,
        lead,
        melody,
        harmony,
        weave,
        pad,
    }
}

pub struct Music {
    rate: f32,
    rng: Rng,
    clock: f32,
    tick: u32,
    bar: usize,
    turn: usize,
    rounds: usize,
    piece: Piece,
    hunted: bool,
    /// Glides between the calm and hunted ways of playing.
    heat: f32,
    stroke: f32,
    pulse: f32,
    key: i32,
    /// Calm time is played by hand, a little ahead or behind.
    rubato: Drift,
    chord: [u8; 5],
    plucks: Plucks,
    drums: Bank,
    flute: Flute,
    bow: Bow,
    section: Section,
}
impl Music {
    pub fn new(rate: f32) -> Self {
        Self {
            rate,
            rng: Rng::new(0x0715_2026),
            clock: 0.0,
            // The sea is heard for a moment before the first note.
            tick: BAR - 5,
            bar: usize::MAX,
            turn: 0,
            rounds: 0,
            piece: piece(0, Lead::Rest, LANTERN, LANTERN_HARMONY, 0.0, 0.0),
            hunted: false,
            heat: 0.0,
            stroke: 0.0,
            pulse: 0.0,
            key: 0,
            rubato: Drift::new(0x71de),
            chord: LANTERN_HARMONY[0],
            plucks: Plucks::new(18, 0x51ab, rate),
            drums: Bank::new(56, 0x7a1c, rate),
            flute: Flute::new(0x2f1e, rate),
            bow: Bow::new(0x6b0d, rate),
            section: Section::new(0x44c3, rate),
        }
    }

    /// Upper chord tones sounding now, for cues that should agree with the music.
    pub fn tones(&self) -> [f32; 4] {
        [1, 2, 3, 4].map(|i| self.pitch(self.chord[i] as i32))
    }

    fn pitch(&self, midi: i32) -> f32 {
        hz((midi + self.key) as f32)
    }

    /// Eighths per second.
    fn pace(danger: f32) -> f32 {
        mix(2.35, 4.3, smooth(0.25, 0.9, danger))
    }

    pub fn render(&mut self, scene: &Scene, dry: &mut Bus, send: &mut Bus) {
        self.conduct(scene);
        self.section.render(dry, send);
        self.plucks.render(dry, send);
        self.flute.render(dry, send);
        self.bow.render(dry, send);
        self.drums.render(dry, send);
    }

    fn conduct(&mut self, scene: &Scene) {
        let block_rate = self.rate / BLOCK as f32;
        let hand = mix(0.94, 1.06, self.rubato.step(0.16 / block_rate));
        self.clock += Self::pace(scene.danger) * 2.0 * mix(hand, 1.0, self.heat) / block_rate;
        if self.clock >= 1.0 {
            self.clock -= 1.0;
            self.tick += 1;
            if self.tick >= BAR {
                self.tick = 0;
                self.bar = self.bar.wrapping_add(1);
                self.open_bar(scene);
            } else if self.tick == 6 && !self.hunted && scene.danger > 0.55 {
                // Do not wait out a slow bar when the chase begins.
                self.tick = 0;
                self.open_bar(scene);
            }
            self.play(scene);
        }
        let aim = if self.hunted { 1.0 } else { 0.0 };
        self.heat += (aim - self.heat) * ease(0.9, block_rate);
        self.stroke *= 1.0 - ease(0.17, block_rate);
        self.pulse += (self.stroke - self.pulse) * ease(0.009, block_rate);
        let level = self.piece.pad * (0.9 + 0.2 * scene.storm);
        let bright = 0.12
            + 0.14 * scene.speed
            + 0.16 * scene.cargo
            + 0.42 * self.heat * scene.danger
            + if self.piece.lead == Lead::Rest {
                0.0
            } else {
                0.06
            };
        let pulse = mix(1.0, 0.22 + 0.95 * self.pulse, self.heat);
        self.section.shape(level, bright.min(1.0), pulse);
    }

    fn open_bar(&mut self, scene: &Scene) {
        let hunted = scene.danger > if self.hunted { 0.24 } else { 0.5 };
        if hunted != self.hunted {
            self.hunted = hunted;
            self.bar = 0;
            self.rounds = 0;
            self.piece = if hunted {
                Self::hunt(0)
            } else {
                self.drum(0.5, 0.0, 0.0);
                piece(4, Lead::Flute, EMBER, EMBER_HARMONY, 0.35, 0.62)
            };
        } else if self.bar >= self.piece.bars {
            self.bar = 0;
            if hunted {
                self.rounds += 1;
                self.piece = Self::hunt(self.rounds);
            } else {
                self.piece = self.calm();
                self.turn += 1;
            }
        }
        self.chord = self.piece.harmony[self.bar % self.piece.harmony.len()];
        let key = self.key;
        self.section
            .chord(&self.chord, |midi| hz(midi + key as f32));
    }

    fn hunt(round: usize) -> Piece {
        match round % 5 {
            0 => piece(4, Lead::Rest, HUNT, HUNT_HARMONY, 0.0, 0.85),
            1 => piece(8, Lead::Bow, HUNT, HUNT_HARMONY, 0.0, 0.95),
            2 => piece(8, Lead::Both, HUNT, HUNT_HARMONY, 0.0, 1.05),
            3 => piece(4, Lead::Rest, HUNT, HUNT_HARMONY.split_at(4).1, 0.0, 0.7),
            _ => piece(8, Lead::Flute, HUNT, HUNT_HARMONY, 0.0, 0.95),
        }
    }

    fn calm(&mut self) -> Piece {
        let pass = self.turn / 9;
        if self.turn.is_multiple_of(9) {
            self.key = KEYS[pass % KEYS.len()];
        }
        // Soloists trade places on every other pass.
        let (first, second) = if pass.is_multiple_of(2) {
            (Lead::Flute, Lead::Bow)
        } else {
            (Lead::Bow, Lead::Flute)
        };
        let rest = |bars| {
            piece(
                bars,
                Lead::Rest,
                LANTERN,
                WAKE_HARMONY.split_at(7).1,
                0.0,
                0.0,
            )
        };
        let extra = (self.rng.next() % 3) as usize;
        match FORMS[pass % FORMS.len()][self.turn % 9] {
            0 => piece(8, Lead::Strings, LANTERN, LANTERN_HARMONY, 0.12, 0.22),
            1 => rest(2),
            2 => piece(8, first, LANTERN, LANTERN_HARMONY, 0.5, 0.46),
            3 => piece(8, first, WAKE, WAKE_HARMONY, 0.66, 0.58),
            4 => rest(3 + extra),
            5 => piece(6 + extra, Lead::Rest, LANTERN, LANTERN_HARMONY, 0.46, 0.34),
            6 => piece(8, second, LANTERN, LANTERN_HARMONY, 0.5, 0.48),
            7 => piece(8, Lead::Strings, WAKE, WAKE_HARMONY, 0.2, 0.36),
            _ => rest(3 + extra),
        }
    }

    fn play(&mut self, scene: &Scene) {
        let eighth = 1.0 / Self::pace(scene.danger);
        if self.tick.is_multiple_of(2) {
            let beat = self.tick / 2;
            self.sing(beat, eighth);
            if !self.hunted {
                self.weave(beat, eighth);
            }
            self.glimmer(scene);
        }
        if self.hunted {
            self.chase(scene);
        } else if scene.danger > 0.14 {
            // Something is out there: a slow heart under the calm.
            let force = smooth(0.12, 0.55, scene.danger);
            match self.tick {
                0 => self.drum(0.24 + 0.4 * force, -0.1, 0.0),
                2 => self.drum(0.14 + 0.24 * force, -0.1, 0.0),
                6 if force > 0.5 => self.drum(0.4 * force, 0.15, 0.0),
                _ => {}
            }
        }
    }

    fn sing(&mut self, beat: u32, eighth: f32) {
        if self.piece.lead == Lead::Rest {
            return;
        }
        let now = self.bar as u32 * 6 + beat;
        let mut at = 0;
        let Some(&(midi, length)) = self.piece.melody.iter().find(|(_, length)| {
            let here = at == now;
            at += *length as u32;
            here
        }) else {
            return;
        };
        if midi == 0 {
            return;
        }
        let midi = midi as i32;
        let arc = smooth(0.0, 4.0, self.bar as f32) * smooth(9.0, 5.0, self.bar as f32);
        let force = 0.6 + 0.2 * arc + self.rng.range(-0.04, 0.04);
        let seconds = length as f32 * eighth;
        let pitch = self.pitch(midi);
        match self.piece.lead {
            Lead::Strings => {
                self.string(pitch, force * 0.95, 4.2, 0.5, -0.12, 0.0);
                if length >= 4 {
                    // The held note is answered an octave up, like light on the water.
                    let echo = self.rng.range(0.36, 0.44);
                    self.string(pitch * 2.0, echo * 0.62, 2.6, 0.35, 0.55, eighth * 2.0);
                    if self.rng.chance(0.5) {
                        self.string(pitch * 2.0, echo * 0.4, 2.2, 0.3, 0.7, eighth * 3.0);
                    }
                } else if self.rng.chance(0.16) {
                    // A quick grace from the step above.
                    self.string(pitch * 1.1225, force * 0.4, 0.5, 0.5, -0.12, 0.0);
                }
            }
            Lead::Flute => self.flute.play(pitch, seconds * 0.97, force),
            Lead::Bow => self.bow.play(pitch * 0.5, seconds * 0.96, force),
            Lead::Both => {
                self.bow.play(pitch * 0.5, seconds * 0.96, force);
                self.flute.play(pitch, seconds * 0.9, force * 0.85);
            }
            Lead::Rest => {}
        }
    }

    /// Broken chords under the theme. Sparse, uneven, never the same bar twice.
    fn weave(&mut self, beat: u32, eighth: f32) {
        let density = self.piece.weave;
        if density == 0.0 {
            if self.piece.pad == 0.0 && beat == 3 && self.bar % 2 == 1 && self.rng.chance(0.45) {
                let pitch = self.pitch(self.chord[3] as i32 + 12);
                let pan = self.rng.range(-0.6, 0.6);
                self.string(pitch, 0.26, 3.6, 0.3, pan, 0.0);
            }
            return;
        }
        if beat == 0 {
            let root = self.pitch(self.chord[0] as i32);
            self.string(root, 0.4 + 0.16 * density, 4.8, 0.22, 0.05, 0.0);
            if self.rng.chance(density * 0.6) {
                let fifth = self.pitch(self.chord[1] as i32);
                self.string(fifth, 0.26, 3.6, 0.28, 0.18, 0.03);
            }
            return;
        }
        let likely = density * if beat == 3 { 1.25 } else { 0.82 };
        if self.rng.chance(likely) {
            let step = [1, 2, 3, 4, 3, 2][beat as usize];
            let lift = if step > 2 && self.rng.chance(0.28) {
                12
            } else {
                0
            };
            let pitch = self.pitch(self.chord[step] as i32 + lift);
            let force = self.rng.range(0.2, 0.33) + if beat == 3 { 0.06 } else { 0.0 };
            let pan = -0.5 + step as f32 * 0.26;
            let late = self.rng.range(0.0, 0.05) * eighth;
            self.string(pitch, force, 3.0, 0.34, pan, late);
        }
    }

    /// Salvaged lights ring faintly aboard; more cargo, more of them.
    fn glimmer(&mut self, scene: &Scene) {
        let odds = scene.cargo * mix(0.3, 0.1, self.heat);
        if !self.rng.chance(odds) {
            return;
        }
        let tone = self.chord[1 + (self.rng.next() % 4) as usize] as i32;
        let pitch = self.pitch(tone + 24);
        let (pan, wait) = (self.rng.range(-0.8, 0.8), self.rng.range(0.0, 0.12));
        let gain = self.rng.range(0.020, 0.048);
        for (ratio, level, ring) in [(1.0, 1.0, 2.6), (2.004, 0.22, 1.7), (2.76, 0.32, 0.8)] {
            self.drums.add(
                Grain::partial(pitch * ratio)
                    .env(0.006, 0.0, ring)
                    .gain(gain * level)
                    .after(wait)
                    .side(pan)
                    .wet(0.9),
            );
        }
    }

    fn chase(&mut self, scene: &Scene) {
        let tick = self.tick as usize;
        let energy = smooth(0.3, 1.0, scene.danger);
        let last = self.bar % 8 == 7 || (self.piece.bars == 4 && self.bar == 3);
        // The hunt holds its breath just before each new phrase.
        if last && tick >= 9 {
            return;
        }
        let accent = ACCENT[tick];
        if accent > 0.0 {
            self.stroke = accent.max(0.7);
            if accent + 0.45 * energy > 0.78 {
                let pan = if tick == 0 {
                    0.0
                } else {
                    self.rng.range(-0.3, 0.3)
                };
                self.drum(accent * mix(0.56, 0.95, energy), pan, 0.0);
            }
            let (note, force, ring) = match tick {
                0 | 6 => (self.chord[0] as i32 + 12, 0.66, 1.3),
                8 => (self.chord[3] as i32, 0.5, 0.8),
                _ => (self.chord[2] as i32, 0.52, 0.9),
            };
            let pan = if tick.is_multiple_of(6) { -0.2 } else { 0.36 };
            let late = self.rng.range(0.0, 0.006);
            self.string(self.pitch(note), force, ring, 0.46, pan, late);
            if tick == 0 {
                self.string(self.pitch(self.chord[0] as i32), 0.72, 2.0, 0.3, 0.0, 0.0);
            }
        } else if self.rng.chance(0.18 + 0.5 * energy) {
            let force = self.rng.range(0.16, 0.34) * mix(0.8, 1.2, energy);
            let pan = self.rng.range(0.2, 0.6);
            self.skin(force, pan);
        }
        if self.bar % 4 == 3 && (6..9).contains(&tick) {
            self.skin(0.3 + 0.12 * (tick - 6) as f32, -0.4);
        }
    }

    fn string(&mut self, hz: f32, force: f32, ring: f32, bright: f32, pan: f32, wait: f32) {
        self.plucks.strike(Pluck {
            hz,
            force,
            ring,
            bright: bright + 0.1 * self.rng.noise(),
            pan,
            send: 0.36,
            wait: wait + self.rng.unit() * 0.004,
        });
    }

    /// Great drum, felt more than heard.
    fn drum(&mut self, force: f32, pan: f32, wait: f32) {
        let tune = 1.0 + 0.025 * self.rng.noise();
        for g in [
            Grain::tone(104.0 * tune, 53.0 * tune, 0.045)
                .env(0.0015, 0.01, 1.05)
                .drive(1.7)
                .gain(0.40),
            Grain::tone(163.0 * tune, 92.0 * tune, 0.03)
                .env(0.001, 0.0, 0.42)
                .gain(0.22),
            Grain::partial(141.0 * tune)
                .env(0.001, 0.0, 0.26)
                .gain(0.13),
            Grain::noise(Source::Low, 900.0, 260.0, 0.03, 0.7)
                .env(0.0008, 0.002, 0.11)
                .gain(0.20 * force),
        ] {
            let gain = g.gain * force;
            self.drums.add(g.gain(gain).after(wait).side(pan).wet(0.34));
        }
    }

    /// Hand drum.
    fn skin(&mut self, force: f32, pan: f32) {
        let tune = 1.0 + 0.04 * self.rng.noise();
        for g in [
            Grain::tone(236.0 * tune, 186.0 * tune, 0.02)
                .env(0.001, 0.0, 0.24)
                .gain(0.34),
            Grain::partial(318.0 * tune)
                .env(0.001, 0.0, 0.13)
                .gain(0.16),
            Grain::noise(Source::Band, 1900.0, 1300.0, 0.02, 0.9)
                .env(0.0008, 0.0, 0.06)
                .gain(0.13),
        ] {
            let gain = g.gain * force;
            self.drums.add(g.gain(gain).side(pan).wet(0.26));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_phrase_fills_its_bars() {
        for (melody, harmony) in [
            (LANTERN, LANTERN_HARMONY),
            (WAKE, WAKE_HARMONY),
            (HUNT, HUNT_HARMONY),
            (EMBER, EMBER_HARMONY),
        ] {
            let mut eighths = 0;
            for (_, length) in melody {
                // No note is tied across a bar line, so each bar can stand alone.
                assert!(eighths % 6 + *length as usize <= 6);
                eighths += *length as usize;
            }
            assert_eq!(eighths, harmony.len() * 6);
        }
    }

    #[test]
    fn long_notes_belong_to_their_chord() {
        for (melody, harmony) in [
            (LANTERN, LANTERN_HARMONY),
            (WAKE, WAKE_HARMONY),
            (HUNT, HUNT_HARMONY),
            (EMBER, EMBER_HARMONY),
        ] {
            let mut at = 0;
            for (midi, length) in melody {
                let chord = &harmony[at / 6];
                at += *length as usize;
                if *midi == 0 || *length < 4 {
                    continue;
                }
                // Nothing held may grind a semitone against an inner part.
                for part in &chord[1..] {
                    let apart = (*midi as i32 - *part as i32).rem_euclid(12);
                    assert!(apart != 1, "{midi} over {chord:?}");
                }
            }
        }
    }

    /// Each instrument alone, so the balance can be read and held.
    #[test]
    fn the_ensemble_is_balanced() {
        for (name, danger, seconds) in [("calm", 0.0, 150), ("hunt", 1.0, 60)] {
            let mut m = Music::new(48_000.0);
            let scene = Scene {
                speed: 0.5,
                storm: 0.1,
                danger,
                cargo: 0.5,
            };
            let mut heard = [(0.0f32, 0usize, 0.0f32); 5];
            let mut blocks = 0;
            for _ in 0..seconds * 48_000 / BLOCK {
                m.conduct(&scene);
                blocks += 1;
                for (i, (sum, count, peak)) in heard.iter_mut().enumerate() {
                    let (mut d, mut s) = (Bus::new(), Bus::new());
                    match i {
                        0 => m.section.render(&mut d, &mut s),
                        1 => m.plucks.render(&mut d, &mut s),
                        2 => m.flute.render(&mut d, &mut s),
                        3 => m.bow.render(&mut d, &mut s),
                        _ => m.drums.render(&mut d, &mut s),
                    }
                    let e = d.l.iter().chain(&d.r).map(|x| x * x).sum::<f32>() / (2 * BLOCK) as f32;
                    *peak = d.l.iter().chain(&d.r).fold(*peak, |a, x| a.max(x.abs()));
                    // Level while sounding, not diluted by the rests.
                    if e > 1.0e-7 {
                        *sum += e;
                        *count += 1;
                    }
                }
            }
            let db = |x: f32| 20.0 * x.max(1.0e-9).log10();
            let level = heard.map(|(sum, count, _)| db((sum / count.max(1) as f32).sqrt()));
            // Soloists sit above the section, and no single player comes near full scale.
            assert!(
                level[2] > level[0] && level[3] > level[0],
                "{name} {level:?}"
            );
            assert!(heard.iter().all(|h| db(h.2) < -3.0), "{name} {heard:?}");
            if danger > 0.5 {
                assert!(
                    level[4] > level[2] && level[4] > level[0],
                    "{name} {level:?}"
                );
            }
            for (part, (sum, count, peak)) in ["section", "plucks", "flute", "bow", "drums"]
                .iter()
                .zip(heard)
            {
                println!(
                    "{name} {part:8} rms {:6.1} peak {:6.1} sounding {:3.0} %",
                    db((sum / count.max(1) as f32).sqrt()),
                    db(peak),
                    100.0 * count as f32 / blocks as f32
                );
            }
        }
    }

    #[test]
    fn danger_starts_the_hunt_and_calm_returns() {
        let mut m = Music::new(48_000.0);
        let mut scene = Scene::default();
        let run = |m: &mut Music, scene: &Scene, seconds: usize| {
            for _ in 0..seconds * 48_000 / BLOCK {
                let (mut d, mut s) = (Bus::new(), Bus::new());
                m.render(scene, &mut d, &mut s);
            }
        };
        run(&mut m, &scene, 20);
        assert!(!m.hunted);
        scene.danger = 0.9;
        run(&mut m, &scene, 2);
        assert!(m.hunted);
        scene.danger = 0.0;
        run(&mut m, &scene, 4);
        assert!(!m.hunted && m.piece.harmony.len() == 4);
    }
}
