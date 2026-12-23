//! Writes the demo WAV files:
//!
//!     cargo run --release -p catsound --example demo -- <folder>
//!
//! and prints what is heard when.

use catsound::{Bank, Bed, Effect, Engine, Ground, Kind, Mood, Plan, Sounds, Species, Spot, Voice};
use std::sync::Arc;

const SR: f32 = 48_000.0;

struct Take {
    name: &'static str,
    engine: Engine,
    sounds: Sounds,
    x: Vec<f32>,
    music: Option<(catmusic::Music, catmusic::Control)>,
}

impl Take {
    fn new(name: &'static str, bank: &Arc<Bank>, seed: u64) -> Take {
        println!("\n{name}.wav");
        let (engine, sounds) = catsound::new(SR, bank.clone(), seed);
        Take { name, engine, sounds, x: vec![], music: None }
    }
    fn now(&self) -> f32 {
        self.x.len() as f32 / 2.0 / SR
    }
    fn run(&mut self, secs: f32) {
        let duck = self.sounds.duck();
        for _ in 0..(secs * SR / 256.0) as usize {
            let mut b = [0.0f32; 512];
            if let Some((m, c)) = &mut self.music {
                c.duck(duck.get());
                m.fill(&mut b);
            }
            self.engine.mix_into(&mut b);
            self.x.extend(b);
        }
    }
    fn say(&mut self, who: u32, v: &Voice, m: Mood, x: f32, spot: Spot, what: &str) -> Plan {
        let p = self.sounds.say(who, v, m, x, spot);
        let kinds: Vec<Kind> = p.calls().map(|c| c.0).collect();
        println!("  {:5.1} s  {what}: {m:?} {x:.1}  {kinds:?}  {:.1} s", self.now(), p.seconds);
        p
    }
    /// Says it and waits until it is over.
    #[allow(clippy::too_many_arguments)]
    fn turn(&mut self, who: u32, v: &Voice, m: Mood, x: f32, spot: Spot, what: &str, after: f32) {
        let p = self.say(who, v, m, x, spot, what);
        self.run(p.seconds + after);
    }
    fn save(self, dir: &str) {
        let n = (self.x.len() * 2) as u32;
        let mut b = Vec::with_capacity(44 + n as usize);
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
        let mut top = 0.0f32;
        for s in &self.x {
            top = top.max(s.abs());
            b.extend(((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
        }
        println!("  {:.1} s, loudest peak {:.1} dB", self.now(), 20.0 * top.log10());
        std::fs::write(format!("{dir}/{}.wav", self.name), b).expect("cannot write the WAV file");
    }
}

fn at(x: f32, z: f32) -> Spot {
    Spot { at: [x, 0.0, z], wall: 0.0 }
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    let t = std::time::Instant::now();
    let bank = Arc::new(Bank::builtin());
    println!("{} recordings decoded and measured in {:.0} ms", bank.clips.len(), t.elapsed().as_secs_f32() * 1000.0);
    for c in &bank.clips {
        println!("  {:12} {:?} {:.2} s  {:.0} Hz  {:.0} % voiced", c.name, c.kind, c.seconds(), c.hz(), c.voiced() * 100.0);
    }
    let cat = |id, age| Voice::new(Species::Cat, id, age, 1.0);

    let mut d = Take::new("1_one_cat_all_moods", &bank, 1);
    let v = cat(11, 1.0);
    for m in Mood::ALL {
        for x in [0.3, 0.6, 1.0] {
            d.turn(1, &v, m, x, at(0.0, 1.2), "cat", 0.7);
        }
        d.run(0.6);
    }
    d.save(&dir);

    let mut d = Take::new("2_five_cats_same_words", &bank, 2);
    for m in [Mood::Friendly, Mood::Sad] {
        for (i, (id, age, size)) in [(21, 1.0, 1.0), (22, 1.0, 1.5), (23, 1.7, 1.0), (24, 0.35, 1.0), (25, 0.05, 1.0)].iter().enumerate() {
            let what = ["cat", "big cat", "old cat", "young kitten", "tiny kitten"][i];
            let v = Voice::new(Species::Cat, *id, *age, *size);
            d.turn(*id, &v, m, 0.6, at(1.0 - 0.5 * i as f32, 1.2), what, 0.6);
        }
        d.run(0.8);
    }
    d.save(&dir);

    // Two cats meet at night, neither gives way. Music underneath.
    let mut d = Take::new("3_tense_meeting_to_fight", &bank, 5);
    let start = catmusic::State { style: catmusic::Style::Synthwave, intensity: 0.35, night: 0.8, danger: 0.3, volume: 0.45, ..Default::default() };
    d.music = Some(catmusic::Music::new(SR, 9, catmusic::Quality::High, start));
    let (a, b) = (Voice::new(Species::Cat, 31, 1.0, 1.0), Voice::new(Species::Cat, 34, 1.0, 1.35));
    let (l, r) = (at(1.3, 1.6), at(-1.3, 1.6));
    d.sounds.bed(Bed::Wind, 0.35);
    d.run(2.0);
    for i in 0..7 {
        d.sounds.step(Ground::Gravel, 0.35, 1.3, at(-4.0 + 0.4 * i as f32, 2.0));
        d.run(0.34);
    }
    d.turn(1, &a, Mood::Calm, 0.5, l, "left", 0.5);
    d.turn(2, &b, Mood::Angry, 0.2, r, "right", 0.2);
    d.turn(1, &a, Mood::Angry, 0.3, l, "left", 0.1);
    d.music.as_ref().unwrap().1.danger(0.6);
    d.turn(2, &b, Mood::Angry, 0.5, r, "right", 0.0);
    d.turn(1, &a, Mood::Afraid, 0.6, l, "left", 0.3);
    d.turn(2, &b, Mood::Angry, 0.7, r, "right", 0.0);
    let p = d.say(1, &a, Mood::Angry, 0.75, l, "left");
    d.run(p.seconds * 0.6);
    d.music.as_ref().unwrap().1.danger(1.0);
    d.music.as_ref().unwrap().1.intensity(0.9);
    let p = d.say(2, &b, Mood::Angry, 1.0, r, "right, over the other");
    d.run(p.seconds * 0.7);
    for i in 0..5 {
        let (who, v, s, w) = if i % 2 == 0 { (1, &a, at(0.5, 1.3), "left") } else { (2, &b, at(-0.5, 1.3), "right") };
        let p = d.say(who, v, if i == 3 { Mood::Afraid } else { Mood::Angry }, 1.0, s, w);
        for _ in 0..4 {
            d.sounds.step(Ground::Gravel, 0.9, 1.2, s);
            d.run(p.seconds * 0.11);
        }
    }
    d.run(1.2);
    d.music.as_ref().unwrap().1.danger(0.0);
    d.music.as_ref().unwrap().1.intensity(0.3);
    for i in 0..9 {
        d.sounds.step(Ground::Gravel, 0.7, 1.0, at(1.0 + 1.2 * i as f32, 2.0 + 0.8 * i as f32));
        d.run(0.14);
    }
    d.turn(2, &b, Mood::Angry, 0.25, r, "right, the last word", 1.5);
    d.save(&dir);

    let mut d = Take::new("4_purr", &bank, 4);
    let v = cat(41, 1.0);
    d.turn(1, &v, Mood::Friendly, 0.4, at(0.1, 0.5), "cat", 0.3);
    for (level, secs) in [(0.25, 5.0), (0.6, 5.0), (1.0, 8.0), (0.0, 3.0)] {
        println!("  {:5.1} s  purr {level}", d.now());
        d.sounds.purr(1, &v, level, at(0.1, 0.5));
        d.run(secs);
    }
    d.save(&dir);

    let mut d = Take::new("5_street", &bank, 6);
    d.sounds.listen([0.0; 3], [0.0, 1.0], 0.0);
    d.sounds.bed(Bed::Wind, 0.5);
    d.run(1.5);
    let mut n = 100;
    for s in [Species::Songbird, Species::Pigeon, Species::Gull, Species::Crow] {
        n += 1;
        d.turn(n, &Voice::new(s, n, 1.0, 1.0), Mood::Playful, 0.5, at(6.0 - 4.0 * (n - 101) as f32, 7.0), &format!("{s:?}"), 0.5);
    }
    for (m, x) in [(Mood::Friendly, 0.6), (Mood::Angry, 0.9), (Mood::Afraid, 0.8), (Mood::Sad, 0.6)] {
        d.turn(90, &Voice::new(Species::Dog, 90, 1.0, 1.0), m, x, at(-3.0, 5.0), "dog", 0.6);
    }
    for (g, w) in [(Ground::Hard, "hard"), (Ground::Gravel, "gravel"), (Ground::Grass, "grass")] {
        println!("  {:5.1} s  steps on {w} ground", d.now());
        for i in 0..8 {
            d.sounds.step(g, if i == 7 { 1.0 } else { 0.45 }, 1.0, at(0.3, 0.8));
            d.run(0.26);
        }
        d.run(0.4);
    }
    println!("  {:5.1} s  rain, then thunder, then the same from indoors, then waves", d.now());
    d.sounds.bed(Bed::Rain, 0.9);
    d.run(5.0);
    d.sounds.thunder(400.0);
    d.run(4.0);
    d.sounds.listen([0.0; 3], [0.0, 1.0], 1.0);
    let v = cat(11, 1.0);
    d.turn(1, &v, Mood::Sad, 0.5, Spot { at: [1.0, 0.0, 3.0], wall: 1.0 }, "cat behind the wall", 1.0);
    d.turn(1, &v, Mood::Sad, 0.5, at(1.0, 3.0), "cat in the room", 1.0);
    d.sounds.listen([0.0; 3], [0.0, 1.0], 0.0);
    d.sounds.bed(Bed::Rain, 0.0);
    d.sounds.bed(Bed::Wind, 0.2);
    d.sounds.bed(Bed::Waves, 0.9);
    d.run(9.0);
    d.save(&dir);

    let mut d = Take::new("6_effects_synthesised", &bank, 7);
    for e in Effect::ALL {
        println!("  {:5.1} s  {e:?}, soft, normal, hard", d.now());
        for much in [0.2, 0.6, 1.0] {
            d.sounds.effect(e, much, 1.0, at(0.4, 1.2));
            d.run(1.5);
        }
    }
    println!("  {:5.1} s  landing on hard ground, gravel, grass", d.now());
    for g in [Ground::Hard, Ground::Gravel, Ground::Grass] {
        d.sounds.land(g, 6.0, 1.0, at(0.4, 1.2));
        d.run(0.9);
    }
    println!("  {:5.1} s  wind, then waves", d.now());
    d.sounds.bed(Bed::Wind, 0.8);
    d.run(8.0);
    d.sounds.bed(Bed::Wind, 0.0);
    d.sounds.bed(Bed::Waves, 0.8);
    d.run(13.0);
    d.save(&dir);
}
