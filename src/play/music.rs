use super::*;
/// 「宵火航路」, sung when the twentieth light comes home and in the exhibition.
pub const THEME: u8 = 3;
/// 「ただいま　みなとの灯」, sung at every other homecoming.
pub const HOMECOMING: u8 = 10;
/// 「Red Is the Rope」, preferred while a storm blows.
pub const STORM_SONG: u8 = 11;
/// 「五更かぞえ唄」, a working song that joins the rotation once six lights are home.
pub const COUNTING: u8 = 12;
/// 「暁の引き潮」, an instrumental heard once each dawn.
pub const DAWN: u8 = 13;
/// Songs that the crew may strike up on their own while sailing, in turn.
pub const ROTATION: [u8; 9] = [0, 1, 4, COUNTING, 9, 5, 8, STORM_SONG, THEME];
/// Seconds of calm water before the crew sings without being asked.
pub const STEADY: f32 = 20.;
/// Songs that have a key of their own in the songbook: 1 to 0, - and =. Arrows reach every song.
pub const HOTKEYS: usize = 12;
#[derive(Default)]
pub struct Songbook {
    pub id: Option<u8>,
    pub clock: f32,
    pub start: u64,
    pub quiet: f32,
    pub chorus: u8,
    pub tap: u32,
    pub streak: u32,
    pub marks: u32,
    pub total: u32,
    pub excellent: f32,
    pub voyage_bonus: f32,
    pub recent_beat: i32,
    pub stage: bool,
    pub reply: Option<(&'static str, f32)>,
    pub last: u8,
    stable: f32,
    next: u8,
    peer_taps: [u32; 3],
    last_good: f32,
    repeat_at: f32,
    /// The chart whose dawn has had its song.
    dawn: Option<u32>,
}
impl Songbook {
    pub fn new() -> Self {
        Self {
            last: u8::MAX,
            ..Default::default()
        }
    }
    pub fn stamp(&self) -> (u8, u64) {
        (self.id.map_or(0, |id| id + 1), self.start)
    }
}
impl Voyage {
    /// The playing recording takes precedence over a different highlighted row.
    pub(crate) fn book_maker(&self) -> &'static str {
        let id = self.songs.id.unwrap_or(self.selected) as usize;
        LIST[id.min(LIST.len() - 1)].maker
    }
    pub fn song_open(&self, id: u8) -> bool {
        let track = &LIST[(id as usize).min(LIST.len() - 1)];
        self.sample || self.demo() || track.unlock <= self.collected
    }
    pub(super) fn sing(&mut self, id: u8, offset: f32, stage: bool) {
        self.songs.id = Some(id);
        self.songs.clock = offset;
        self.songs.repeat_at = offset + 1.;
        self.songs.stage = stage;
        self.songs.start = self.display.tick.saturating_sub((offset * 60.) as u64);
        self.songs.recent_beat = i32::MIN;
        self.songs.chorus = 0;
        self.songs.streak = 0;
        self.songs.marks = 0;
        self.songs.total = 0;
        self.songs.last = id;
        self.songs.stable = 0.;
        self.songs.quiet = 0.;
        self.songs.reply = None;
        self.songs.excellent = 0.;
        let gain = if stage { 0.93 } else { 0.78 };
        self.sounds.push(Sound::Sing(id, offset, gain, 0.72));
    }
    pub(super) fn request_song(&mut self, id: u8) {
        if self.crew.role == Role::Guest {
            self.toast("船長が選曲します　拍子は全員で");
            return;
        }
        if !self.song_open(id) {
            self.toast(format!(
                "あと {} 灯を届けると解禁",
                LIST[id as usize].unlock - self.collected
            ));
            return;
        }
        self.sing(id, 0., self.page == Page::Tavern);
    }
    pub(super) fn silence(&mut self, fade: f32) {
        self.sounds.push(Sound::Hush(fade));
        self.songs.id = None;
        self.songs.quiet = 17.;
        self.songs.stable = 0.;
        self.songs.chorus = 0;
    }
    pub(super) fn next_song(&mut self) {
        let order = ROTATION;
        for _ in 0..order.len() {
            let i = order[self.songs.next as usize % order.len()];
            self.songs.next = self.songs.next.wrapping_add(1);
            if i != self.songs.last && self.song_open(i) {
                self.request_song(i);
                break;
            }
        }
    }
    pub(super) fn sync_song(&mut self, song: u8, start: u64, tick: u64, chorus: u8) {
        if song == 0 {
            if self.songs.id.is_some() {
                self.silence(0.66);
            }
            return;
        }
        let id = song - 1;
        let sec = (tick.saturating_sub(start) as f64 / 60.) as f32;
        if sec >= songs::LENGTH[id as usize] {
            return;
        }
        if self.songs.id != Some(id) || self.songs.start != start {
            self.sing(id, sec, self.page == Page::Tavern);
            self.songs.start = start;
        } else if (sec - self.songs.clock).abs() > 0.085 {
            let meter = songs::pulse(id as usize, sec).0 * 0.25;
            if meter.rem_euclid(1.) < 0.027 {
                self.sounds.push(Sound::Sing(id, sec, 0.78, 0.12));
                self.songs.clock = sec;
            }
        }
        if self.songs.chorus != chorus && chorus.count_ones() >= 2 {
            self.sounds.push(Sound::Cue(Cue::Bell, -0.15, 0.35));
        }
        self.songs.chorus = chorus;
    }
    pub(super) fn tap(&mut self) {
        let Some(id) = self.songs.id else {
            self.next_song();
            return;
        };
        let x = &mut self.songs;
        let (unit, gap) = songs::pulse(id as usize, x.clock);
        let beat = unit.round() as i32;
        if beat == x.recent_beat {
            return;
        }
        x.recent_beat = beat;
        x.total += 1;
        if gap < 0.128 {
            x.streak += 1;
            x.excellent = 0.28;
            x.marks += if gap < 0.062 { 100 } else { 60 };
            x.tap = x.tap.wrapping_add(1);
            x.chorus |= 1 << self.crew.seat;
            x.last_good = self.elapsed;
            x.reply = Some((if gap < 0.062 { "会心" } else { "見事" }, 0.42));
            self.sounds.push(Sound::Cue(
                if x.streak.is_multiple_of(4) {
                    Cue::Bell
                } else {
                    Cue::Ui
                },
                0.,
                0.57,
            ));
        } else {
            x.streak = 0;
            x.reply = Some(("もう一度", 0.36));
            self.sounds.push(Sound::Cue(Cue::Ui, 0., 0.14));
        }
    }
    pub(super) fn singing(&mut self, dt: f32) {
        if self.songs.id.is_some() {
            self.songs.clock += dt;
        }
        self.songs.quiet = (self.songs.quiet - dt).max(0.);
        self.songs.excellent = (self.songs.excellent - dt).max(0.);
        if let Some((_, life)) = &mut self.songs.reply {
            *life -= dt;
            if *life <= 0. {
                self.songs.reply = None;
            }
        }
        let f = &self.display;
        let danger = f
            .enemies
            .iter()
            .any(|e| e.pos().distance(f.ship.pos()) < 132.);
        let solo = self.crew.role == Role::Solo;
        if self.crew.role != Role::Guest {
            if self.elapsed - self.songs.last_good > 0.68 {
                self.songs.chorus = 0;
            }
            for (i, helper) in self.crew.helpers.iter().enumerate() {
                let tap = helper.beat();
                if self.songs.peer_taps[i] != tap {
                    self.songs.peer_taps[i] = tap;
                    if tap > 0 && self.songs.id.is_some() {
                        self.songs.chorus |= 2 << i;
                        self.songs.last_good = self.elapsed;
                        self.sounds
                            .push(Sound::Cue(Cue::Ui, (i as f32 - 1.) * 0.6, 0.58));
                    }
                }
            }
            let together = self.crew.mask.count_ones() >= 2
                && self.songs.chorus & self.crew.mask == self.crew.mask;
            if together || solo && self.songs.streak >= 4 && self.songs.excellent > 0. {
                self.songs.voyage_bonus = 5.;
            }
            self.songs.voyage_bonus = (self.songs.voyage_bonus - dt).max(0.);
        }
        if let Some(id) = self.songs.id {
            if self.songs.clock >= self.songs.repeat_at {
                self.songs.repeat_at = self.songs.clock + 1.;
                if self.songs.clock < songs::LENGTH[id as usize] - 0.5 {
                    self.sounds.push(Sound::Sing(
                        id,
                        self.songs.clock,
                        if self.songs.stage { 0.93 } else { 0.78 },
                        0.11,
                    ));
                }
            }
            if self.songs.clock >= songs::LENGTH[id as usize] {
                self.songs.id = None;
                self.songs.quiet = 16.;
                self.songs.chorus = 0;
                if self.page == Page::Tavern && self.songs.total > 0 {
                    self.toast(format!("杯拍子　{} 点", self.songs.marks));
                }
            } else if danger && !self.songs.stage && self.crew.role != Role::Guest {
                let beat = songs::pulse(id as usize, self.songs.clock).0;
                if beat.rem_euclid(1.) < 0.16 || dt > 0.07 {
                    self.silence(0.49);
                }
            }
            return;
        }
        if self.crew.role == Role::Guest
            || !self.prefs.automatic_songs
            || self.page != Page::Sail
            || self.songs.quiet > 0.
            || self.stress
        {
            return;
        }
        if self.demo() && self.showcase_clock < 0.5 && self.crowd == 0 {
            self.sing(3, 0., false);
            return;
        }
        // At dawn the ship may lie still in the harbour and still be at peace.
        let calm = !danger && f.alive() && (f.dawn() || f.sail > 0 && f.ship.speed > 3.6);
        if calm {
            self.songs.stable += dt;
        } else {
            self.songs.stable = 0.;
        }
        if self.songs.stable <= STEADY {
            return;
        }
        if f.dawn() {
            let seed = f.seed;
            if self.songs.dawn != Some(seed) && self.song_open(DAWN) {
                self.songs.dawn = Some(seed);
                self.request_song(DAWN);
            }
        } else if self.display.storm > 0.52 && self.song_open(STORM_SONG) {
            self.request_song(STORM_SONG);
        } else {
            self.next_song();
        }
    }
}
