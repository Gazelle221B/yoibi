//! Recorded sound: songs and spoken calls, decoded away from the audio thread.
use lewton::inside_ogg::OggStreamReader;
use lewton::samples::InterleavedSamples;
use std::fmt;
use std::io::Cursor;
use std::sync::Arc;

/// Frames per second of every clip. The mixer resamples for devices that run at another rate.
pub const CLIP_RATE: u32 = 48_000;
/// Longest clip, in frames: a minute, or 11 MB of stereo.
const LONGEST: usize = 60 * CLIP_RATE as usize;
/// Largest file, far above a minute at the highest Vorbis quality.
const HEAVIEST: usize = 8 << 20;

/// A decoded recording of 16-bit PCM, mono or stereo. Cloning shares the samples.
///
/// The last clone to go frees up to 11 MB. Keep one outside the audio thread for as long as the
/// mixer may play it, and that will never happen inside a callback.
#[derive(Clone)]
pub struct Clip {
    pcm: Arc<[i16]>,
    stereo: bool,
}

impl Clip {
    /// Decodes a complete Ogg Vorbis file: 48 kHz, one or two channels, at most 60 s and 8 MiB.
    ///
    /// This takes a noticeable moment, so call it from a worker. Files that are damaged, cut short
    /// or of another kind are refused with a reason.
    pub fn decode(ogg: &[u8]) -> Result<Clip, String> {
        let Survey { channels, frames } = survey(ogg)?;
        let mut reader = OggStreamReader::new(Cursor::new(ogg))
            .map_err(|e| format!("unreadable Vorbis headers: {e}"))?;
        let whole = frames * channels;
        let mut pcm: Vec<i16> = Vec::with_capacity(whole);
        while pcm.len() < whole {
            let packet = reader
                .read_dec_packet_generic::<InterleavedSamples<f32>>()
                .map_err(|e| format!("damaged Vorbis audio: {e}"))?;
            let Some(packet) = packet else { break };
            pcm.extend(
                packet
                    .samples
                    .iter()
                    .map(|x| (x * 32_767.0).round().clamp(-32_767.0, 32_767.0) as i16),
            );
        }
        // The last packet is padded to a whole block. Only the stream's own length is sound.
        pcm.truncate(whole);
        Self::from_pcm(&pcm, channels == 2)
    }

    /// Wraps samples that are already 48 kHz. Stereo is interleaved left, right.
    pub fn from_pcm(pcm: &[i16], stereo: bool) -> Result<Clip, String> {
        let channels = 1 + stereo as usize;
        if pcm.is_empty() || !pcm.len().is_multiple_of(channels) {
            return Err("a clip needs at least one whole frame".into());
        }
        check_length(pcm.len() / channels)?;
        Ok(Clip {
            pcm: pcm.into(),
            stereo,
        })
    }

    pub fn frames(&self) -> usize {
        self.pcm.len() / (1 + self.stereo as usize)
    }

    /// Length in seconds.
    pub fn duration(&self) -> f32 {
        self.frames() as f32 / CLIP_RATE as f32
    }

    pub(crate) fn pcm(&self) -> &[i16] {
        &self.pcm
    }
    pub(crate) fn stereo(&self) -> bool {
        self.stereo
    }
    /// Whether both are clones of one recording.
    pub(crate) fn is(&self, other: &Clip) -> bool {
        Arc::ptr_eq(&self.pcm, &other.pcm)
    }
}

impl fmt::Debug for Clip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Clip")
            .field("seconds", &self.duration())
            .field("stereo", &self.stereo)
            .finish()
    }
}

fn check_length(frames: usize) -> Result<(), String> {
    if frames > LONGEST {
        let most = LONGEST / CLIP_RATE as usize;
        let here = frames as f64 / CLIP_RATE as f64;
        return Err(format!("{here:.1} s is too long, the limit is {most} s"));
    }
    Ok(())
}

struct Survey {
    channels: usize,
    frames: usize,
}

