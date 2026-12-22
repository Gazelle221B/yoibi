//! The sound of YOIBI: a stereo synthesizer that also sings, speaks and calls across the water.
//!
//! The same code feeds the native device callback and the browser's AudioWorklet. All memory is
//! reserved in [`Mixer::new`] and [`Clip::decode`]. Every other call on the mixer neither
//! allocates, locks nor blocks, and output depends only on the calls made, not on how `render` is
//! sliced. [`Mixer::render`] never frees memory either. A new clip can release an old one, so keep
//! a clone of each [`Clip`] outside the audio thread.
mod beds;
mod clip;
mod dsp;
mod effects;
mod grain;
mod horn;
mod music;
mod samples;
mod sea;
mod songs;
mod space;
mod speech;
mod stock;
mod strings;
mod tape;
mod winds;

pub use clip::{CLIP_RATE, Clip};
pub use horn::{HORN_SECONDS, horn_band, horn_profile};
pub use stock::{BEDS, Bed, POOLS, Pool, Stock, VARIANTS};

use beds::Beds;
use dsp::{BLOCK, Bus, Ramp, ease, mix};
use effects::Effects;
use horn::Horns;
use music::Music;
use samples::Samples;
use sea::Sea;
use songs::{Afar, Songs};
use space::{Output, Space};
use speech::Speech;
use tape::Tape;

/// One-shot events of the game.
#[derive(Clone, Copy, Debug)]
pub enum Cue {
    /// Canvas filling as the sails are set.
    Sail,
    /// The player's own gun.
    Cannon,
    /// A hostile gun across the water.
    EnemyCannon,
    /// A ball striking the sea.
    Splash,
    /// The player's hull struck.
    HullHit,
    /// A hostile ship struck.
    EnemyHit,
    /// A ship breaking up and going down.
    Sink,
    /// A drifting light taken aboard.
    Collect,
    /// Lights delivered to the lighthouse.
    Bank,
    Repair,
    /// Ship's bell.
    Bell,
    /// Horn call to the crew.
    Signal,
    Thunder,
    Ui,
}

/// The state of the voyage, each value 0..1.
#[derive(Clone, Copy, Debug, Default)]
struct Scene {
    speed: f32,
    storm: f32,
    danger: f32,
    cargo: f32,
}

/// Where the ship is, each value 0..1.
#[derive(Clone, Copy, Debug, Default)]
struct Place {
    /// Close to an island's shore.
    coast: f32,
    /// Close to the harbour.
    harbour: f32,
    /// Night rather than dawn.
    night: f32,
    /// The tavern is open on screen.
    tavern: f32,
}

/// What a recording does for a cue, when the pak has brought one.
struct Recorded {
    pool: Pool,
    /// Level of the recording, set so that the loudest 300 ms match the synthesized cue's
    /// (measured by `levels_with_the_pak` in the game's `speakers::extra`).
    level: f32,
    /// The gain the game gives this cue close by, against which a lower one is distance. Zero for
    /// cues that are always near.
    near: f32,
    /// How much of the synthesized cue still plays with it.
    synth: f32,
}

/// The cues a recording can play. Collect, Bank, Repair and Signal stay synthesized: they are
/// played in the harmony of the moment. Sail and Ui have no fitting recording.
fn recorded(cue: Cue) -> Option<Recorded> {
    let (pool, level, near, synth) = match cue {
        // The synthesized gun keeps some of its low thump beneath the recording.
        Cue::Cannon => (Pool::Cannon, 1.1, 0.0, 0.35),
        Cue::EnemyCannon => (Pool::EnemyCannon, 0.62, 1.0, 0.3),
        Cue::Splash => (Pool::Splash, 1.0, 0.84, 0.0),
        // Timber splitting in the synthesized hit adds to the recorded impact.
        Cue::HullHit => (Pool::Hit, 1.4, 0.0, 0.4),
        Cue::EnemyHit => (Pool::Hit, 1.05, 1.0, 0.4),
        Cue::Sink => (Pool::Sink, 1.4, 1.0, 0.5),
        Cue::Thunder => (Pool::Thunder, 0.58, 0.0, 0.0),
        Cue::Bell => (Pool::Bell, 1.1, 0.0, 0.0),
        _ => return None,
    };
    Some(Recorded {
        pool,
        level,
        near,
        synth,
    })
}

/// Lights that fill the hold.
const FULL_CARGO: f32 = 4.0;

