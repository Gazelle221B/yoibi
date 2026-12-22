//! Carries the game's sounds to whatever makes them audible, without ever keeping it waiting.
//!
//! Once per frame the game hands a list of [`Sound`]s to [`Speakers::pump`]. The [`desk`] keeps
//! what must not be lost while there is no device, and decides which recordings to load. The
//! [`feeder`] owns the mixer on a thread of its own and stays a few hundredths of a second ahead of
//! the device, whose callback only copies from a [`ring`].
//!
//! Windows plays through cpal in `device`, browsers through an AudioWorklet in `web`. Elsewhere the
//! game is silent.
mod desk;
#[cfg(windows)]
mod device;
#[cfg_attr(not(any(windows, target_arch = "wasm32")), allow(dead_code))]
mod extra;
#[cfg_attr(not(any(windows, target_arch = "wasm32")), allow(dead_code))]
mod feeder;
#[cfg(not(any(windows, target_arch = "wasm32")))]
mod mute;
#[cfg_attr(not(any(windows, target_arch = "wasm32")), allow(dead_code))]
mod ring;
#[cfg(target_arch = "wasm32")]
mod web;

use desk::Desk;
#[cfg(windows)]
use device::Outlet;
#[cfg(not(any(windows, target_arch = "wasm32")))]
use mute::Outlet;
#[cfg(target_arch = "wasm32")]
use web::Outlet;

/// A recording that has arrived, or the reason why it will not.
type Delivery = (u8, Result<sound::Clip, String>);
/// The recordings of the optional pak, or the reason why there are none.
type Extras = Result<Vec<(sound::Stock, sound::Clip)>, String>;
/// Number under which the pak travels the way the recordings do.
pub const EXTRA: u8 = u8::MAX;

/// What the game can ask for. Arguments follow the method of [`sound::Mixer`] of the same purpose,
/// with a number from [`crate::songs::FILES`] in place of each clip: the songs of
/// [`crate::songs::LIST`] first, then the spoken lines from [`crate::play::calls::FIRST`] on.
#[derive(Clone, Copy, Debug)]
pub enum Sound {
    /// The state of the voyage.
    Scene {
        speed: f32,
        storm: f32,
        danger: f32,
        cargo: u8,
    },
    /// Where the ship is, each 0..1. Only the recordings of the pak follow it.
    Place {
        coast: f32,
        harbour: f32,
        night: f32,
        tavern: f32,
    },
    /// A recording of the pak for the mixer to keep. Only the desk sends these.
    Stock(sound::Stock),
    /// Master and music, 0..1.
    Volume(f32, f32),
    /// Cue, pan, gain.
    Cue(sound::Cue, f32, f32),
    /// Song, second that should be heard at this moment, gain, fade. While the song is loading its
    /// time goes on, and another one takes its place.
    Sing(u8, f32, f32, f32),
    /// Line, pan, gain. It is given up when it cannot be spoken within three seconds.
    Voice(u8, f32, f32),
    /// Tag of the ship, pan, gain.
    Horn(u32, f32, f32),
    /// Song, second, pan, gain. Repeat it while the ship is near, and end with a gain of 0.
    Distant(u8, f32, f32, f32),
    /// Fade.
    Hush(f32),
}

pub struct Speakers {
    desk: Desk,
    outlet: Outlet,
    /// Why there is no device.
    trouble: Option<String>,
}

impl Speakers {
    /// Returns at once. Sound follows when a device has opened, in the browser after
    /// `enableAudio` of `web/audio.js`.
    pub fn new() -> Self {
        Self {
            desk: Desk::new(),
            outlet: Outlet::new(),
            trouble: None,
        }
    }

    /// Takes every command. Call it once per frame, also without any, because it keeps recordings
    /// coming too.
    pub fn pump(&mut self, commands: &mut Vec<Sound>) {
        while let Some(news) = self.outlet.opened() {
            match news {
                Ok(line) => {
                    self.desk.connect(line);
                    self.trouble = None;
                }
                Err(reason) => self.trouble = Some(reason),
            }
        }
        while let Some((id, clip)) = self.outlet.arrival() {
            self.desk.receive(id, clip);
        }
        while let Some(extras) = self.outlet.extras() {
            self.desk.stocked(extras);
        }
        self.desk.pump(self.outlet.now(), commands);
        while let Some(errand) = self.desk.errand() {
            self.outlet.run(errand);
        }
    }

    /// One line about the sound for the player.
    pub fn status(&self) -> String {
        match &self.trouble {
            Some(reason) => format!("音が出せない: {reason}"),
            None => self.desk.status(),
        }
    }

    /// Whether sound comes out right now. Songs and spoken lines may still be on their way.
    pub fn ready(&self) -> bool {
        self.desk.live()
    }
}

impl Default for Speakers {
    fn default() -> Self {
        Self::new()
    }
}
