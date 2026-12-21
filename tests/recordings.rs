//! The delivered media has to fit the same decoder and sample clock as gameplay.
use yoibi::play::calls;
use yoibi::songs::{FILES, LENGTH};

#[test]
fn shipped_recordings_are_playable_and_match_the_songbook() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/songs");
    for (index, name) in FILES.iter().enumerate() {
        let bytes = std::fs::read(root.join(name)).unwrap();
        let clip = sound::Clip::decode(&bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        if let Some(&duration) = LENGTH.get(index) {
            let expected = (duration * sound::CLIP_RATE as f32).round() as usize;
            assert!(
                clip.frames().abs_diff(expected) <= 2,
                "{name}: {} != {expected}",
                clip.frames()
            );
        } else {
            let duration = clip.duration();
            assert!((0.6..=5.0).contains(&duration), "{name} voice");
            let caption = calls::SECONDS[calls::index(index as u8).unwrap()];
            // Short barks can hold a little longer for readability. The last
            // four lines (sunk, mend, full, morn) end on the next tenth of a second.
            let padding = if index >= calls::SUNK as usize {
                0.1
            } else {
                0.5
            };
            assert!(
                (duration..=duration + padding).contains(&caption),
                "{name} caption lasts {caption}s for a {duration}s recording"
            );
        }
    }
}
