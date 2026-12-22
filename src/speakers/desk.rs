//! What should be heard, kept from the moment the game says so until it can be.
//!
//! States such as the weather, the volume and the song are remembered for as long as it takes, and
//! told again when a device comes back. Moments such as a cannon are worthless when late, so they
//! expire. The desk also decides which recordings to load and which to let go.
use super::Sound;
use super::feeder::Line;
use sound::Clip;

const COUNT: usize = crate::songs::FILES.len();
/// Recordings below this number are songs, the others are spoken lines.
const VOICES: usize = crate::songs::LENGTH.len();
/// Decoded songs kept at once, each up to 11 MB. Spoken lines are short and all stay. However many
/// songs the book holds, no more than these are in memory.
const SONGS: usize = 3;
/// Recordings on their way at once.
const LOADS: usize = 2;
/// Length of the longest recording in seconds: the most that a clip may hold.
const LONGEST: f64 = 60.0;
const _: () = assert!(VOICES < COUNT && COUNT <= u8::MAX as usize);
/// Seconds until a recording that could not be loaded is tried again.
const RETRY: f64 = 30.0;
/// Seconds without a callback after which the device counts as resting.
const STALL: f64 = 0.4;
/// The most that passes between two frames. While a tab is hidden, the voyage stands still too.
const HITCH: f64 = 0.5;
/// A song may be this many seconds off before it is worth a seek. The mixer ignores up to 0.1, and
/// must agree that a seek is one.
const DRIFT: f64 = 0.11;
/// Moments waiting for a device or a recording.
const WAITING: usize = 32;
const _: () = assert!(COUNT < super::EXTRA as usize);
/// Coast, harbour, night and tavern of a mixer that has not been told where it is.
const OPEN_SEA: (f32, f32, f32, f32) = (0.0, 0.0, 0.0, 0.0);

/// Work for whoever can fetch and decode recordings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Errand {
    Load(u8),
    /// Nobody wants it any more. It may still arrive.
    Drop(u8),
}

enum Slot {
    Empty,
    Coming,
    Here(Clip),
    Broken,
}

struct Berth {
    slot: Slot,
    /// Seconds since it was last wanted, or since it broke.
    age: f64,
}

/// A state and whether the mixer knows it.
struct Told<T> {
    value: T,
    told: bool,
}
impl<T: PartialEq> Told<T> {
    fn new(value: T) -> Self {
        Self { value, told: false }
    }
    fn set(&mut self, value: T) {
        if self.value != value {
            *self = Self::new(value);
        }
    }
}

struct Song {
    id: u8,
    /// The second that is heard now, or that should be.
    at: f64,
    gain: f32,
    fade: f32,
    told: bool,
    /// Frames the device had taken when `at` was true, once the mixer knows the song.
    anchor: Option<u32>,
}

/// The song of a ship nearby.
struct Far {
    at: f64,
    pan: f32,
    gain: f32,
    /// Seconds since the game last mentioned it.
    age: f64,
    told: bool,
}

struct Moment {
    sound: Sound,
    age: f64,
}

pub struct Desk {
    line: Option<Line>,
    last: f64,
    beats: u32,
    /// Seconds since the device last called.
    silence: f64,
    scene: Told<(f32, f32, f32, u8)>,
    place: Told<(f32, f32, f32, f32)>,
    volume: Told<(f32, f32)>,
    /// Recordings from the pak, and how many of them the mixer has.
    extras: Vec<(sound::Stock, Clip)>,
    extras_told: usize,
    hush: Option<f32>,
    song: Option<Song>,
    far: [Option<Far>; VOICES],
    waiting: Vec<Moment>,
    shelf: [Berth; COUNT],
    /// Why a recording could not be loaded, most recently.
    trouble: String,
}

fn seconds(x: f32) -> f64 {
    if x.is_finite() {
        x.max(0.0) as f64
    } else {
        0.0
    }
}

/// How long a moment is worth waiting for.
fn patience(sound: &Sound) -> f64 {
    match sound {
        Sound::Voice(..) => 3.0,
        Sound::Horn(..) => 0.6,
        _ => 0.25,
    }
}

impl Desk {
    pub fn new() -> Self {
        Self {
            line: None,
            last: f64::INFINITY,
            beats: 0,
            silence: f64::INFINITY,
            scene: Told::new((0.0, 0.0, 0.0, 0)),
            // A new mixer is already out at sea, by day, far from everything.
            place: Told {
                value: OPEN_SEA,
                told: true,
            },
            volume: Told::new((1.0, 1.0)),
            extras: Vec::new(),
            extras_told: 0,
            hush: None,
            song: None,
            far: Default::default(),
            waiting: Vec::with_capacity(WAITING),
            shelf: std::array::from_fn(|_| Berth {
                slot: Slot::Empty,
                age: 0.0,
            }),
            trouble: String::new(),
        }
    }