pub struct Mixer {
    rate: f32,
    goal: Scene,
    now: Scene,
    place_goal: Place,
    place: Place,
    master_goal: f32,
    music_goal: f32,
    master: Ramp,
    music_level: Ramp,
    music: Music,
    sea: Sea,
    effects: Effects,
    samples: Samples,
    beds: Beds,
    tape: Tape,
    songs: Songs,
    afar: Afar,
    speech: Speech,
    horns: Horns,
    space: Space,
    output: Output,
    /// Gain of music and sea, pressed down by heavy cues.
    bed: Ramp,
    press: f32,
    press_now: f32,
    /// How far somebody speaking, and a horn, hold the rest down, 0..1.
    talk: f32,
    call: f32,
    room: Room,
    opening: f32,
    mixed: Bus,
    part: Bus,
    sung: Bus,
    send: Bus,
    part_send: Bus,
    ready: [f32; BLOCK * 2],
    cursor: usize,
}

/// What each part gives up for whoever should be heard.
struct Room {
    sea: Ramp,
    score: Ramp,
    song: Ramp,
    afar: Ramp,
}

/// Game state may carry NaN for a frame; it must never reach a filter.
fn unit(x: f32, otherwise: f32) -> f32 {
    if x.is_nan() {
        otherwise
    } else {
        x.clamp(0.0, 1.0)
    }
}

fn sided(pan: f32) -> f32 {
    if pan.is_nan() {
        0.0
    } else {
        pan.clamp(-1.0, 1.0)
    }
}

impl Mixer {
    /// Reserves everything needed to play at `sample_rate` (supported: 8 to 384 kHz).
    pub fn new(sample_rate: u32) -> Self {
        let rate = sample_rate.clamp(8_000, 384_000) as f32;
        Self {
            rate,
            goal: Scene::default(),
            now: Scene::default(),
            place_goal: Place::default(),
            place: Place::default(),
            master_goal: 1.0,
            music_goal: 1.0,
            master: Ramp::new(1.0),
            music_level: Ramp::new(1.0),
            music: Music::new(rate),
            sea: Sea::new(rate),
            effects: Effects::new(rate),
            samples: Samples::new(rate),
            beds: Beds::new(rate),
            tape: Tape::new(rate),
            songs: Songs::new(rate),
            afar: Afar::new(rate),
            speech: Speech::new(rate),
            horns: Horns::new(rate),
            space: Space::new(rate),
            output: Output::new(rate),
            bed: Ramp::new(1.0),
            press: 0.0,
            press_now: 0.0,
            talk: 0.0,
            call: 0.0,
            room: Room {
                sea: Ramp::new(1.0),
                score: Ramp::new(1.0),
                song: Ramp::new(1.0),
                afar: Ramp::new(1.0),
            },
            opening: 0.0,
            mixed: Bus::new(),
            part: Bus::new(),
            sung: Bus::new(),
            send: Bus::new(),
            part_send: Bus::new(),
            ready: [0.0; BLOCK * 2],
            cursor: BLOCK * 2,
        }
    }

    /// Describes the voyage. Call as often as convenient; the sound follows at its own pace.
    /// `speed`, `storm` and `danger` are 0..1, `cargo` is the number of lights aboard.
    pub fn set_scene(&mut self, speed: f32, storm: f32, danger: f32, cargo: u8) {
        self.goal = Scene {
            speed: unit(speed, self.goal.speed),
            storm: unit(storm, self.goal.storm),
            danger: unit(danger, self.goal.danger),
            cargo: (cargo as f32 / FULL_CARGO).min(1.0),
        };
    }

    /// Says where the ship is, each 0..1: how close to a shore and to the harbour, how deep in
    /// the night, and whether the tavern is open. Only recorded beds follow it.
    pub fn set_place(&mut self, coast: f32, harbour: f32, night: f32, tavern: f32) {
        let goal = self.place_goal;
        self.place_goal = Place {
            coast: unit(coast, goal.coast),
            harbour: unit(harbour, goal.harbour),
            night: unit(night, goal.night),
            tavern: unit(tavern, goal.tavern),
        };
    }

    /// Keeps a recording from the pak. Without any the mixer synthesizes everything, as before.
    /// One that replaces another may free it here, so do this away from the audio thread's
    /// deadline, as the feeder does.
    pub fn stock(&mut self, stock: Stock, clip: Clip) {
        match stock {
            Stock::Shot(pool, take) => self.samples.stock(pool, take, clip),
            Stock::Bed(bed) => self.beds.stock(bed, clip),
        }
    }

    /// Sets the overall and the music volume, each 0..1.
    pub fn set_volume(&mut self, master: f32, music: f32) {
        self.master_goal = unit(master, self.master_goal);
        self.music_goal = unit(music, self.music_goal);
    }

