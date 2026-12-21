//! The lookout's spoken lines. They follow the songs in [`songs::FILES`], in the order of
//! [`songs::CALLS`], so a line's recording number is [`FIRST`] plus its place there.
use super::*;

/// Recording number of the first spoken line. Every number below it is a song.
pub const FIRST: u8 = songs::LENGTH.len() as u8;
/// 「出航だ　北に明かりが見えるぞ」 at the first command of a voyage.
pub const DEPART: u8 = FIRST;
/// 「前方、岩礁！　舵を切って」
pub const REEF: u8 = FIRST + 1;
/// 「帆を上げろ！」 when full sail is set.
pub const HOIST: u8 = FIRST + 2;
/// 「敵が来るぞ！」 once a second light draws pursuers.
pub const FOES: u8 = FIRST + 3;
/// 「明かりをひとつ、もらったよ」
pub const ONE_LIGHT: u8 = FIRST + 4;
/// 「おかえり　今夜はおごるよ」 at a homecoming before dawn.
pub const WELCOME: u8 = FIRST + 5;
/// 「嵐が来るぞ　帆を畳め！」
pub const STORM: u8 = FIRST + 6;
/// 「船底に穴が開いた　修理を急げ！」
pub const LEAK: u8 = FIRST + 7;
/// 「一斉に、撃て！」
pub const VOLLEY: u8 = FIRST + 8;
/// 「また、あの灯台へ帰ろう」 when the ship goes down.
pub const LOST: u8 = FIRST + 9;
/// 「沈めたぞ！　寄せろ、灯をもらう」 for a pursuer sunk without a prize.
pub const SUNK: u8 = FIRST + 10;
/// 「穴は塞いだ　まだ走れる」 when a repair has made the hull whole.
pub const MEND: u8 = FIRST + 11;
/// 「満載だ　灯台へ舵を取れ」 when the hold is full, before any other word about the light.
pub const FULL: u8 = FIRST + 12;
/// 「夜が明けるぞ　二十の灯、みな届いた」 when the twentieth light comes home.
pub const MORN: u8 = FIRST + 13;

/// Seconds each line is heard, in the order of [`songs::CALLS`]. Its caption stays as long.
pub const SECONDS: [f32; 14] = [
    3.5, 3.2, 1.6, 1.4, 2.3, 2.6, 2.8, 3.7, 1.8, 3.4, 3.9, 3.1, 3.8, 5.0,
];
/// Seconds after a line ends before the same line may be said again.
pub const REST: f32 = 4.;

/// The place of a recording among the lines, if it is one.
pub fn index(id: u8) -> Option<usize> {
    (id as usize)
        .checked_sub(FIRST as usize)
        .filter(|&i| i < SECONDS.len())
}

impl Voyage {
    /// Says a line and shows its caption. A line is not repeated while it is still fresh.
    pub(super) fn call(&mut self, id: u8, gain: f32) -> bool {
        if self.demo() && !self.stress {
            return false;
        }
        let Some(i) = index(id) else {
            return false;
        };
        if self.elapsed - self.said[i] < SECONDS[i] + REST {
            return false;
        }
        self.said[i] = self.elapsed;
        self.sounds.push(Sound::Voice(id, 0., gain));
        self.callout = Some((songs::CALLS[i], self.elapsed + SECONDS[i]));
        true
    }
    /// A line that may be left unsaid: it never talks over another.
    pub(super) fn remark(&mut self, id: u8, gain: f32) -> bool {
        if self.callout.is_some_and(|(_, end)| end > self.elapsed) {
            return false;
        }
        self.call(id, gain)
    }
}