    /// Takes a newly opened device. Its mixer knows nothing yet.
    pub fn connect(&mut self, line: Line) {
        self.disconnect();
        self.beats = line.ring.beats();
        self.silence = f64::INFINITY;
        self.line = Some(line);
        for berth in &mut self.shelf {
            if matches!(berth.slot, Slot::Coming) {
                berth.slot = Slot::Empty;
            }
        }
    }

    fn disconnect(&mut self) {
        self.line = None;
        self.scene.told = false;
        self.place.told = self.place.value == OPEN_SEA;
        self.extras_told = 0;
        self.volume.told = false;
        self.hush = None;
        if let Some(song) = &mut self.song {
            song.told = false;
            song.anchor = None;
        }
        for far in self.far.iter_mut().flatten() {
            far.told = false;
        }
    }

    /// Whether sound comes out right now.
    pub fn live(&self) -> bool {
        self.line.is_some() && self.silence < STALL
    }

    /// Takes the sounds of one frame at `now` seconds and passes on what can be heard.
    pub fn pump(&mut self, now: f64, sounds: &mut Vec<Sound>) {
        // The first frame comes after infinity, which is no time at all.
        self.advance((now - self.last).clamp(0.0, HITCH));
        self.last = now;
        for sound in sounds.drain(..) {
            self.take(sound);
        }
        self.settle();
    }

    fn advance(&mut self, dt: f64) {
        if self.line.as_ref().is_some_and(|line| line.ring.closed()) {
            self.disconnect();
        }
        self.silence += dt;
        if let Some(line) = &self.line
            && line.ring.beats() != self.beats
        {
            self.beats = line.ring.beats();
            self.silence = 0.0;
        }
        if let Some(song) = &mut self.song {
            song.at += match (&mut song.anchor, &self.line) {
                (Some(anchor), Some(line)) => {
                    let taken = line.ring.taken();
                    let frames = taken.wrapping_sub(std::mem::replace(anchor, taken));
                    frames as f64 / line.rate as f64
                }
                _ => dt,
            };
        }
        for place in &mut self.far {
            if let Some(far) = place {
                far.at += dt;
                far.age += dt;
                if far.at > LONGEST || (far.told && far.age > 2.0) {
                    *place = None;
                }
            }
        }
        self.waiting.retain_mut(|moment| {
            moment.age += dt;
            moment.age <= patience(&moment.sound)
        });
        for berth in &mut self.shelf {
            berth.age += dt;
            if matches!(berth.slot, Slot::Broken) && berth.age > RETRY {
                berth.slot = Slot::Empty;
            }
        }
    }

    fn take(&mut self, sound: Sound) {
        match sound {
            Sound::Scene {
                speed,
                storm,
                danger,
                cargo,
            } => self.scene.set((speed, storm, danger, cargo)),
            Sound::Place {
                coast,
                harbour,
                night,
                tavern,
            } => self.place.set((coast, harbour, night, tavern)),
            // Only the desk hands recordings of the pak to the mixer.
            Sound::Stock(_) => {}
            Sound::Volume(master, music) => self.volume.set((master, music)),
            Sound::Hush(fade) => {
                self.song = None;
                self.hush = Some(fade);
            }
            Sound::Sing(id, at, gain, fade) if (id as usize) < VOICES => {
                let at = seconds(at);
                match &mut self.song {
                    // The same song at the same place: only its level can be new.
                    Some(song)
                        if song.id == id
                            && song.anchor.is_some()
                            && (song.at - at).abs() < DRIFT =>
                    {
                        if song.gain != gain {
                            (song.gain, song.fade, song.told) = (gain, fade, false);
                        }
                    }
                    song => {
                        *song = Some(Song {
                            id,
                            at,
                            gain,
                            fade,
                            told: false,
                            anchor: None,
                        });
                    }
                }
            }
            Sound::Distant(id, at, pan, gain) if (id as usize) < VOICES => {
                self.hear(sound, id as usize, at, pan, gain);
            }
            Sound::Voice(id, ..) if !(VOICES..COUNT).contains(&(id as usize)) => {}
            Sound::Sing(..) | Sound::Distant(..) => {}
            Sound::Cue(..) | Sound::Horn(..) | Sound::Voice(..) => {
                if self.waiting.len() == WAITING {
                    self.waiting.remove(0);
                }
                self.waiting.push(Moment { sound, age: 0.0 });
            }
        }
    }

