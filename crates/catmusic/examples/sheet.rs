//! Prints what the composer wrote, one line per bar, to read the music.
//!
//!     cargo run -p catmusic --example sheet -- rock 0.7 3

use catmusic::{Composer, Inst, State, Style};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let style = match args.get(1).map(|s| s.as_str()) {
        Some("rock") => Style::Rock,
        Some("pop") => Style::Pop,
        _ => Style::Synthwave,
    };
    let intensity = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(0.7);
    let seed = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(3);
    let mut c = Composer::new(seed);
    let st = State { style, intensity, ..State::default() };
    const N: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
    for i in 0..64 {
        let b = c.next_bar(&st);
        if b.index == 0 {
            println!("-- {:?}, {} {:?}, {} bpm, energy {:.2}", b.section, N[b.tonic as usize], b.mode, b.tempo, b.energy);
        }
        let ch = b.chords[0];
        let minor = if ch.tones[1] == 3 { "m" } else { "" };
        let line = |inst: Inst| {
            let mut s = vec![" .".to_string(); 16];
            for e in b.events.as_slice().iter().filter(|e| e.inst == inst) {
                s[(e.beat * 4.0).round() as usize % 16] = format!("{:>2}", N[e.key.rem_euclid(12) as usize]);
            }
            s.join(" ")
        };
        let grid = |inst: Inst| {
            let mut s = ['.'; 16];
            for e in b.events.as_slice().iter().filter(|e| e.inst == inst) {
                s[(e.beat * 4.0).round() as usize % 16] = if e.vel > 0.3 { 'x' } else { '-' };
            }
            s.iter().collect::<String>()
        };
        println!(
            "{i:3} {:>2}{minor:1} tune {} | bass {} | kick {} snare {}",
            N[((b.tonic + ch.root) % 12) as usize],
            line(Inst::Lead),
            line(Inst::Bass),
            grid(Inst::Kick),
            grid(Inst::Snare)
        );
    }
}