    /// Starts a one-shot. `pan` runs from -1 (left) to 1 (right), `gain` is 0..1.
    pub fn play(&mut self, cue: Cue, pan: f32, gain: f32) {
        let gain = unit(gain, 0.0);
        if gain == 0.0 {
            return;
        }
        let pan = sided(pan);
        let mut synth = 1.0;
        if let Some(r) = recorded(cue).filter(|r| self.samples.has(r.pool)) {
            let far = if r.near > 0.0 {
                1.0 - (gain / r.near).min(1.0)
            } else {
                0.0
            };
            self.samples.fire(r.pool, pan, gain * r.level, far);
            synth = r.synth;
        }
        let press = if synth > 0.0 {
            let tones = self.music.tones();
            self.effects
                .fire(cue, pan, gain * synth, tones, self.goal.cargo)
        } else {
            effects::weight(cue)
        };
        self.press = self.press.max(press * gain);
    }

    /// Sings `clip` once from `offset_secs`, trading places with the score or the song before it
    /// at equal power over `fade_secs`. It follows the master and music volumes.
    ///
    /// The score returns by itself over the last 1.2 seconds. An offset less than 0.25 seconds from
    /// the end means the song is over, which is the same as [`Mixer::hush`]. Asking again for the
    /// song that is playing, within 0.1 seconds of its place, only changes its gain.
    pub fn sing(&mut self, clip: Clip, offset_secs: f32, gain: f32, fade_secs: f32) {
        self.songs
            .sing(clip, offset_secs, unit(gain, 0.0), fade_secs);
    }

    /// Ends the song and brings the score back over `fade_secs`. Harmless when nothing is sung.
    /// Songs of other ships go on.
    pub fn hush(&mut self, fade_secs: f32) {
        self.songs.hush(fade_secs);
    }

    /// Speaks `clip` from `pan`, while music and sea make room. It follows the master volume only.
    /// Up to three voices overlap; a fourth cuts off the first.
    pub fn call(&mut self, clip: Clip, pan: f32, gain: f32) {
        self.speech.say(clip, sided(pan), unit(gain, 0.0));
    }

    /// Lets a nearby ship's song drift over the water. Lower `gain` is also darker, like distance.
    /// It follows the master and music volumes.
    ///
    /// Call this as often as convenient while the ship moves, with the offset of the moment: the
    /// same clip within a second of its place is turned and levelled, not restarted. A gain of 0
    /// lets it fade out. Three ships are heard at once; another replaces the faintest.
    pub fn distant(&mut self, clip: Clip, offset_secs: f32, pan: f32, gain: f32) {
        self.afar
            .hear(clip, offset_secs, sided(pan), unit(gain, 0.0));
    }

    /// Blows the brass fog horn of the ship `tag`. The same tag always gives the same call, which
    /// [`horn_profile`] draws. It follows the master volume only, and lower `gain` is also darker.
    /// Blowing again restarts the call, except within its first 0.2 seconds.
    pub fn horn(&mut self, tag: u32, pan: f32, gain: f32) {
        self.horns.blow(tag, sided(pan), unit(gain, 0.0));
    }

    /// Fills `out` with interleaved left/right samples in -1..1.
    pub fn render(&mut self, out: &mut [f32]) {
        let whole = out.len() & !1;
        let (frames, odd) = out.split_at_mut(whole);
        odd.fill(0.0);
        let mut done = 0;
        while done < frames.len() {
            if self.cursor == self.ready.len() {
                self.block();
                self.cursor = 0;
            }
            let n = (frames.len() - done).min(self.ready.len() - self.cursor);
            frames[done..done + n].copy_from_slice(&self.ready[self.cursor..self.cursor + n]);
            done += n;
            self.cursor += n;
        }
    }