    /// Several ships may sing the same song, so each is passed on at once. Only the loudest counts
    /// for what to load, and is kept until that has arrived.
    fn hear(&mut self, sound: Sound, id: usize, at: f32, pan: f32, gain: f32) {
        let clip = match &self.shelf[id].slot {
            Slot::Here(clip) => Some(clip),
            _ => None,
        };
        let told = self.live()
            && clip.is_some()
            && self
                .line
                .as_ref()
                .is_some_and(|line| line.tell(sound, clip));
        // A farewell that could not be told yet must not be forgotten.
        let matters = gain > 0.0 || (clip.is_some() && !told);
        let place = &mut self.far[id];
        if !matches!(place, Some(far) if far.age == 0.0 && far.gain >= gain) {
            *place = matters.then_some(Far {
                at: seconds(at),
                pan,
                gain,
                age: 0.0,
                told,
            });
        }
    }

    fn settle(&mut self) {
        let (live, want) = (self.live(), self.wanted());
        for (berth, want) in self.shelf.iter_mut().zip(want) {
            if want > 0.0 && !matches!(berth.slot, Slot::Broken) {
                berth.age = 0.0;
            }
        }
        let Some(line) = &self.line else { return };
        if !self.volume.told {
            let (master, music) = self.volume.value;
            self.volume.told = line.tell(Sound::Volume(master, music), None);
        }
        if !self.scene.told {
            let (speed, storm, danger, cargo) = self.scene.value;
            let scene = Sound::Scene {
                speed,
                storm,
                danger,
                cargo,
            };
            self.scene.told = line.tell(scene, None);
        }
        if !self.place.told {
            let (coast, harbour, night, tavern) = self.place.value;
            let place = Sound::Place {
                coast,
                harbour,
                night,
                tavern,
            };
            self.place.told = line.tell(place, None);
        }
        while let Some((stock, clip)) = self.extras.get(self.extras_told) {
            if !line.tell(Sound::Stock(*stock), Some(clip)) {
                break;
            }
            self.extras_told += 1;
        }
        if let Some(fade) = self.hush
            && line.tell(Sound::Hush(fade), None)
        {
            self.hush = None;
        }
        if !live {
            return;
        }
        if let Some(song) = &mut self.song
            && !song.told
        {
            match &self.shelf[song.id as usize].slot {
                Slot::Here(clip) => {
                    // The beat counts, so the mixer sings what is due when its sound is heard.
                    let at = song.at + line.ring.delay() as f64 / line.rate as f64;
                    let taken = line.ring.taken();
                    let sing = Sound::Sing(song.id, at as f32, song.gain, song.fade);
                    if line.tell(sing, Some(clip)) {
                        song.told = true;
                        song.anchor = Some(taken);
                    }
                }
                // The song before it has had its time all the same.
                Slot::Broken => {
                    self.hush = Some(song.fade);
                    self.song = None;
                }
                Slot::Empty | Slot::Coming => {}
            }
        }
        for (id, far) in self.far.iter_mut().enumerate() {
            if let Some(far) = far
                && !far.told
                && let Slot::Here(clip) = &self.shelf[id].slot
            {
                let sound = Sound::Distant(id as u8, far.at as f32, far.pan, far.gain);
                far.told = line.tell(sound, Some(clip));
            }
        }
        self.waiting.retain(|moment| {
            let clip = match moment.sound {
                Sound::Voice(id, ..) => match &self.shelf[id as usize].slot {
                    Slot::Here(clip) => Some(clip),
                    Slot::Broken => return false,
                    Slot::Empty | Slot::Coming => return true,
                },
                _ => None,
            };
            !line.tell(moment.sound, clip)
        });
    }

