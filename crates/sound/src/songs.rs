//! Songs: the one aboard, which takes the place of the score, and those of ships nearby.
use crate::clip::Clip;
use crate::dsp::{BLOCK, Bus, Drift, Ramp, Svf};
use crate::space::Ears;
use crate::tape::{Fade, Tape, Track, berth, frame};
use std::f32::consts::FRAC_1_SQRT_2;

/// A song hands back to the score over its last moments, so an abrupt ending is never heard.
const OUTRO: f32 = 1.2;
/// Time in which a track leaves when its place is needed.
const YIELD: f32 = 0.03;
/// With less than this many seconds to go, a song is not worth starting.
const REST: f32 = 0.25;

/// When a song of this length starts to end.
fn outro(length: f32) -> f32 {
    OUTRO.min(length * 0.25)
}

/// Two decks for the crossfade, and a third so that quick changes of mind do not click.
pub struct Songs {
    decks: [Track; 3],
    lead: Option<usize>,
    /// What is left of the procedural score.
    score: Fade,
    block_rate: f32,
}
impl Songs {
    pub fn new(rate: f32) -> Self {
        Self {
            decks: std::array::from_fn(|_| Track::new(rate)),
            lead: None,
            score: Fade::at(1.0),
            block_rate: rate / BLOCK as f32,
        }
    }

    pub fn sing(&mut self, clip: Clip, offset: f32, gain: f32, fade: f32) {
        // A song that is already over for this listener leaves the stage to the score.
        let Some(at) = frame(&clip, offset, REST) else {
            return self.hush(fade);
        };
        // Already here: stay, come back after a hush, or be left to end in peace.
        if let Some(i) = self.decks.iter().position(|d| d.follows(&clip, at, 0.1)) {
            let deck = &mut self.decks[i];
            if deck.left() > outro(deck.length()) {
                deck.keep(gain, fade);
                for (_, other) in self.decks.iter_mut().enumerate().filter(|(n, _)| *n != i) {
                    other.stop(fade);
                }
                self.lead = Some(i);
                self.score.settle(0.0, fade, self.block_rate);
            }
            return;
        }
        // The loudest deck takes the full crossfade. Any other is an older one, nearly gone.
        let loudest = (0..self.decks.len())
            .filter(|i| self.decks[*i].live())
            .max_by(|a, b| {
                let [a, b] = [a, b].map(|i| self.decks[*i].loudness());
                a.total_cmp(&b)
            });
        for (i, deck) in self.decks.iter_mut().enumerate() {
            if Some(i) == loudest {
                deck.cross(fade);
            } else {
                deck.stop(fade.min(YIELD));
            }
        }
        let slot = berth(self.decks.iter());
        self.decks[slot].start(clip, at, gain, fade);
        self.lead = Some(slot);
        self.score.go(0.0, fade, self.block_rate);
    }

    pub fn hush(&mut self, fade: f32) {
        self.decks.iter_mut().for_each(|deck| deck.stop(fade));
        self.lead = None;
        self.score.settle(1.0, fade, self.block_rate);
    }

    /// Gain of the procedural score during the block last rendered.
    pub fn score(&self) -> &Ramp {
        self.score.gain()
    }
    /// How far a song has taken over, 0..1.
    pub fn presence(&self) -> f32 {
        1.0 - self.score.gain().end()
    }

    pub fn render(&mut self, tape: &Tape, out: &mut Bus) {
        let mut part = Bus::new();
        for deck in self.decks.iter_mut().filter(|deck| deck.live()) {
            deck.render(tape, &mut part);
            for i in 0..BLOCK {
                out.l[i] += part.l[i];
                out.r[i] += part.r[i];
            }
        }
        if let Some(lead) = self.lead {
            let deck = &mut self.decks[lead];
            let left = deck.left();
            if left <= outro(deck.length()) {
                deck.stop(left);
                self.lead = None;
                self.score.go(1.0, left.max(0.4), self.block_rate);
            }
        }
        self.score.step();
    }
}

struct Ship {
    track: Track,
    ears: Ears,
    floor: Svf,
    haze: [Svf; 2],
    wind: Drift,
}

