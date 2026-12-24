//! Time spent per 128-frame block, all of the band and layer by layer. Medians, so
//! that other programs on the machine disturb it little.
//!
//!     cargo run -p catmusic --release --example speed

use catmusic::{Layer, Music, Quality, State, Style};
use std::time::Instant;

fn cost(style: Style, q: Quality, only: Option<&[Layer]>) -> (f64, f64) {
    let (mut m, _) = Music::new(48_000.0, 3, q, State { style, intensity: 0.9, ..State::default() });
    if let Some(l) = only {
        m.solo(l);
    }
    let mut buf = [0.0f32; 256];
    let mut t: Vec<f64> = (0..15_000)
        .map(|_| {
            let s = Instant::now();
            m.fill(&mut buf);
            s.elapsed().as_secs_f64() / (128.0 / 48_000.0) * 100.0
        })
        .collect();
    t.sort_by(f64::total_cmp);
    (t[t.len() / 2], t[t.len() * 99 / 100])
}

fn main() {
    println!("percent of one core: median block, 99th of 100 blocks");
    for style in [Style::Rock, Style::Synthwave, Style::Pop] {
        for q in [Quality::High, Quality::Low] {
            let (a, b) = cost(style, q, None);
            print!("{style:?} {q:?}: {a:.1} {b:.1}   rooms only {:.1}", cost(style, q, Some(&[])).0);
            for l in Layer::ALL {
                print!("  {l:?} {:.1}", cost(style, q, Some(&[l])).0);
            }
            println!();
        }
    }
}