    /// How urgently each recording is wanted, 0 for not at all. No more than [`SONGS`] songs are,
    /// so what is loaded never pushes out what plays.
    fn wanted(&self) -> [f32; COUNT] {
        let mut want = [0.0; COUNT];
        want[VOICES..].fill(0.1);
        for moment in &self.waiting {
            if let Sound::Voice(id, ..) = moment.sound {
                want[id as usize] = 3.0;
            }
        }
        for (id, far) in self.far.iter().enumerate() {
            if let Some(far) = far
                && far.gain > 0.0
            {
                // Two ships at about the same distance must not take turns.
                let kept = matches!(self.shelf[id].slot, Slot::Here(_) | Slot::Coming);
                want[id] = 1.0 + far.gain.min(1.0) + if kept { 0.25 } else { 0.0 };
            }
        }
        if let Some(song) = &self.song {
            let id = song.id as usize;
            let length = match &self.shelf[id].slot {
                Slot::Here(clip) => clip.duration() as f64,
                _ => LONGEST,
            };
            if song.at < length {
                want[id] = 4.0;
            }
        }
        let songs = &mut want[..VOICES];
        while songs.iter().filter(|want| **want > 0.0).count() > SONGS {
            let least = songs.iter_mut().filter(|want| **want > 0.0);
            if let Some(least) = least.min_by(|a, b| a.total_cmp(b)) {
                *least = 0.0;
            }
        }
        want
    }

    /// The next thing to load or to give up. Ask again until there is none.
    pub fn errand(&mut self) -> Option<Errand> {
        self.line.as_ref()?;
        let want = self.wanted();
        let coming = |berth: &Berth| matches!(berth.slot, Slot::Coming);
        let stale = (0..COUNT).find(|id| coming(&self.shelf[*id]) && want[*id] == 0.0);
        if let Some(id) = stale {
            self.shelf[id].slot = Slot::Empty;
            return Some(Errand::Drop(id as u8));
        }
        if self.shelf.iter().filter(|berth| coming(berth)).count() >= LOADS {
            return None;
        }
        let id = (0..COUNT)
            .rev()
            .filter(|id| want[*id] > 0.0 && matches!(self.shelf[*id].slot, Slot::Empty))
            .max_by(|a, b| want[*a].total_cmp(&want[*b]))?;
        self.shelf[id].slot = Slot::Coming;
        Some(Errand::Load(id as u8))
    }

    /// Takes a recording, or word that there is none. What nobody waits for any more is still kept
    /// while there is room.
    pub fn receive(&mut self, id: u8, clip: Result<Clip, String>) {
        let Some(berth) = self.shelf.get_mut(id as usize) else {
            return;
        };
        match (clip, &berth.slot) {
            // The mixer knows a song by its samples, so the first copy stays.
            (_, Slot::Here(_)) => {}
            (Ok(clip), _) => berth.slot = Slot::Here(clip),
            (Err(reason), Slot::Coming) => {
                berth.slot = Slot::Broken;
                berth.age = 0.0;
                self.trouble = reason;
            }
            (Err(_), _) => {}
        }
        self.trim();
    }

    /// Takes the recordings of the pak, or word that there are none. Without them the mixer
    /// synthesizes everything, so a missing pak is no trouble.
    pub fn stocked(&mut self, extras: Result<Vec<(sound::Stock, Clip)>, String>) {
        if let Ok(extras) = extras {
            self.extras = extras;
            self.extras_told = 0;
        }
    }

    fn trim(&mut self) {
        let want = self.wanted();
        let here = |berth: &Berth| matches!(berth.slot, Slot::Here(_));
        while self.shelf[..VOICES].iter().filter(|b| here(b)).count() > SONGS {
            let order = |a: &usize, b: &usize| {
                let [x, y] = [a, b].map(|id| self.shelf[*id].age);
                want[*a].total_cmp(&want[*b]).then(y.total_cmp(&x))
            };
            let Some(id) = (0..VOICES)
                .filter(|id| here(&self.shelf[*id]))
                .min_by(order)
            else {
                return;
            };
            let gone = std::mem::replace(&mut self.shelf[id].slot, Slot::Empty);
            // Without its recording a ship could no longer be turned down.
            if let (Slot::Here(clip), Some(far), Some(line)) = (gone, &self.far[id], &self.line)
                && far.told
            {
                line.tell(
                    Sound::Distant(id as u8, far.at as f32, far.pan, 0.0),
                    Some(&clip),
                );
            }
        }
    }

