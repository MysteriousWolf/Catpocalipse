//! Writes demo WAV files and prints measurements.
//!
//!     cargo run -p catmusic --release --example demo -- /tmp/music [seconds] [seed]

use catmusic::measure::{bands, lufs};
use catmusic::{Control, District, Music, Quality, State, Stinger, Style};
use std::time::Instant;

const SR: f32 = 48_000.0;

fn wav(path: &str, x: &[f32]) {
    let mut b = Vec::with_capacity(44 + x.len() * 2);
    let n = (x.len() * 2) as u32;
    b.extend(b"RIFF");
    b.extend((36 + n).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend([1, 0, 2, 0]);
    b.extend((SR as u32).to_le_bytes());
    b.extend((SR as u32 * 4).to_le_bytes());
    b.extend([4, 0, 16, 0]);
    b.extend(b"data");
    b.extend(n.to_le_bytes());
    for s in x {
        b.extend(((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    std::fs::write(path, b).expect("cannot write the WAV file");
}

fn render(name: &str, dir: &str, secs: f32, seed: u64, q: Quality, st: State, mut act: impl FnMut(f32, &Control)) {
    let (mut music, control) = Music::new(SR, seed, q, st);
    let mut x = vec![0.0f32; (secs * SR) as usize * 2];
    let t = Instant::now();
    let mut worst = 0.0f64;
    let mut bar = u32::MAX;
    let mut plan = String::new();
    for (i, b) in x.chunks_mut(256).enumerate() {
        act(i as f32 * 128.0 / SR, &control);
        let s = Instant::now();
        music.fill(b);
        worst = worst.max(s.elapsed().as_secs_f64());
        let n = music.bar();
        if n.index == 0 && bar != n.section as u32 {
            plan += &format!(" {:?}@{:.0}", n.section, i as f32 * 128.0 / SR);
        }
        bar = n.section as u32;
    }
    let used = t.elapsed().as_secs_f64() / secs as f64;
    // Fade the last second so that the file does not end in a click.
    let n = x.len();
    for (i, s) in x[n - SR as usize * 2..].iter_mut().enumerate() {
        *s *= 1.0 - i as f32 / (SR * 2.0);
    }
    let peak = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    let dc = x.iter().sum::<f32>() / n as f32;
    let e = bands(&x, SR, &[20.0, 60.0, 120.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 20000.0]);
    let e: Vec<String> = e.iter().map(|v| format!("{v:.0}")).collect();
    let k = music.bar();
    println!(
        "{name:16} {:5.1} LUFS  peak {:5.2} dB  dc {dc:+.5}  cpu {:.1} % worst {:.2} ms  bpm {} {:?}  bands {}\n    {plan}",
        lufs(&x, SR),
        20.0 * peak.log10(),
        used * 100.0,
        worst * 1000.0,
        k.tempo,
        k.mode,
        e.join(" ")
    );
    wav(&format!("{dir}/{name}.wav"), &x);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = args.get(1).map_or("/tmp/catmusic", |s| s);
    let secs: f32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(48.0);
    let seed: u64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(3);
    std::fs::create_dir_all(dir).expect("cannot make the output folder");
    let base = State { intensity: 0.7, ..State::default() };
    for (style, name) in [(Style::Rock, "rock"), (Style::Synthwave, "synthwave"), (Style::Pop, "pop")] {
        render(name, dir, secs, seed, Quality::High, State { style, ..base }, |_, _| {});
        render(&format!("{name}_phone"), dir, 20.0, seed, Quality::Low, State { style, ..base }, |_, _| {});
    }
    // Calm to wild over the first 48 s.
    let calm = State { style: Style::Synthwave, intensity: 0.0, ..base };
    render("ramp", dir, 60.0, seed, Quality::High, calm, |t, c| c.intensity(t / 48.0));
    // A little story: a stroll, a find, a dog, an escape, a new district.
    let stroll = State { style: Style::Pop, intensity: 0.35, leitmotif: 11, ..base };
    let mut told = 0;
    render("story", dir, 75.0, seed, Quality::High, stroll, |t, c| {
        let due = [8.0, 18.0, 19.0, 34.0, 36.0, 44.0, 60.0, 68.0].iter().filter(|&&x| t >= x).count();
        while told < due {
            told += 1;
            match told {
                1 => c.stinger(Stinger::Found),
                2 => c.stinger(Stinger::Spotted),
                3 => {
                    c.danger(0.95);
                    c.intensity(0.8);
                }
                4 => c.danger(0.0),
                5 => c.stinger(Stinger::Victory),
                6 => {
                    c.style(Style::Rock);
                    c.district(District { id: 4, bright: 0.6, grit: 0.8, space: 0.3 });
                }
                7 => c.stinger(Stinger::Meow),
                _ => c.stinger(Stinger::Fail),
            }
        }
    });
}
