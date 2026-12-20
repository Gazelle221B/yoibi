//! Spoken calls. Everything else steps back while somebody speaks.
use crate::clip::Clip;
use crate::dsp::{BLOCK, Bus, Svf};
use crate::space::Ears;
use crate::tape::{Tape, Track, berth};
use std::f32::consts::FRAC_1_SQRT_2;

/// Room is held this long after the last audible sound, across the gaps between words.
const PAUSE: f32 = 0.35;

struct Mouth {
    track: Track,
    ears: Ears,
    floor: Svf,
    /// Order of arrival.
    turn: u32,
}

pub struct Speech {
    /// Three may speak at once. The fourth is room for one to break off.
    mouths: [Mouth; 4],
    turn: u32,
    hold: f32,
    rate: f32,
}
impl Speech {
    pub fn new(rate: f32) -> Self {
        Self {
            mouths: std::array::from_fn(|_| Mouth {
                track: Track::new(rate),
                ears: Ears::new(rate),
                floor: Svf::new(),
                turn: 0,
            }),
            turn: 0,
            hold: 0.0,
            rate,
        }
    }

    pub fn say(&mut self, clip: Clip, pan: f32, gain: f32) {
        if gain == 0.0 {
            return;
        }
        let staying = |mouth: &Mouth| mouth.track.live() && !mouth.track.leaving();
        if self.mouths.iter().filter(|m| staying(m)).count() == self.mouths.len() - 1
            && let Some(first) = self
                .mouths
                .iter_mut()
                .filter(|m| staying(m))
                .min_by_key(|m| m.turn)
        {
            first.track.stop(0.05);
        }
        let slot = berth(self.mouths.iter().map(|mouth| &mouth.track));
        self.turn += 1;
        let mouth = &mut self.mouths[slot];
        mouth.track.start(clip, 0, gain, 0.0);
        mouth.ears.face(pan);
        // Speech holds nothing useful down there, and the guns need the space.
        mouth.floor = Svf::at(95.0, 0.7, self.rate);
        mouth.turn = self.turn;
    }

    /// Whether the rest should make room.
    pub fn speaking(&self) -> bool {
        self.hold > 0.0
    }

    pub fn render(&mut self, tape: &Tape, dry: &mut Bus, send: &mut Bus) {
        self.hold = (self.hold - BLOCK as f32 / self.rate).max(0.0);
        let mut part = Bus::new();
        for mouth in self.mouths.iter_mut().filter(|mouth| mouth.track.live()) {
            mouth.track.render(tape, &mut part);
            let (mut x, mut peak) = ([0.0; BLOCK], 0.0f32);
            for (i, x) in x.iter_mut().enumerate() {
                let both = (part.l[i] + part.r[i]) * FRAC_1_SQRT_2;
                *x = mouth.floor.high(both);
                peak = peak.max(x.abs());
            }
            // Silence at either end of a clip must not hold the music down.
            if peak > 0.012 {
                self.hold = PAUSE;
            }
            mouth.ears.render(&x, 0.13, dry, send);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_is_made_for_words_not_for_silence() {
        const RATE: usize = 48_000;
        let tape = Tape::new(RATE as f32);
        let mut speech = Speech::new(RATE as f32);
        // Half a second of words, a breath, more words, then two seconds of nothing.
        let pcm: Vec<i16> = (0..RATE * 7 / 2)
            .map(|i| {
                let word = i < RATE / 2 || (RATE * 7 / 10..RATE * 3 / 2).contains(&i);
                if word {
                    ((i % 160) as i16 - 80) * 90
                } else {
                    0
                }
            })
            .collect();
        speech.say(Clip::from_pcm(&pcm, false).unwrap(), 0.0, 1.0);
        let heard: Vec<bool> = (0..RATE * 4 / BLOCK)
            .map(|_| {
                speech.render(&tape, &mut Bus::new(), &mut Bus::new());
                speech.speaking()
            })
            .collect();
        let at = |seconds: f32| heard[(seconds * RATE as f32) as usize / BLOCK];
        assert!(
            at(0.02) && at(0.6) && at(1.4) && at(1.7),
            "held across a breath"
        );
        assert!(!at(2.1) && !at(3.9), "free again before the clip ends");
    }

    #[test]
    fn the_fourth_voice_replaces_the_first() {
        let tape = Tape::new(48_000.0);
        let mut speech = Speech::new(48_000.0);
        for i in 0..8i16 {
            let clip = Clip::from_pcm(&[1000 + i; 96_000], false).unwrap();
            speech.say(clip, 0.0, 1.0);
            for _ in 0..60 {
                speech.render(&tape, &mut Bus::new(), &mut Bus::new());
            }
            let mut turns: Vec<u32> = speech
                .mouths
                .iter()
                .filter(|m| m.track.live())
                .map(|m| m.turn)
                .collect();
            turns.sort();
            let newest = i as u32 + 1;
            let want: Vec<u32> = (newest.saturating_sub(2).max(1)..=newest).collect();
            assert_eq!(turns, want);
        }
    }
}