    /// One line for the player about what comes out of the speakers.
    pub fn status(&self) -> String {
        let Some(line) = &self.line else {
            return "音を準備中".into();
        };
        if !self.live() {
            return "音は休止中".into();
        }
        let count = |range: std::ops::Range<usize>, broken: bool| {
            let berths = self.shelf[range].iter();
            berths
                .filter(|berth| match berth.slot {
                    Slot::Here(_) => !broken,
                    Slot::Broken => broken,
                    _ => false,
                })
                .count()
        };
        let rate = line.rate as f64 / 1000.0;
        let mut status = format!(
            "{rate} kHz・先行 {:.0} ms・途切れ {}・曲 {}・声 {}/{}",
            line.ring.filled() as f64 / rate,
            line.ring.gaps(),
            count(0..VOICES, false),
            count(VOICES..COUNT, false),
            COUNT - VOICES,
        );
        if !self.extras.is_empty() {
            status += &format!("・追加音 {}", self.extras.len());
        }
        let broken = count(0..COUNT, true);
        if broken > 0 {
            status += &format!("・読めない音 {broken} ({})", self.trouble);
        }
        status
    }
}

#[cfg(test)]
mod tests {
    use super::super::feeder::{Source, line};
    use super::super::ring::Tap;
    use super::*;

    /// A game, a desk and a device whose mixer is played by the test.
    struct Stage {
        desk: Desk,
        source: Source,
        ring: std::sync::Arc<super::super::ring::Ring>,
        tap: Tap,
        now: f64,
        errands: Vec<Errand>,
    }
    impl Stage {
        fn new() -> Self {
            let (line, source) = line(48_000);
            let ring = line.ring.clone();
            let mut desk = Desk::new();
            desk.connect(line);
            let tap = Tap::new(ring.clone());
            Self {
                desk,
                source,
                ring,
                tap,
                now: 5.0,
                errands: Vec::new(),
            }
        }
        /// One frame of a game at 50 fps, during which the device plays for as long.
        fn frame(&mut self, sounds: &[Sound]) -> Vec<Sound> {
            self.ring.push(&[0.1; 960 * 2]);
            self.tap.pour(&mut [0.0; 960 * 2], 2, |x| x);
            self.still(sounds)
        }
        /// The same while the device rests.
        fn still(&mut self, sounds: &[Sound]) -> Vec<Sound> {
            self.now += 0.02;
            self.desk.pump(self.now, &mut sounds.to_vec());
            while let Some(errand) = self.desk.errand() {
                self.errands.push(errand);
            }
            std::iter::from_fn(|| self.source.order())
                .map(|(sound, clip)| {
                    use Sound::{Distant, Sing, Stock, Voice};
                    let recorded = matches!(sound, Sing(..) | Voice(..) | Distant(..) | Stock(..));
                    assert_eq!(recorded, clip.is_some(), "{sound:?}");
                    sound
                })
                .collect()
        }
        fn wait(&mut self, seconds: f64) -> Vec<Sound> {
            (0..(seconds * 50.0).round() as usize)
                .flat_map(|_| self.frame(&[]))
                .collect()
        }
        fn bring(&mut self, id: u8) {
            self.desk.receive(id, Ok(clip()));
        }
        /// A stage on which nothing is left to load.
        fn ready() -> Self {
            let mut stage = Self::new();
            (VOICES as u8..COUNT as u8).for_each(|id| stage.bring(id));
            stage.frame(&[]);
            stage.frame(&[]);
            stage
        }
        fn songs(&self) -> Vec<usize> {
            let here = |id: &usize| matches!(self.desk.shelf[*id].slot, Slot::Here(_));
            (0..VOICES).filter(here).collect()
        }
    }
    /// Half a minute of next to nothing.
    fn clip() -> Clip {
        static CLIP: std::sync::OnceLock<Clip> = std::sync::OnceLock::new();
        CLIP.get_or_init(|| Clip::from_pcm(&vec![9; 30 * 48_000], false).unwrap())
            .clone()
    }
    fn near(x: f32, y: f32) -> bool {
        (x - y).abs() < 0.01
    }

    #[test]
    fn states_wait_for_a_device_and_moments_expire() {
        let mut desk = Desk::new();
        let mut sounds = vec![
            Sound::Volume(0.0, 0.5),
            Sound::Cue(sound::Cue::Cannon, 0.0, 1.0),
            Sound::Sing(2, 1.0, 1.0, 2.0),
        ];
        desk.pump(100.0, &mut sounds);
        assert!(sounds.is_empty() && desk.errand().is_none() && !desk.live());
        (1..=20).for_each(|i| desk.pump(100.0 + i as f64 * 0.1, &mut Vec::new()));
        let mut stage = Stage::new();
        let (line, source) = line(48_000);
        (stage.ring, stage.source) = (line.ring.clone(), source);
        stage.tap = Tap::new(stage.ring.clone());
        (stage.desk, stage.now) = (desk, 102.0);
        stage.desk.connect(line);
        let told = stage.still(&[]);
        assert!(
            matches!(
                told[..],
                [Sound::Volume(0.0, 0.5), Sound::Scene { cargo: 0, .. }]
            ),
            "{told:?}"
        );
        assert_eq!(stage.errands, [Errand::Load(2), Errand::Load(VOICES as u8)]);
        stage.bring(2);
        // Three seconds of the song have gone by meanwhile, and the cannon is history.
        let told = stage.frame(&[]);
        assert!(
            matches!(told[..], [Sound::Sing(2, at, 1.0, 2.0)] if near(at, 3.06)),
            "{told:?}"
        );
        assert!(stage.desk.live() && stage.wait(1.0).is_empty());
    }