    fn block(&mut self) {
        let block_rate = self.rate / BLOCK as f32;
        let glide = |now: &mut f32, goal: f32, rise: f32, settle: f32| {
            let time = if goal > *now { rise } else { settle };
            *now += (goal - *now) * ease(time, block_rate);
        };
        glide(&mut self.now.speed, self.goal.speed, 0.9, 1.4);
        glide(&mut self.now.storm, self.goal.storm, 2.6, 3.4);
        // Fear arrives quickly and leaves slowly.
        glide(&mut self.now.danger, self.goal.danger, 0.55, 3.2);
        glide(&mut self.now.cargo, self.goal.cargo, 0.8, 1.6);
        glide(&mut self.place.coast, self.place_goal.coast, 2.0, 2.5);
        glide(&mut self.place.harbour, self.place_goal.harbour, 2.0, 2.5);
        glide(&mut self.place.night, self.place_goal.night, 6.0, 6.0);
        // A door opens quickly.
        glide(&mut self.place.tavern, self.place_goal.tavern, 0.35, 0.6);
        glide(&mut self.press_now, self.press, 0.008, 0.06);
        self.press *= 1.0 - ease(0.32, block_rate);
        self.opening += (1.0 - self.opening) * ease(0.35, block_rate);
        let volume = |ramp: &mut Ramp, goal: f32| {
            let now = ramp.end();
            let next = now + (goal - now) * ease(0.04, block_rate);
            // Arrive exactly, so a muted game is digitally silent.
            ramp.aim(if (goal - next).abs() < 1.0e-4 {
                goal
            } else {
                next
            });
        };
        volume(&mut self.master, self.master_goal);
        volume(&mut self.music_level, self.music_goal);
        self.bed.aim((1.0 - self.press_now) * self.opening);

        self.mixed.clear();
        self.send.clear();
        self.sea.render(
            &self.now,
            self.beds.recorded(),
            &mut self.mixed,
            &mut self.send,
        );
        if self.place.tavern > 0.0 && self.beds.indoors() {
            // Inside, the sea is heard through the walls.
            let walls = 1.0 - 0.85 * self.place.tavern;
            for bus in [&mut self.mixed, &mut self.send] {
                bus.l
                    .iter_mut()
                    .chain(bus.r.iter_mut())
                    .for_each(|x| *x *= walls);
            }
        }
        self.beds.moments(&self.now, &self.place, &mut self.samples);
        self.beds.render(
            &self.now,
            &self.place,
            &self.tape,
            &mut self.mixed,
            &mut self.send,
        );
        self.part.clear();
        self.part_send.clear();
        self.music
            .render(&self.now, &mut self.part, &mut self.part_send);
        self.make_room(block_rate);
        for i in 0..BLOCK {
            let sea = self.room.sea.at(i);
            let score = self.songs.score().at(i) * self.room.score.at(i);
            self.mixed.l[i] *= sea;
            self.mixed.r[i] *= sea;
            self.send.l[i] *= sea;
            self.send.r[i] *= sea;
            self.part.l[i] *= score;
            self.part.r[i] *= score;
            self.part_send.l[i] *= score;
            self.part_send.r[i] *= score;
        }
        // A finished recording has its own space. It stays out of the one at sea.
        self.sung.clear();
        self.songs.render(&self.tape, &mut self.sung);
        for i in 0..BLOCK {
            let song = self.room.song.at(i);
            self.part.l[i] += self.sung.l[i] * song;
            self.part.r[i] += self.sung.r[i] * song;
        }
        self.afar.render(
            &self.tape,
            &self.room.afar,
            &mut self.part,
            &mut self.part_send,
        );
        // The hunt is dense. It gives way so that the guns stay the loudest thing at sea.
        let room = mix(1.0, 0.76, self.now.danger);
        for i in 0..BLOCK {
            let bed = self.bed.at(i);
            let music = bed * self.music_level.at(i) * room;
            self.mixed.l[i] = self.mixed.l[i] * bed + self.part.l[i] * music;
            self.mixed.r[i] = self.mixed.r[i] * bed + self.part.r[i] * music;
            self.send.l[i] = self.send.l[i] * bed + self.part_send.l[i] * music;
            self.send.r[i] = self.send.r[i] * bed + self.part_send.r[i] * music;
        }
        self.effects.render(&mut self.mixed, &mut self.send);
        self.samples
            .render(&self.tape, &mut self.mixed, &mut self.send);
        self.horns.render(&mut self.mixed, &mut self.send);
        self.speech
            .render(&self.tape, &mut self.mixed, &mut self.send);
        self.space.render(&self.send, &mut self.mixed);
        self.output
            .render(&mut self.mixed, &self.master, &mut self.ready);
    }

