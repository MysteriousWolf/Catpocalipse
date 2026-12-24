//! `fill` runs in the audio callback, where a single allocation can be heard.
#![cfg(feature = "embed")]

use catsound::{Bank, Bed, Ground, Mood, Species, Spot, Voice};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

struct Counting;
static COUNT: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        COUNT.fetch_add(1, Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        COUNT.fetch_add(1, Relaxed);
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static A: Counting = Counting;

#[test]
fn neither_side_allocates_while_playing() {
    let (mut e, mut s) = catsound::new(48_000.0, Bank::builtin().into(), 2);
    let voices: Vec<Voice> = (0..12).map(|i| Voice::new(if i % 4 == 3 { Species::Dog } else { Species::Cat }, i, 1.0, 1.0)).collect();
    let mut buf = vec![0.0f32; 512];
    let before = COUNT.load(Relaxed);
    for i in 0..48_000 / 256 * 20u32 {
        let v = &voices[i as usize % 12];
        let spot = Spot { at: [(i % 9) as f32 - 4.0, 0.2, 2.0], wall: 0.0 };
        if i % 25 == 0 {
            s.say(v.id, v, Mood::ALL[(i / 25) as usize % 6], 0.8, spot);
        }
        if i % 60 == 0 {
            s.purr(v.id, v, 0.7, spot);
            s.step(Ground::Gravel, 0.5, 1.0, spot);
            s.bed(Bed::Rain, 0.5);
        }
        e.fill(&mut buf);
    }
    assert_eq!(COUNT.load(Relaxed) - before, 0);
    assert!(e.playing() > 0);
}