    #[test]
    fn unchanged_states_are_told_once() {
        let mut stage = Stage::ready();
        let scene = |cargo| Sound::Scene {
            speed: 0.5,
            storm: 0.1,
            danger: 0.0,
            cargo,
        };
        assert_eq!(stage.frame(&[scene(1), Sound::Volume(0.5, 0.5)]).len(), 2);
        assert!(stage.frame(&[scene(1), Sound::Volume(0.5, 0.5)]).is_empty());
        // Only the last of several counts.
        let told = stage.frame(&[scene(1), scene(2), scene(3)]);
        assert!(matches!(told[..], [Sound::Scene { cargo: 3, .. }]));
    }

    #[test]
    fn a_new_song_discards_the_one_that_is_still_loading() {
        let mut stage = Stage::ready();
        stage.frame(&[Sound::Sing(0, 0.0, 1.0, 2.0)]);
        stage.errands.clear();
        stage.frame(&[Sound::Sing(1, 0.0, 1.0, 2.0)]);
        assert_eq!(stage.errands, [Errand::Drop(0), Errand::Load(1)]);
        // It arrives all the same, and is kept but not sung.
        stage.bring(0);
        assert!(stage.frame(&[]).is_empty());
        stage.bring(1);
        let told = stage.frame(&[]);
        assert!(matches!(told[..], [Sound::Sing(1, at, ..)] if near(at, 0.06)));
        assert_eq!(stage.songs(), [0, 1]);
        // Hush takes back whatever is still to come.
        stage.frame(&[Sound::Sing(5, 0.0, 1.0, 2.0)]);
        let told = stage.frame(&[Sound::Hush(1.0)]);
        assert!(matches!(told[..], [Sound::Hush(1.0)]));
        stage.bring(5);
        assert!(stage.wait(0.5).is_empty());
    }

    #[test]
    fn asking_again_changes_the_level_but_only_a_jump_seeks() {
        let mut stage = Stage::ready();
        stage.bring(0);
        assert_eq!(stage.frame(&[Sound::Sing(0, 4.0, 1.0, 2.0)]).len(), 1);
        for i in 1..200 {
            let wobble = if i % 2 == 0 { 0.08 } else { -0.08 };
            let at = 4.0 + i as f32 * 0.02 + wobble;
            assert!(stage.frame(&[Sound::Sing(0, at, 1.0, 2.0)]).is_empty());
        }
        let told = stage.frame(&[Sound::Sing(0, 8.05, 0.5, 0.3)]);
        assert!(
            matches!(told[..], [Sound::Sing(0, at, 0.5, 0.3)] if near(at, 8.02)),
            "{told:?}"
        );
        let told = stage.frame(&[Sound::Sing(0, 8.2, 0.5, 0.1)]);
        assert!(matches!(told[..], [Sound::Sing(0, at, 0.5, 0.1)] if near(at, 8.22)));
    }

    #[test]
    fn a_resting_device_holds_the_song_and_a_new_one_goes_on_with_it() {
        let mut stage = Stage::ready();
        stage.bring(0);
        stage.frame(&[Sound::Sing(0, 0.0, 1.0, 2.0)]);
        stage.wait(1.0);
        // The tab is hidden: no frames, then one much later.
        stage.now += 600.0;
        assert!(stage.still(&[]).is_empty() && !stage.desk.live());
        let shot = Sound::Cue(sound::Cue::Bell, 0.0, 1.0);
        assert!(stage.still(&[shot]).is_empty());
        let told = stage.frame(&[Sound::Sing(0, 1.05, 1.0, 2.0)]);
        assert!(matches!(told[..], [Sound::Cue(..)]), "{told:?}");
        // The device is lost, another is found.
        stage.ring.close();
        stage.still(&[]);
        assert!(!stage.desk.live() && stage.desk.status().contains("準備中"));
        let (line, source) = line(44_100);
        (stage.ring, stage.source) = (line.ring.clone(), source);
        stage.tap = Tap::new(stage.ring.clone());
        stage.desk.connect(line);
        let told = stage.frame(&[]);
        assert!(
            matches!(
                told[..],
                [Sound::Volume(..), Sound::Scene { .. }, Sound::Sing(0, at, ..)] if near(at, 1.08)
            ),
            "{told:?}"
        );
    }