/// Walks the page structure before anything is decoded or reserved. The decoder trusts the sizes
/// written in a file, and checksums only guard against accidents, so those sizes are checked here.
fn survey(ogg: &[u8]) -> Result<Survey, String> {
    const CUT: &str = "not an Ogg file, or cut short";
    const MANY: &str = "more than one stream in the file";
    if ogg.len() > HEAVIEST {
        return Err(format!(
            "{} bytes is too large, the limit is {HEAVIEST}",
            ogg.len()
        ));
    }
    let mut rest = ogg;
    let (mut stream, mut packet, mut frames, mut ended) = (None, 0, 0, false);
    let mut headers = [Vec::new(), Vec::new()];
    while !rest.is_empty() {
        let page = rest
            .get(..27)
            .filter(|page| page.starts_with(b"OggS\0"))
            .ok_or(CUT)?;
        let laces = rest.get(27..27 + page[26] as usize).ok_or(CUT)?;
        let from = 27 + laces.len();
        let to = from + laces.iter().map(|l| *l as usize).sum::<usize>();
        let mut body = rest.get(from..to).ok_or(CUT)?;
        let serial = &page[14..18];
        if ended || *stream.get_or_insert(serial) != serial {
            return Err(MANY.into());
        }
        for &lace in laces {
            let (part, left) = body.split_at(lace as usize);
            body = left;
            if let Some(header) = headers.get_mut(packet) {
                header.extend_from_slice(part);
            }
            // A packet goes on for as long as its segments are full.
            packet += (lace < 255) as usize;
        }
        let position = u64::from_le_bytes(page[6..14].try_into().map_err(|_| CUT)?);
        if position != u64::MAX {
            frames = usize::try_from(position).unwrap_or(usize::MAX);
        }
        ended = page[5] & 4 != 0;
        rest = &rest[to..];
    }
    if !ended {
        return Err(CUT.into());
    }
    let [ident, notes] = &headers;
    if ident.len() < 30 || !ident.starts_with(b"\x01vorbis") {
        return Err("the Ogg stream is not Vorbis".into());
    }
    let channels = ident[11] as usize;
    if !(1..=2).contains(&channels) {
        return Err(format!("{channels} channels, only mono and stereo play"));
    }
    let rate = u32::from_le_bytes([ident[12], ident[13], ident[14], ident[15]]);
    if rate != CLIP_RATE {
        return Err(format!("{rate} Hz, clips must be {CLIP_RATE} Hz"));
    }
    if !notes_fit(notes) {
        return Err("broken Vorbis comments".into());
    }
    if frames == 0 {
        return Err("the file holds no sound".into());
    }
    check_length(frames)?;
    Ok(Survey { channels, frames })
}

