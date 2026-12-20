//! The audio thread must never touch the heap. Alone in its binary so the count is its own.
use sound::{Clip, Cue, Mixer};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

static TOUCHED: AtomicUsize = AtomicUsize::new(0);
struct Counting;
// SAFETY: every call is passed unchanged to the system allocator.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        TOUCHED.fetch_add(1, Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        TOUCHED.fetch_add(1, Ordering::Relaxed);
        unsafe { System.dealloc(at, layout) }
    }
}
#[global_allocator]
static HEAP: Counting = Counting;

fn movable<T: Send>(value: T) -> T {
    value
}

#[test]
fn playing_never_allocates() {
    let mut m = movable(Mixer::new(48_000));
    let mut out = [0.0f32; 256];
    let cues = [
        Cue::Sail,
        Cue::Cannon,
        Cue::EnemyCannon,
        Cue::Splash,
        Cue::HullHit,
        Cue::EnemyHit,
        Cue::Sink,
        Cue::Collect,
        Cue::Bank,
        Cue::Repair,
        Cue::Bell,
        Cue::Signal,
        Cue::Thunder,
        Cue::Ui,
    ];
    let clips = [3, 5, 1].map(|seconds| {
        let pcm: Vec<i16> = (0..seconds * 96_000)
            .map(|i| (i * 37 % 9000) as i16 - 4500)
            .collect();
        Clip::from_pcm(&pcm, seconds > 1).unwrap()
    });
    // Only this thread's steady work counts; the harness is idle while the test runs.
    let before = TOUCHED.load(Ordering::SeqCst);
    for i in 0..12_000usize {
        let wave = (i % 4000) as f32 / 4000.0;
        m.set_scene(wave, 1.0 - wave, (wave * 2.0).min(1.0), (i % 5) as u8);
        m.set_volume(1.0, wave);
        if i % 23 == 0 {
            m.play(cues[(i / 23) % cues.len()], wave - 0.5, 1.0);
        }
        // These hand over clones, so nothing is copied or released here either.
        match i % 160 {
            0 => m.sing(clips[i / 160 % 2].clone(), wave, 0.9, 0.4),
            30 => m.distant(clips[i / 160 % 2].clone(), wave * 2.0, wave, 0.7),
            60 => m.call(clips[2].clone(), -wave, 1.0),
            90 => m.horn(i as u32, wave, 1.0),
            150 if i % 480 == 150 => m.hush(0.3),
            _ => {}
        }
        m.render(&mut out);
    }
    assert_eq!(TOUCHED.load(Ordering::SeqCst) - before, 0);

    // Even when the mixer holds the last clone, playing it to its end frees nothing.
    m.sing(clips[0].clone(), 0.0, 1.0, 0.1);
    m.distant(clips[1].clone(), 0.0, 0.0, 1.0);
    m.call(clips[2].clone(), 0.0, 1.0);
    drop(clips);
    let before = TOUCHED.load(Ordering::SeqCst);
    for _ in 0..6 * 48_000 / 128 {
        m.render(&mut out);
    }
    assert_eq!(TOUCHED.load(Ordering::SeqCst) - before, 0);
}