    #[test]
    fn voices_wait_a_little_and_broken_files_hold_nothing_up() {
        let [first, second, fourth] = [0, 1, 3].map(|k| VOICES as u8 + k);
        let mut stage = Stage::new();
        stage.frame(&[]);
        stage.frame(&[Sound::Voice(fourth, -0.5, 1.0), Sound::Voice(3, 0.0, 1.0)]);
        assert_eq!(stage.errands, [Errand::Load(first), Errand::Load(second)]);
        stage.bring(first);
        stage.frame(&[]);
        assert_eq!(
            stage.errands[2],
            Errand::Load(fourth),
            "the one awaited first"
        );
        stage.wait(1.0);
        stage.bring(fourth);
        let told = stage.frame(&[]);
        assert!(matches!(told[..], [Sound::Voice(id, -0.5, 1.0)] if id == fourth));
        stage.frame(&[Sound::Voice(second, 0.0, 1.0)]);
        stage.wait(3.1);
        stage.bring(second);
        assert!(stage.frame(&[]).is_empty(), "too late to say it");

        let mut stage = Stage::ready();
        stage.bring(0);
        stage.frame(&[Sound::Sing(0, 0.0, 1.0, 1.0)]);
        stage.frame(&[Sound::Sing(1, 0.0, 1.0, 1.5)]);
        stage.desk.receive(1, Err("404".into()));
        let told = stage.wait(0.1);
        assert!(matches!(told[..], [Sound::Hush(1.5)]), "{told:?}");
        assert!(stage.desk.status().contains("読めない音 1"));
        stage.errands.clear();
        stage.frame(&[Sound::Sing(1, 0.0, 1.0, 1.5)]);
        assert!(stage.errands.is_empty());
        stage.wait(RETRY);
        stage.frame(&[Sound::Sing(1, 0.0, 1.0, 1.5)]);
        assert_eq!(stage.errands, [Errand::Load(1)]);
    }

    #[test]
    fn songs_far_away_are_loaded_by_loudness_within_the_limit() {
        let mut stage = Stage::ready();
        let fleet = |at: f32, gains: [f32; 5]| -> Vec<Sound> {
            let ship = |(id, gain)| Sound::Distant(id as u8, at, 0.1, gain);
            gains.into_iter().enumerate().map(ship).collect()
        };
        stage.frame(&[Sound::Sing(9, 0.0, 1.0, 2.0)]);
        stage.bring(9);
        let gains = [0.2, 0.5, 0.52, 0.1, 0.0];
        for i in 0..100 {
            stage.frame(&fleet(i as f32 * 0.02, gains));
            let coming: Vec<u8> = stage
                .errands
                .drain(..)
                .map(|errand| match errand {
                    Errand::Load(id) => id,
                    Errand::Drop(_) => panic!("{errand:?}"),
                })
                .collect();
            coming.into_iter().for_each(|id| stage.bring(id));
        }
        assert_eq!(stage.songs(), [1, 2, 9]);
        // A little closer is not enough to change places, much closer is. The one that leaves is
        // turned down first.
        let told = stage.frame(&fleet(2.0, [0.6, 0.5, 0.52, 0.1, 0.0]));
        assert!(stage.errands.is_empty());
        assert_eq!(told.len(), 2);
        stage.frame(&fleet(2.02, [0.9, 0.5, 0.52, 0.1, 0.0]));
        assert_eq!(stage.errands, [Errand::Load(0)]);
        stage.bring(0);
        assert_eq!(stage.songs(), [0, 2, 9]);
        let told = stage.frame(&[]);
        assert!(
            matches!(
                told[..],
                [Sound::Distant(1, _, _, 0.0), Sound::Distant(0, at, _, 0.9)] if near(at, 2.04)
            ),
            "{told:?}"
        );
    }