/// Whether every length written in the comment packet lies inside it.
fn notes_fit(notes: &[u8]) -> bool {
    fn number(rest: &mut &[u8]) -> Option<usize> {
        let (head, tail) = rest.split_first_chunk::<4>()?;
        *rest = tail;
        Some(u32::from_le_bytes(*head) as usize)
    }
    fn text(rest: &mut &[u8]) -> Option<()> {
        let length = number(rest)?;
        *rest = rest.get(length..)?;
        Some(())
    }
    let Some(mut rest) = notes.strip_prefix(b"\x03vorbis") else {
        return false;
    };
    let mut walk = || {
        text(&mut rest)?;
        let count = number(&mut rest)?;
        (0..count).try_for_each(|_| text(&mut rest))
    };
    walk().is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds one page. The checksum is left out because the survey comes before it.
    fn page(flags: u8, position: u64, serial: u32, packets: &[&[u8]]) -> Vec<u8> {
        let mut laces = Vec::new();
        for packet in packets {
            laces.extend(std::iter::repeat_n(255, packet.len() / 255));
            laces.push((packet.len() % 255) as u8);
        }
        let mut out = b"OggS\0".to_vec();
        out.push(flags);
        out.extend(position.to_le_bytes());
        out.extend(serial.to_le_bytes());
        out.extend([0; 8]);
        out.push(laces.len() as u8);
        out.extend(laces);
        packets.iter().for_each(|p| out.extend(*p));
        out
    }
    fn ident(channels: u8, rate: u32) -> Vec<u8> {
        let mut out = b"\x01vorbis\0\0\0\0".to_vec();
        out.push(channels);
        out.extend(rate.to_le_bytes());
        out.extend([0; 12]);
        out.extend([0xb8, 1]);
        out
    }
    fn notes(vendor: u32, count: u32) -> Vec<u8> {
        let mut out = b"\x03vorbis".to_vec();
        out.extend(vendor.to_le_bytes());
        out.extend(b"yoibi");
        out.extend(count.to_le_bytes());
        out.extend(3u32.to_le_bytes());
        out.extend(b"a=b\x01");
        out
    }
    fn file(channels: u8, rate: u32, notes: &[u8], frames: u64) -> Vec<u8> {
        let mut out = page(2, 0, 7, &[&ident(channels, rate)]);
        out.extend(page(0, 0, 7, &[notes, &[5; 600]]));
        out.extend(page(4, frames, 7, &[&[0; 40]]));
        out
    }
    fn reason(ogg: &[u8]) -> String {
        survey(ogg).err().unwrap_or_default()
    }

    #[test]
    fn a_survey_finds_channels_and_length() {
        let found = survey(&file(2, 48_000, &notes(5, 1), 1234)).unwrap();
        assert_eq!((found.channels, found.frames), (2, 1234));
    }

    #[test]
    fn unfit_files_are_refused_with_a_reason() {
        let good = notes(5, 1);
        let limit = LONGEST as u64;
        assert!(survey(&file(1, 48_000, &good, limit)).is_ok());
        for (ogg, why) in [
            (Vec::new(), "cut short"),
            (b"<!DOCTYPE html><title>404</title>".to_vec(), "not an Ogg"),
            (file(1, 44_100, &good, 99), "44100 Hz"),
            (file(6, 48_000, &good, 99), "6 channels"),
            (file(0, 48_000, &good, 99), "0 channels"),
            (file(1, 48_000, &good, 0), "no sound"),
            (file(1, 48_000, &good, limit + 1), "too long"),
            (file(1, 48_000, &good, u64::MAX - 1), "too long"),
            // Lengths that would make the decoder reserve gigabytes.
            (file(1, 48_000, &notes(u32::MAX, 1), 99), "comments"),
            (file(1, 48_000, &notes(5, u32::MAX), 99), "comments"),
            (vec![0; HEAVIEST + 1], "too large"),
        ] {
            let found = reason(&ogg);
            assert!(found.contains(why), "{found:?} should say {why:?}");
        }
        let mut twice = file(1, 48_000, &good, 99);
        twice.extend(file(1, 48_000, &good, 99));
        assert!(reason(&twice).contains("more than one"));
        // Wherever the end is missing, the loss is noticed.
        let whole = file(1, 48_000, &good, 99);
        for end in 0..whole.len() {
            assert!(reason(&whole[..end]).contains("cut short"), "{end}");
        }
    }

    #[test]
    fn clips_are_shared_not_copied_and_cross_threads() {
        fn shared<T: Send + Sync + Clone + 'static>(value: T) -> T {
            value
        }
        let clip = shared(Clip::from_pcm(&[1, 2, 3, 4, 5, 6], true).unwrap());
        let twin = std::thread::spawn({
            let clip = clip.clone();
            move || clip
        })
        .join()
        .unwrap();
        assert!(clip.is(&twin) && std::ptr::eq(clip.pcm(), twin.pcm()));
        assert_eq!(clip.frames(), 3);
        assert!((clip.duration() - 3.0 / 48_000.0).abs() < 1.0e-9);
        assert!(Clip::from_pcm(&[], false).is_err());
        assert!(Clip::from_pcm(&[1, 2, 3], true).is_err());
        assert!(Clip::from_pcm(&vec![0; LONGEST + 1], false).is_err());
    }
}