/// Songs carried over the water from other ships: small, dark, blurred by air and distance.
pub struct Afar {
    /// Three can be told apart. The fourth is room for one to leave.
    ships: [Ship; 4],
    rate: f32,
}
impl Afar {
    pub fn new(rate: f32) -> Self {
        Self {
            ships: std::array::from_fn(|i| Ship {
                track: Track::new(rate),
                ears: Ears::new(rate),
                floor: Svf::at(190.0, 0.7, rate),
                haze: [Svf::new(); 2],
                wind: Drift::new(0x0fa2 + i as u32 * 7919),
            }),
            rate,
        }
    }

    /// Starts a ship's song, or moves the one that is already playing there.
    pub fn hear(&mut self, clip: Clip, offset: f32, pan: f32, gain: f32) {
        let Some(at) = frame(&clip, offset, 1.0) else {
            return;
        };
        if let Some(ship) = self
            .ships
            .iter_mut()
            .find(|ship| ship.track.follows(&clip, at, 1.0))
        {
            ship.ears.turn(pan);
            if gain > 0.0 {
                ship.track.keep(gain, 0.6);
            } else {
                ship.track.stop(0.8);
            }
            return;
        }
        if gain == 0.0 {
            return;
        }
        let staying = |ship: &Ship| ship.track.live() && !ship.track.leaving();
        if self.ships.iter().filter(|s| staying(s)).count() == self.ships.len() - 1
            && let Some(faintest) = self
                .ships
                .iter_mut()
                .filter(|s| staying(s))
                .min_by(|a, b| a.track.loudness().total_cmp(&b.track.loudness()))
        {
            faintest.track.stop(0.3);
        }
        let slot = berth(self.ships.iter().map(|ship| &ship.track));
        let ship = &mut self.ships[slot];
        ship.track.start(clip, at, gain, 0.8);
        ship.ears.face(pan);
        ship.floor = Svf::at(190.0, 0.7, self.rate);
        ship.haze = [Svf::new(); 2];
    }

    /// The loudest ship, 0..1.
    pub fn presence(&self) -> f32 {
        self.ships
            .iter()
            .fold(0.0, |most, ship| most.max(ship.track.loudness()))
    }

