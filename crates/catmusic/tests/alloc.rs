//! `fill` runs in the audio callback, where a single allocation can be heard.

use catmusic::{Music, Quality, State, Stinger, Style};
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
fn fill_never_allocates() {
    let (mut m, c) = Music::new(48_000.0, 2, Quality::High, State { intensity: 0.8, ..State::default() });
    let mut buf = vec![0.0f32; 512];
    let before = COUNT.load(Relaxed);
    for i in 0..48_000 / 256 * 40 {
        match i {
            1000 => c.style(Style::Rock),
            2500 => c.danger(1.0),
            4000 => c.style(Style::Pop),
            _ if i % 400 == 0 => c.stinger(Stinger::Victory),
            _ => {}
        }
        m.fill(&mut buf);
    }
    assert_eq!(COUNT.load(Relaxed) - before, 0);
}
