//! Loudness and spectrum of every layer on its own, to balance the mix by.
//!
//!     cargo run -p catmusic --release --example stems -- [intensity] [danger] [first seed] [seeds]

use catmusic::measure::{bands, lufs};
use catmusic::{Layer, Music, Quality, State, Style};

fn main() {
    let args: Vec<f32> = std::env::args().skip(1).filter_map(|s| s.parse().ok()).collect();
    let arg = |i: usize, or: f32| args.get(i).copied().unwrap_or(or);
    let (intensity, danger) = (arg(0, 0.7), arg(1, 0.0));
    let first = arg(2, 3.0) as u64;
    let edges = [20.0, 60.0, 120.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 20000.0];
    println!("dB per octave band from 20, 60, 120, 250, 500, 1k, 2k, 4k, 8k Hz");
    for seed in first..first + arg(3, 1.0) as u64 {
        for style in [Style::Rock, Style::Synthwave, Style::Pop] {
            for only in std::iter::once(None).chain(Layer::ALL.map(Some)) {
                // Several seeds: only the whole mix, to compare songs.
                if only.is_some() && arg(3, 1.0) > 1.0 {
                    continue;
                }
                let st = State { style, intensity, danger, ..State::default() };
                let (mut m, _) = Music::new(48_000.0, seed, Quality::High, st);
                if let Some(l) = only {
                    m.solo(&[l]);
                }
                let mut x = vec![0.0f32; 48_000 * 2 * 50];
                m.fill(&mut x);
                let loud = lufs(&x, 48_000.0);
                if loud < -60.0 {
                    continue;
                }
                let b: Vec<String> = bands(&x, 48_000.0, &edges).iter().map(|v| format!("{v:4.0}")).collect();
                let name = only.map_or("everything".into(), |l| format!("{l:?}"));
                println!("{seed} {style:?} {name:12} {loud:6.1} LUFS {}", b.join(""));
            }
        }
    }
}