    #[test]
    fn two_ships_with_one_song_are_both_heard() {
        let mut stage = Stage::ready();
        let pair = [
            Sound::Distant(4, 1.0, -1.0, 0.8),
            Sound::Distant(4, 9.0, 1.0, 0.0),
        ];
        stage.frame(&pair);
        assert_eq!(stage.errands, [Errand::Load(4)]);
        stage.bring(4);
        let told = stage.frame(&pair);
        assert_eq!(told.len(), 2, "{told:?}");
        stage.errands.clear();
        stage.wait(3.0);
        assert!(stage.errands.is_empty() && stage.songs() == [4]);
    }

    #[test]
    fn the_last_songs_are_sung_and_the_last_lines_are_spoken() {
        assert_eq!(VOICES, crate::songs::LIST.len());
        assert_eq!(COUNT - VOICES, crate::songs::CALLS.len());
        assert!(
            crate::songs::LENGTH
                .iter()
                .all(|&s| s > 0.0 && s as f64 <= LONGEST)
        );
        let (song, line) = (VOICES as u8 - 1, COUNT as u8 - 1);
        let mut stage = Stage::ready();
        stage.errands.clear();
        // A song number is never spoken, and a line is never sung.
        stage.frame(&[
            Sound::Voice(song, 0.0, 1.0),
            Sound::Sing(line, 0.0, 1.0, 1.0),
        ]);
        assert!(stage.errands.is_empty() && stage.wait(0.1).is_empty());
        stage.frame(&[Sound::Sing(song, 0.0, 1.0, 1.0)]);
        assert_eq!(stage.errands, [Errand::Load(song)]);
        stage.bring(song);
        let told = stage.frame(&[Sound::Voice(line, 0.0, 1.0)]);
        assert!(
            matches!(told[..], [Sound::Sing(a, ..), Sound::Voice(b, ..)] if a == song && b == line),
            "{told:?}"
        );
    }

    #[test]
    fn a_longer_songbook_still_keeps_three_songs() {
        let mut stage = Stage::ready();
        for id in 0..VOICES as u8 {
            stage.frame(&[Sound::Sing(id, 0.0, 1.0, 0.5)]);
            let loads: Vec<u8> = stage
                .errands
                .drain(..)
                .filter_map(|errand| match errand {
                    Errand::Load(id) => Some(id),
                    Errand::Drop(_) => None,
                })
                .collect();
            loads.into_iter().for_each(|id| stage.bring(id));
            assert!(stage.songs().len() <= SONGS, "{:?}", stage.songs());
        }
        assert!(stage.songs().contains(&(VOICES - 1)));
    }

    #[test]
    fn a_flood_of_moments_stays_bounded() {
        let mut stage = Stage::ready();
        let bell = Sound::Cue(sound::Cue::Bell, 0.0, 1.0);
        assert_eq!(stage.frame(&[bell; 400]).len(), WAITING);
        assert!(stage.frame(&[]).is_empty());
    }

    #[test]
    fn the_pak_is_handed_over_once_per_mixer_and_the_place_when_it_matters() {
        use sound::{Bed, Pool, Stock};
        let mut stage = Stage::ready();
        let place = |tavern| Sound::Place {
            coast: 0.0,
            harbour: 0.0,
            night: 0.0,
            tavern,
        };
        // The open sea is where every mixer starts.
        assert!(stage.frame(&[place(0.0)]).is_empty());
        stage.desk.stocked(Err("no pak".into()));
        assert!(stage.frame(&[]).is_empty() && !stage.desk.status().contains("追加音"));
        let extras = vec![
            (Stock::Shot(Pool::Cannon, 0), clip()),
            (Stock::Bed(Bed::Deck), clip()),
        ];
        stage.desk.stocked(Ok(extras));
        let told = stage.frame(&[place(1.0)]);
        assert!(
            matches!(
                told[..],
                [
                    Sound::Place { tavern: 1.0, .. },
                    Sound::Stock(Stock::Shot(Pool::Cannon, 0)),
                    Sound::Stock(Stock::Bed(Bed::Deck))
                ]
            ),
            "{told:?}"
        );
        assert!(stage.frame(&[place(1.0)]).is_empty());
        assert!(stage.desk.status().contains("追加音 2"));
        // A new device has a new mixer, which hears all of it again.
        let (line, source) = line(48_000);
        (stage.ring, stage.source) = (line.ring.clone(), source);
        stage.tap = Tap::new(stage.ring.clone());
        stage.desk.connect(line);
        let told = stage.frame(&[]);
        let stocks = told.iter().filter(|s| matches!(s, Sound::Stock(_))).count();
        let places = told
            .iter()
            .filter(|s| matches!(s, Sound::Place { .. }))
            .count();
        assert_eq!((stocks, places), (2, 1), "{told:?}");
    }
}