    /// Words come first, then horns, then the song aboard, then songs far away, then the score.
    fn make_room(&mut self, block_rate: f32) {
        let goal = if self.speech.speaking() { 1.0 } else { 0.0 };
        // Down before the first vowel, back without hurry.
        let time = if goal > self.talk { 0.045 } else { 0.38 };
        let talk = self.talk + (goal - self.talk) * ease(time, block_rate);
        self.talk = if talk < 1.0e-4 { 0.0 } else { talk };
        self.call = horn::yielding(self.call, self.horns.pressure(), block_rate);
        let (talk, call) = (self.talk, self.call);
        let near = self.afar.presence().min(1.0);
        self.room.sea.aim(1.0 - 0.38 * talk);
        self.room
            .score
            .aim((1.0 - 0.52 * talk) * (1.0 - 0.30 * call) * (1.0 - 0.55 * near));
        self.room
            .song
            .aim((1.0 - 0.62 * talk) * (1.0 - 0.30 * call));
        self.room
            .afar
            .aim((1.0 - 0.62 * talk) * (1.0 - 0.30 * call) * (1.0 - 0.60 * self.songs.presence()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limiter_is_for_guns_not_for_music() {
        for danger in [0.0, 1.0] {
            let mut m = Mixer::new(48_000);
            m.set_scene(0.8, 0.5, danger, 3);
            let (mut least, mut busy, blocks) = (1.0f32, 0, 90 * 48_000 / BLOCK);
            for _ in 0..blocks {
                m.block();
                least = least.min(m.output.gain());
                busy += (m.output.gain() < 0.97) as usize;
            }
            let share = busy as f32 / blocks as f32;
            println!(
                "danger {danger}: least gain {least:.2}, working {:.1} %",
                share * 100.0
            );
            assert!(least > 0.7 && share < 0.03, "{least} {share}");
        }
    }

    fn noise(seconds: f32, stereo: bool, seed: u32) -> Clip {
        let mut rng = dsp::Rng::new(seed);
        let n = (seconds * 48_000.0) as usize * (1 + stereo as usize);
        let pcm: Vec<i16> = (0..n).map(|_| (rng.noise() * 6000.0) as i16).collect();
        Clip::from_pcm(&pcm, stereo).unwrap()
    }
    fn listen(m: &mut Mixer, seconds: f32) -> Vec<f32> {
        let mut out = vec![0.0; (seconds * 48_000.0) as usize * 2];
        m.render(&mut out);
        out
    }

    #[test]
    fn without_recordings_the_place_changes_nothing() {
        let mut plain = Mixer::new(48_000);
        let mut placed = Mixer::new(48_000);
        for m in [&mut plain, &mut placed] {
            m.set_scene(0.6, 0.7, 0.3, 2);
        }
        placed.set_place(1.0, 1.0, 1.0, 1.0);
        for m in [&mut plain, &mut placed] {
            m.play(Cue::Cannon, 0.2, 0.8);
            m.play(Cue::Thunder, -0.3, 1.0);
        }
        assert_eq!(listen(&mut plain, 3.0), listen(&mut placed, 3.0));
    }

    #[test]
    fn recordings_play_the_cues_they_have_and_the_rest_is_synthesized() {
        let mut m = Mixer::new(48_000);
        m.set_scene(0.0, 0.0, 0.0, 0);
        m.stock(Stock::Shot(Pool::Splash, 0), noise(0.5, false, 1));
        let quiet = |m: &mut Mixer| listen(m, 1.0).iter().map(|x| x * x).sum::<f32>();
        let bed = quiet(&mut m);
        m.play(Cue::Splash, 0.0, 0.84);
        let splash = quiet(&mut m);
        assert!(splash > bed * 2.0, "{bed} {splash}");
        // The splash is a recording only now: no synthesized splash joins it.
        assert!(recorded(Cue::Splash).is_some_and(|r| r.synth == 0.0));
        assert!(recorded(Cue::Collect).is_none() && recorded(Cue::Ui).is_none());
        // A bed that is stocked follows the place.
        m.stock(Stock::Bed(Bed::Crowd), noise(2.0, true, 2));
        let sea = quiet(&mut m);
        m.set_place(0.0, 0.0, 0.0, 1.0);
        listen(&mut m, 2.0);
        let tavern = quiet(&mut m);
        assert!(tavern > sea * 2.0, "{sea} {tavern}");
    }

    #[test]
    fn the_limiter_rests_while_a_song_plays() {
        // Four sines per side at about -16 LUFS, as the recordings are mastered.
        let pcm: Vec<i16> = (0..40 * 96_000)
            .map(|i| {
                let t = (i / 2) as f32 / 48_000.0;
                let x: f32 = [98.0, 196.5, 294.2, 493.0]
                    .iter()
                    .map(|hz| dsp::sine((t * (hz + (i % 2) as f32)).fract()))
                    .sum();
                (x * 0.083 * 32_767.0) as i16
            })
            .collect();
        for danger in [0.0, 1.0] {
            let mut m = Mixer::new(48_000);
            m.set_scene(0.8, 0.5, danger, 3);
            m.sing(Clip::from_pcm(&pcm, true).unwrap(), 0.0, 1.0, 2.0);
            let (mut least, blocks) = (1.0f32, 36 * 48_000 / BLOCK);
            for _ in 0..blocks {
                m.block();
                least = least.min(m.output.gain());
            }
            println!("song, danger {danger}: least gain {least:.2}");
            assert!(least > 0.9, "{least}");
        }
    }
}