    /// Adds every ship at `gain`.
    pub fn render(&mut self, tape: &Tape, gain: &Ramp, dry: &mut Bus, send: &mut Bus) {
        let mut part = Bus::new();
        for ship in self.ships.iter_mut().filter(|ship| ship.track.live()) {
            ship.track.render(tape, &mut part);
            // Air takes the treble first: the further, the darker.
            let clear = 720.0 + 2500.0 * ship.track.level();
            for (haze, spread) in ship.haze.iter_mut().zip([0.92, 1.1]) {
                haze.tune(clear * spread, 0.64, self.rate);
            }
            let gust = 1.0 - 0.32 * ship.wind.step(0.8 * BLOCK as f32 / self.rate);
            let mut x = [0.0; BLOCK];
            for (i, x) in x.iter_mut().enumerate() {
                let both = (part.l[i] + part.r[i]) * FRAC_1_SQRT_2;
                let thin = ship.floor.high(both);
                let hazy = ship.haze[0].low(thin);
                let far = ship.haze[1].low(hazy);
                *x = far * gust * gain.at(i) * 0.80;
            }
            ship.ears.render(&x, 0.75, dry, send);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::Rng;

    const RATE: f32 = 48_000.0;

    fn noise(seed: u32, seconds: f32) -> Clip {
        let mut rng = Rng::new(seed);
        let pcm: Vec<i16> = (0..(seconds * RATE) as usize * 2)
            .map(|_| (rng.noise() * 9000.0) as i16)
            .collect();
        Clip::from_pcm(&pcm, true).unwrap()
    }
    fn power(bus: &Bus) -> f32 {
        bus.l.iter().chain(&bus.r).map(|x| x * x).sum::<f32>() / (2 * BLOCK) as f32
    }
    fn blocks(seconds: f32) -> usize {
        (seconds * RATE) as usize / BLOCK
    }
    fn hear(songs: &mut Songs, tape: &Tape, seconds: f32) -> Vec<f32> {
        (0..blocks(seconds))
            .map(|_| {
                let mut bus = Bus::new();
                songs.render(tape, &mut bus);
                power(&bus)
            })
            .collect()
    }

    #[test]
    fn songs_cross_at_equal_power_and_give_the_score_back() {
        let (tape, mut songs) = (Tape::new(RATE), Songs::new(RATE));
        let full = (9000.0f32 / 32_767.0).powi(2) / 3.0;
        songs.sing(noise(1, 8.0), 0.0, 1.0, 1.0);
        for (i, power) in hear(&mut songs, &tape, 1.0).into_iter().enumerate() {
            let score = songs.score().end();
            assert!(power < full * 1.3, "{i} {power} {score}");
        }
        assert_eq!(songs.score().end(), 0.0);
        hear(&mut songs, &tape, 1.0);
        songs.sing(noise(2, 8.0), 0.0, 1.0, 2.0);
        let cross = hear(&mut songs, &tape, 2.5);
        for part in cross.chunks(75) {
            let here = 10.0 * (part.iter().sum::<f32>() / part.len() as f32 / full).log10();
            assert!(here.abs() < 0.4, "{here} dB in the crossfade");
        }
        assert_eq!(songs.decks.iter().filter(|d| d.live()).count(), 1);
        // Left alone, it ends by itself and the score is back.
        hear(&mut songs, &tape, 5.6);
        assert!(songs.lead.is_none() && songs.decks.iter().all(|d| !d.live()));
        assert_eq!(songs.score().end(), 1.0);
    }

    #[test]
    fn late_listeners_join_in_the_middle_or_not_at_all() {
        let (tape, mut songs) = (Tape::new(RATE), Songs::new(RATE));
        let pcm: Vec<i16> = (0..480_000).map(|i| (i / 48) as i16).collect();
        let clip = Clip::from_pcm(&pcm, false).unwrap();
        songs.sing(clip.clone(), 5.0, 1.0, 0.0);
        hear(&mut songs, &tape, 1.0);
        let mut bus = Bus::new();
        songs.render(&tape, &mut bus);
        let want = 6.0 * 1000.0 / 32_767.0 * FRAC_1_SQRT_2;
        assert!((bus.l[0] - want).abs() < 1.0e-3, "{} {want}", bus.l[0]);
        // Over before this listener arrived.
        songs.sing(clip, 10.0, 1.0, 0.2);
        hear(&mut songs, &tape, 0.3);
        assert_eq!(songs.score().end(), 1.0);
        assert!(songs.decks.iter().all(|d| !d.live()));
    }

    #[test]
    fn impatient_choosing_never_clicks_or_piles_up() {
        let (tape, mut songs) = (Tape::new(RATE), Songs::new(RATE));
        let low = |hz: f32| {
            let pcm: Vec<i16> = (0..480_000)
                .map(|i| ((i as f32 * hz / RATE * std::f32::consts::TAU).cos() * 9000.0) as i16)
                .collect();
            Clip::from_pcm(&pcm, false).unwrap()
        };
        let clips = [110.0, 130.0, 150.0, 170.0].map(low);
        let (mut last, mut jump, mut peak) = (0.0f32, 0.0f32, 0.0f32);
        for block in 0..blocks(6.0) {
            // A new choice every 80 ms, each with a three second fade.
            if block % 60 == 0 {
                let i = block / 60;
                songs.sing(clips[i % 4].clone(), 1.0 + i as f32 * 0.01, 1.0, 3.0);
            }
            let mut bus = Bus::new();
            songs.render(&tape, &mut bus);
            for x in bus.l {
                jump = jump.max((x - last).abs());
                peak = peak.max(x.abs());
                last = x;
            }
        }
        // 170 Hz at this level moves 0.0043 per sample.
        assert!(jump < 0.012 && peak < 0.35, "{jump} {peak}");
    }

    #[test]
    fn a_song_about_to_end_still_leaves_gently() {
        let (tape, mut songs) = (Tape::new(RATE), Songs::new(RATE));
        // A held level, so the gain can be read from the samples.
        let held = Clip::from_pcm(&[16_000; 96_000], false).unwrap();
        songs.sing(held, 0.0, 1.0, 0.0);
        hear(&mut songs, &tape, 1.2);
        // Five seconds are asked for, 0.8 are left.
        songs.sing(Clip::from_pcm(&[0; 480_000], false).unwrap(), 0.0, 1.0, 5.0);
        let (mut last, mut jump) = (None, 0.0f32);
        for _ in 0..blocks(1.0) {
            let mut bus = Bus::new();
            songs.render(&tape, &mut bus);
            for x in bus.l {
                jump = jump.max((x - last.unwrap_or(x)).abs());
                last = Some(x);
            }
        }
        assert!(jump < 2.0e-4 && last == Some(0.0), "{jump} {last:?}");
    }

    #[test]
    fn singing_the_same_place_again_changes_only_the_level() {
        let (tape, mut songs) = (Tape::new(RATE), Songs::new(RATE));
        let clip = noise(5, 9.0);
        for i in 0..40 {
            songs.sing(clip.clone(), i as f32 * 0.1, 0.5, 0.5);
            hear(&mut songs, &tape, 0.1);
        }
        assert_eq!(songs.decks.iter().filter(|d| d.live()).count(), 1);
    }

    #[test]
    fn asking_with_every_frame_until_the_end_is_one_song() {
        let (tape, mut songs) = (Tape::new(RATE), Songs::new(RATE));
        // A held level shows every change of gain.
        let held = Clip::from_pcm(&[16_000; 288_000], false).unwrap();
        let full = 16_000.0 / 32_767.0 * FRAC_1_SQRT_2;
        let (mut last, mut jump, mut peak) = (0.0f32, 0.0f32, 0.0f32);
        for block in 0..blocks(7.0) {
            let now = block as f32 * BLOCK as f32 / RATE;
            if (2.0..2.4).contains(&now) {
                songs.hush(1.0);
            } else if block % 12 == 0 {
                // Clocks are never quite in step.
                songs.sing(held.clone(), (now - 0.03).max(0.0), 1.0, 0.5);
            }
            let mut bus = Bus::new();
            songs.render(&tape, &mut bus);
            for x in bus.l {
                jump = jump.max((x - last).abs());
                peak = peak.max(x);
                last = x;
            }
            assert!(
                songs.decks.iter().filter(|d| d.live()).count() <= 1,
                "{now}"
            );
        }
        assert!(jump < 1.0e-3 && peak < full * 1.001, "{jump} {peak} {full}");
        assert_eq!(songs.score().end(), 1.0);
    }

    #[test]
    fn a_distant_song_is_dark_quiet_and_moves_with_its_ship() {
        let tape = Tape::new(RATE);
        let mut afar = Afar::new(RATE);
        let clip = noise(9, 12.0);
        let listen = |afar: &mut Afar, seconds: f32| {
            let (mut dry, mut far) = (Vec::new(), Bus::new());
            for _ in 0..blocks(seconds) {
                far.clear();
                afar.render(&tape, &Ramp::new(1.0), &mut far, &mut Bus::new());
                dry.push(far.clone());
            }
            dry
        };
        let level = |x: &[Bus], side: fn(&Bus) -> &[f32; BLOCK]| {
            x.iter().flat_map(side).map(|v| v * v).sum::<f32>().sqrt()
        };
        afar.hear(clip.clone(), 2.0, 0.8, 0.5);
        let right = listen(&mut afar, 2.0);
        assert!(level(&right, |b| &b.r) > 2.0 * level(&right, |b| &b.l));
        // White noise loses most of its treble: neighbouring samples become alike.
        let x: Vec<f32> = right.iter().flat_map(|b| b.r).collect();
        let step: f32 = x.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum();
        let all: f32 = x.iter().map(|v| v * v).sum();
        assert!(step / all < 0.12, "{}", step / all);
        assert!((all / x.len() as f32).sqrt() < 0.06);
        // The same song at the same place is the same ship, now to port.
        afar.hear(clip.clone(), 4.1, -0.8, 0.5);
        assert_eq!(afar.ships.iter().filter(|s| s.track.live()).count(), 1);
        listen(&mut afar, 1.5);
        let left = listen(&mut afar, 1.0);
        assert!(level(&left, |b| &b.l) > 2.0 * level(&left, |b| &b.r));
        // Out of reach.
        afar.hear(clip.clone(), 6.6, -0.8, 0.0);
        listen(&mut afar, 1.0);
        assert!(afar.ships.iter().all(|s| !s.track.live()) && afar.presence() == 0.0);
        // A crowd is held to three.
        for i in 0..9 {
            afar.hear(noise(20 + i, 12.0), 0.0, 0.0, 0.2 + 0.05 * i as f32);
            listen(&mut afar, 0.5);
        }
        let staying = |s: &&Ship| s.track.live() && !s.track.leaving();
        assert_eq!(afar.ships.iter().filter(staying).count(), 3);
    }
}
