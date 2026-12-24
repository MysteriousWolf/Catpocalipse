use crate::dsp::*;
use crate::fx::Amp;
use crate::measure::*;
use crate::theory::*;
use crate::voices::*;
use crate::*;

const SR: f32 = 48_000.0;
const STYLES: [Style; 3] = [Style::Rock, Style::Synthwave, Style::Pop];

/// Composes `bars` bars for many seeds, styles and moods.
fn each_bar(bars: usize, mut f: impl FnMut(&Bar, &State)) {
    for seed in 0..24u64 {
        for style in STYLES {
            for (intensity, danger, mood) in [(0.1, 0.0, 0.8), (0.55, 0.3, -0.8), (0.95, 0.0, 0.3), (0.7, 0.9, 0.0)] {
                let st = State { style, intensity, danger, mood, leitmotif: seed as u32 % 3, ..State::default() };
                let mut c = Composer::new(seed);
                for _ in 0..bars {
                    f(c.next_bar(&st), &st);
                }
            }
        }
    }
}

fn pitched(i: Inst) -> bool {
    !matches!(
        i,
        Inst::Kick
            | Inst::Snare
            | Inst::Clap
            | Inst::Tom
            | Inst::HatClosed
            | Inst::HatOpen
            | Inst::Ride
            | Inst::Crash
            | Inst::Riser
    )
}

#[test]
fn chords_and_notes_stay_in_key() {
    each_bar(70, |b, _| {
        let key = b.mode.mask();
        for c in b.chords {
            assert!(c.borrowed() || c.mask() & !key == 0, "{c:?} outside {:?}", b.mode);
            assert_eq!(c.tones[2].rem_euclid(12), 7, "no diminished chords: {c:?}");
        }
        for e in b.events.as_slice().iter().filter(|e| pitched(e.inst)) {
            let pc = 1 << (e.key - b.tonic).rem_euclid(12);
            let c = b.chords[(e.beat >= 1.99) as usize];
            // Fifths of power chords belong to the root, not to the scale.
            let guitar = matches!(e.inst, Inst::GuitarL | Inst::GuitarR);
            assert!(guitar || (key | c.mask()) & pc != 0, "{e:?} over {c:?} in {:?} {:?}", b.mode, b.section);
            if matches!(e.inst, Inst::Pad | Inst::Arp | Inst::Stab | Inst::Clean) || guitar {
                assert!(c.mask() & pc != 0 || guitar, "{e:?} is not in {c:?}");
            }
            if e.inst == Inst::Lead && e.beat == 0.0 {
                assert!(c.mask() & pc != 0, "downbeat of the tune must fit the chord: {e:?} {c:?}");
            }
        }
    });
}

#[test]
fn notes_are_playable() {
    each_bar(70, |b, _| {
        let n = b.events.as_slice().len();
        assert!(n < 250, "{n} events in a bar");
        for e in b.events.as_slice() {
            assert!((0.0..4.2).contains(&e.beat) && e.dur > 0.0 && e.vel > 0.0 && e.vel <= 1.0, "{e:?}");
            assert!(e.off_ms > -LOOKAHEAD_MS && e.off_ms < 30.0, "{e:?}");
            let r = match e.inst {
                Inst::Bass => 26..=55,
                Inst::Lead => 55..=88,
                Inst::Pad => 48..=79,
                Inst::GuitarL | Inst::GuitarR => 40..=72,
                _ => 24..=108,
            };
            assert!(!pitched(e.inst) || r.contains(&e.key), "{e:?}");
        }
    });
}

#[test]
fn notes_sit_on_the_grid() {
    each_bar(40, |b, _| {
        for e in b.events.as_slice() {
            let six = e.beat * 4.0;
            let off = (six - six.round()).abs();
            // Swing moves off-beats by 0.16 of a sixteenth.
            assert!(off < 0.17, "{e:?}");
        }
    });
}

#[test]
fn verses_wander_and_choruses_settle() {
    let (mut v, mut c, mut n) = (0.0, 0.0, 0.0);
    for seed in 0..60 {
        for style in STYLES {
            let mut m = Composer::new(seed);
            let st = State { style, intensity: 0.6, ..State::default() };
            let (mut verse, mut chorus) = ([0u8; 4], [0u8; 4]);
            for _ in 0..28 {
                let b = m.next_bar(&st);
                let i = b.index as usize;
                match b.section {
                    Section::Verse if i < 4 => verse[i] = b.chords[0].degree,
                    Section::Chorus if i < 4 => chorus[i] = b.chords[0].degree,
                    _ => {}
                }
            }
            v += surprise(&verse);
            c += surprise(&chorus);
            n += 1.0;
        }
    }
    let gap = (v - c) / n;
    assert!((0.3..1.6).contains(&gap), "verse is {gap} bits more surprising");
}

#[test]
fn four_is_the_commonest_neighbour_of_one() {
    let mut after = [0u32; 7];
    let mut before = [0u32; 7];
    let mut r = crate::rng::Rng::new(1);
    for _ in 0..4000 {
        let p = walk(Mode::Mixolydian, &mut r);
        for i in 0..4 {
            let (a, b) = (p[i] as usize, p[(i + 1) % 4] as usize);
            if a == 0 && b != 0 {
                after[b] += 1;
            }
            if b == 0 && a != 0 && i < 3 {
                before[a] += 1;
            }
        }
    }
    assert_eq!(after.iter().max(), Some(&after[3]), "{after:?}");
    assert_eq!(before.iter().max(), Some(&before[3]), "{before:?}");
}

#[test]
fn chords_move_smoothly() {
    let (mut moved, mut n) = (0, 0);
    for seed in 0..40 {
        let mut c = Composer::new(seed);
        let st = State { intensity: 0.6, ..State::default() };
        let mut prev: Option<Vec<i32>> = None;
        for _ in 0..40 {
            let b = c.next_bar(&st);
            let mut v: Vec<i32> =
                b.events.as_slice().iter().filter(|e| e.inst == Inst::Pad && e.beat == 0.0).map(|e| e.key).collect();
            v.sort_unstable();
            assert_eq!(v.len(), 4);
            if let Some(p) = &prev {
                moved += v.iter().zip(p).map(|(a, b)| (a - b).abs()).sum::<i32>();
                n += 4;
            }
            prev = Some(v);
        }
    }
    let mean = moved as f32 / n as f32;
    assert!(mean < 2.6, "voices move {mean} semitones per chord");
}

fn tune(c: &mut Composer, st: &State, section: Section, bars: usize) -> Vec<(u32, f32, i32)> {
    let mut out = Vec::new();
    for _ in 0..bars {
        let b = c.next_bar(st);
        if b.section == section {
            out.extend(b.events.as_slice().iter().filter(|e| e.inst == Inst::Lead).map(|e| (b.index, e.beat, e.key)));
            if b.index + 1 == b.of {
                break;
            }
        }
    }
    out
}

#[test]
fn the_hook_returns() {
    for seed in 0..30 {
        let st = State { intensity: 0.7, leitmotif: 0, ..State::default() };
        let t = tune(&mut Composer::new(seed), &st, Section::Chorus, 60);
        let mut a: Vec<_> = t.iter().filter(|x| x.0 < 2).map(|x| (x.0, x.1)).collect();
        let mut b: Vec<_> = t.iter().filter(|x| x.0 >= 4 && x.0 < 6).map(|x| (x.0 - 4, x.1)).collect();
        a.sort_by(|x, y| x.partial_cmp(y).unwrap());
        b.sort_by(|x, y| x.partial_cmp(y).unwrap());
        assert!(a.len() >= 4, "seed {seed}: a hook of {} notes", a.len());
        assert_eq!(a, b, "seed {seed}");
    }
}

#[test]
fn a_leitmotif_keeps_its_rhythm_in_every_song() {
    let m = Motif::for_id(42);
    for (seed, style) in [(1, Style::Rock), (2, Style::Synthwave), (3, Style::Pop)] {
        let st = State { style, intensity: 0.7, leitmotif: 42, ..State::default() };
        let t = tune(&mut Composer::new(seed), &st, Section::Chorus, 60);
        let first: Vec<_> = t.iter().filter(|x| x.0 < 2).collect();
        assert_eq!(first.len(), m.steps().len());
        for (x, s) in first.iter().zip(m.steps()) {
            let at = x.0 as f32 * 16.0 + x.1 * 4.0;
            assert!((at - s.at as f32).abs() < 0.2, "{style:?}");
        }
    }
}

#[test]
fn a_taught_leitmotif_takes_over_at_the_next_section() {
    let m = Motif::from_steps(&[(0, 6, 0), (6, 2, 2), (8, 8, 4), (16, 4, 5), (20, 12, 4)]);
    let mut c = Composer::new(2);
    assert!(!c.teach(0, m) && !c.teach(9, Motif::from_steps(&[])) && c.teach(9, m));
    let mut st = State { intensity: 0.7, ..State::default() };
    while c.next_bar(&st).section != Section::Verse {}
    st.leitmotif = 9;
    let t = tune(&mut c, &st, Section::Chorus, 30);
    let at: Vec<f32> = t.iter().filter(|x| x.0 < 2).map(|x| x.0 as f32 * 16.0 + x.1 * 4.0).collect();
    assert_eq!(at, [0.0, 6.0, 8.0, 16.0, 20.0]);
}

/// Chart melodies: about 2 semitones between notes and 4 to 6 notes a bar.
#[test]
fn tunes_look_like_tunes() {
    let (mut steps, mut n, mut bars) = (0, 0, 0);
    for seed in 0..60 {
        for style in STYLES {
            let st = State { style, intensity: 0.7, ..State::default() };
            let t = tune(&mut Composer::new(seed), &st, Section::Chorus, 60);
            steps += t.windows(2).map(|w| (w[1].2 - w[0].2).abs()).sum::<i32>();
            n += t.len() as i32 - 1;
            bars += 8;
        }
    }
    let interval = steps as f32 / n as f32;
    let density = n as f32 / bars as f32;
    assert!((1.6..3.0).contains(&interval), "mean interval {interval}");
    assert!((3.0..6.5).contains(&density), "notes per bar {density}");
}

#[test]
fn changes_wait_for_the_bar() {
    let mut c = Composer::new(5);
    let mut st = State { style: Style::Pop, intensity: 0.5, ..State::default() };
    for _ in 0..6 {
        c.next_bar(&st);
    }
    st.danger = 0.9;
    assert_eq!(c.next_bar(&st).section, Section::Chase);
    st.danger = 0.0;
    let mut n = 0;
    while c.next_bar(&st).section == Section::Chase {
        n += 1;
        assert!(n <= 4, "the chase must end within a phrase");
    }
    let song = c.current().song;
    st.style = Style::Rock;
    let b = c.next_bar(&st);
    assert_eq!((b.section, b.style), (Section::Turn, Style::Pop));
    let b = c.next_bar(&st);
    assert_eq!((b.song, b.style, b.index), (song + 1, Style::Rock, 0));
}

#[test]
fn more_intensity_means_more_music() {
    for style in STYLES {
        let count = |intensity: f32| {
            let mut c = Composer::new(9);
            let st = State { style, intensity, ..State::default() };
            (0..32)
                .map(|_| {
                    let b = c.next_bar(&st);
                    let on = |e: &&Event| b.layers[e.inst.layer() as usize] > 0.1;
                    b.events.as_slice().iter().filter(on).count()
                })
                .sum::<usize>()
        };
        let n = [0.05, 0.4, 0.95].map(count);
        assert!(n[0] * 2 < n[1] && n[1] < n[2], "{style:?} {n:?}");
    }
}

#[test]
fn wild_input_is_tamed() {
    let (mut m, c) = Music::new(SR, 1, Quality::Low, State::default());
    c.intensity(f32::NAN);
    c.danger(f32::INFINITY);
    c.mood(-1e30);
    c.volume(7.0);
    c.district(District { id: 255, bright: f32::NAN, grit: -4.0, space: 99.0 });
    for s in [Stinger::Found, Stinger::Victory, Stinger::Fail, Stinger::Spotted, Stinger::Meow, Stinger::Leitmotif] {
        c.stinger(s);
    }
    let mut x = vec![0.0; 48_000 * 2 * 12];
    m.fill(&mut x);
    assert!(x.iter().all(|v| v.is_finite() && v.abs() < 0.9));
}

// ---------------------------------------------------------------- sound

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}

/// Loudest thing that is not a multiple of `hz`, relative to the loudest.
fn junk(x: &[f32], hz: f32) -> f32 {
    let s = spectrum(x);
    let bin = SR / x.len() as f32;
    let top = s.iter().fold(0.0f32, |m, v| m.max(*v));
    let mut worst = 0.0f32;
    for (i, v) in s.iter().enumerate().skip(12) {
        let h = i as f32 * bin / hz;
        if (h - h.round()).abs() * hz / bin > 8.0 {
            worst = worst.max(*v);
        }
    }
    db(worst / top)
}

#[test]
fn sawtooth_does_not_alias() {
    let saw = Saw::new(SR);
    for hz in [55.3, 220.7, 443.1, 1187.3, 2513.9, 4987.7] {
        let row = saw.row(Saw::level(hz));
        let mut p = 0u32;
        let x: Vec<f32> = (0..32768)
            .map(|_| {
                p = p.wrapping_add(turns(hz / SR));
                read(row, p)
            })
            .collect();
        let j = junk(&x, hz);
        assert!(j < -62.0, "{hz} Hz: {j} dB");
    }
}

#[test]
fn amplifier_does_not_alias() {
    for (over, limit) in [(4, -60.0), (2, -50.0)] {
        for hz in [331.7, 887.3, 1318.9] {
            let mut a = Amp::new(SR, over, true);
            a.gain = 21.0;
            let mut x = vec![0.0f32; 49152];
            for (i, b) in x.as_chunks_mut::<BLOCK>().0.iter_mut().enumerate() {
                for (k, s) in b.iter_mut().enumerate() {
                    *s = 0.4 * (std::f64::consts::TAU * hz as f64 * (i * BLOCK + k) as f64 / SR as f64).sin() as f32;
                }
                a.run(b);
            }
            let j = junk(&x[16384..], hz);
            assert!(j < limit, "x{over}, {hz} Hz: {j} dB");
        }
    }
}

/// Fundamental by a fine search around the expected pitch.
fn cents_off(x: &[f32], hz: f32) -> f32 {
    let power = |f: f64| {
        let (mut a, mut b) = (0.0f64, 0.0);
        let n = x.len() as f64;
        for (i, v) in x.iter().enumerate() {
            let w = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n).cos();
            let (s, c) = (std::f64::consts::TAU * f * i as f64 / SR as f64).sin_cos();
            a += *v as f64 * w * s;
            b += *v as f64 * w * c;
        }
        a * a + b * b
    };
    (-60..=60)
        .map(|c| (c as f32 * 0.5, power(hz as f64 * 2f64.powf(c as f64 * 0.5 / 1200.0))))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap()
        .0
}

#[test]
fn strings_are_in_tune() {
    for (key, damp, ring) in [(40.0, 0.12, 4.5), (52.0, 0.12, 4.5), (64.0, 0.1, 7.0), (76.0, 0.1, 7.0), (28.0, 0.28, 3.5)] {
        let mut s = StringVoice::new(SR);
        let p = Pluck { ring, damp, place: 0.17, hard: 5500.0 };
        s.start(&p, 0, key, 0.8, i64::MAX / 2, 0, 5);
        let mut x = vec![0.0f32; 48_000];
        for b in x.as_chunks_mut::<BLOCK>().0 {
            s.render(b);
        }
        let c = cents_off(&x[4800..], midi_hz(key));
        assert!(c.abs() <= 3.0, "key {key} is {c} cents off");
    }
}

#[test]
fn synth_and_glide_are_in_tune() {
    let saw = Saw::new(SR);
    assert!((midi_hz(69.0) - 440.0).abs() < 1e-3);
    let mut x = [0.0f32; 8192];
    let row = saw.row(Saw::level(440.0));
    for (i, v) in x.iter_mut().enumerate() {
        *v = read(row, turns(440.0 / SR).wrapping_mul(i as u32));
    }
    assert!(cents_off(&x, 440.0).abs() < 1.0);
}

fn play(st: State, q: Quality, seed: u64, secs: usize, only: &[Layer]) -> Vec<f32> {
    let (mut m, _) = Music::new(SR, seed, q, st);
    if !only.is_empty() {
        m.solo(only);
    }
    let mut x = vec![0.0; 48_000 * 2 * secs];
    m.fill(&mut x);
    x
}

#[test]
fn mixes_are_clean_and_level() {
    for style in STYLES {
        for q in [Quality::High, Quality::Low] {
            let mut sum = 0.0;
            for seed in [1, 2, 3] {
                let x = play(State { style, intensity: 0.7, ..State::default() }, q, seed, 40, &[]);
                assert!(x.iter().all(|v| v.is_finite()));
                let peak = db(x.iter().fold(0.0f32, |m, v| m.max(v.abs())));
                assert!(peak < -1.0, "{style:?} peak {peak}");
                for ch in 0..2 {
                    let dc = x.iter().skip(ch).step_by(2).sum::<f32>() / (x.len() / 2) as f32;
                    assert!(db(dc.abs()) < -60.0, "{style:?} DC {dc}");
                }
                let l = lufs(&x, SR);
                assert!((-19.5..-12.5).contains(&l), "{style:?} {q:?} seed {seed}: {l} LUFS");
                sum += l / 3.0;
            }
            assert!((-17.7..-14.3).contains(&sum), "{style:?} {q:?}: {sum} LUFS");
        }
    }
}

/// Kicks must be heard where the grid says, not where a buffer happens to end.
#[test]
fn beats_land_on_the_grid() {
    let st = State { style: Style::Synthwave, intensity: 0.9, ..State::default() };
    let x = play(st, Quality::High, 4, 20, &[Layer::Beat]);
    let mut c = Composer::new(4);
    let mut start = LOOKAHEAD_MS / 1000.0;
    let mut checked = 0;
    let level = |t: f32| {
        let i = (t * SR) as usize * 2;
        x.get(i..i + 192).map_or(0.0, |w| w.iter().fold(0.0f32, |m, v| m.max(v.abs())))
    };
    while start < 16.0 {
        let b = c.next_bar(&st);
        let beat = 60.0 / b.tempo;
        for e in b.events.as_slice() {
            if e.inst == Inst::Kick && e.beat.fract() == 0.0 && b.index > 0 && b.index + 1 < b.of {
                // The limiter holds everything back by five blocks.
                let t = start + e.beat * beat + 5.0 * BLOCK as f32 / SR;
                let (before, after) = (level(t - 0.003), level(t + 0.003));
                if before < 0.03 {
                    assert!(after > 0.1, "kick at {t}: {before} then {after}");
                    checked += 1;
                }
            }
        }
        start += 4.0 * beat;
    }
    assert!(checked > 8, "only {checked} kicks could be checked");
}

#[test]
fn buffer_size_does_not_matter_and_seeds_do() {
    let run = |seed: u64, size: usize| {
        let (mut m, _) = Music::new(44_100.0, seed, Quality::Low, State::default());
        let mut x = vec![0.0f32; 44_100 * 2 * 3];
        for b in x.chunks_mut(size) {
            m.fill(b);
        }
        x
    };
    let a = run(1, 256);
    assert_eq!(a, run(1, 256));
    assert_eq!(a, run(1, 1410));
    assert_ne!(a, run(2, 256));
}

/// Loudness of every 100 ms, to find holes and jumps.
fn steps(x: &[f32]) -> Vec<f32> {
    x.as_chunks::<9600>().0.iter().map(|w| db((w.iter().map(|v| v * v).sum::<f32>() / 9600.0).sqrt())).collect()
}

#[test]
fn a_change_of_style_leaves_no_hole() {
    for (a, b) in [(Style::Rock, Style::Synthwave), (Style::Synthwave, Style::Pop), (Style::Pop, Style::Rock)] {
        let (mut m, c) = Music::new(SR, 6, Quality::High, State { style: a, intensity: 0.6, ..State::default() });
        let mut x = vec![0.0f32; 48_000 * 2 * 24];
        let (one, two) = x.split_at_mut(48_000 * 2 * 12);
        m.fill(one);
        c.style(b);
        m.fill(two);
        assert_eq!(m.bar().style, b);
        for (i, v) in steps(&x[48_000 * 2..]).iter().enumerate() {
            assert!(*v > -48.0, "{a:?} to {b:?}: {v} dB at {} s", 1.0 + i as f32 * 0.1);
        }
    }
}

/// Sustained chords alone: a click would be a jump far above the usual slope.
#[test]
fn pads_do_not_click() {
    let (mut m, c) = Music::new(SR, 8, Quality::High, State { intensity: 0.3, ..State::default() });
    m.solo(&[Layer::Pad]);
    let mut x = vec![0.0f32; 48_000 * 2 * 20];
    for (i, b) in x.chunks_mut(9600).enumerate() {
        // The game changes its mind all the time.
        c.intensity((i % 7) as f32 / 7.0);
        c.night((i % 5) as f32 / 5.0);
        m.fill(b);
    }
    let l: Vec<f32> = x.iter().step_by(2).copied().collect();
    // Second difference picks out steps.
    let d: Vec<f32> = l.windows(3).map(|w| (w[0] - 2.0 * w[1] + w[2]).abs()).collect();
    let loud = l.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    let worst = d.iter().fold(0.0f32, |m, v| m.max(*v));
    assert!(worst < loud * 0.25, "step of {worst} in a sound of {loud}");
}

/// The whole voice, filter saturation included, on its highest usual notes.
#[test]
fn synth_voices_do_not_alias() {
    let saw = Saw::new(SR);
    for (inst, style, key) in [
        (Inst::Lead, Style::Synthwave, 81.0),
        (Inst::Lead, Style::Pop, 81.0),
        (Inst::Arp, Style::Synthwave, 86.0),
        (Inst::Arp, Style::Pop, 86.0),
        (Inst::Bell, Style::Pop, 90.0),
        (Inst::Bass, Style::Synthwave, 40.0),
    ] {
        let mut p = crate::engine::patch(inst, style, 0, false);
        // Beating and vibrato would hide what is looked for.
        p.stack = 1;
        p.vibrato = 0.0;
        p.sub = 0.0;
        p.amp = Adsr { a: 0.01, d: 1.0, s: 1.0, r: 0.1 };
        p.filt = Adsr { a: 0.01, d: 0.05, s: 0.6, r: 0.1 };
        let mut v = SynthVoice::new(p);
        v.start(&p, 0, key, 1.0, i64::MAX / 2, 0, 1, SR);
        let mut x = vec![0.0f32; 65536];
        for b in x.as_chunks_mut::<BLOCK>().0 {
            v.render(b, &saw, 0.8, SR);
        }
        // Bells have partials between the harmonics: a ratio of 3.5 repeats
        // at half the pitch.
        let hz = midi_hz(key) * if inst == Inst::Bell { 0.5 } else { 1.0 };
        let j = junk(&x[32768..], hz);
        assert!(j < -58.0, "{inst:?} {style:?}: {j} dB");
    }
}

#[test]
fn stingers_come_on_the_next_beat_and_in_key() {
    for style in STYLES {
        let st = State { style, leitmotif: 5, ..State::default() };
        for s in [Stinger::Found, Stinger::Victory, Stinger::Fail, Stinger::Spotted, Stinger::Meow, Stinger::Leitmotif] {
            let mut c = Composer::new(3);
            let mut out = Events::new();
            for _ in 0..12 {
                let b = c.next_bar(&st).clone();
                for beat in 0..4 {
                    c.stinger(s, beat as f32, &st, &mut out);
                    assert!(!out.as_slice().is_empty());
                    let ok = b.mode.mask() | b.chords[beat / 2].mask();
                    for e in out.as_slice() {
                        assert!(ok >> (e.key - b.tonic).rem_euclid(12) & 1 == 1, "{s:?} {e:?} in {:?}", b.mode);
                    }
                }
            }
            let (mut m, ctl) = Music::new(SR, 3, Quality::Low, st);
            m.solo(&[Layer::Comment]);
            let mut x = vec![0.0f32; 48_000 * 2 * 3];
            let (a, b) = x.split_at_mut(48_000 * 2);
            m.fill(a);
            ctl.stinger(s);
            m.fill(b);
            assert!(a.iter().all(|v| v.abs() < 1e-3));
            let on = b.iter().position(|v| v.abs() > 0.01).expect("a stinger must sound") as f32 / 2.0 / SR;
            assert!(on < 60.0 / m.bar().tempo + 0.06, "{s:?} came after {on} s");
        }
    }
}

/// Several songs in a row with a restless game.
#[test]
fn a_long_session_stays_healthy() {
    let (mut m, c) = Music::new(44_100.0, 11, Quality::Low, State::default());
    let mut x = vec![0.0f32; 44_100 * 2];
    let mut r = crate::rng::Rng::new(4);
    for s in 0..300 {
        if s % 11 == 0 {
            c.intensity(r.unit());
            c.danger((r.unit() * 2.0 - 1.0).max(0.0));
            c.mood(r.bi());
            c.night(r.unit());
            c.leitmotif(r.below(9) as u32);
        }
        if s % 60 == 59 {
            c.style(STYLES[r.below(3)]);
        }
        m.fill(&mut x);
        let peak = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!(x.iter().all(|v| v.is_finite()) && peak < 0.9 && peak > 0.02, "second {s}: peak {peak}");
    }
    assert!(m.bar().song >= 1);
}

#[test]
fn it_steps_back_for_a_call_and_returns() {
    let level = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
    let play = |duck: bool| {
        let (mut m, c) = Music::new(SR, 4, Quality::Low, State::default());
        let mut x = vec![0.0; 48_000 * 2 * 4];
        let mut out = vec![];
        for on in [false, true, false] {
            c.duck(if on && duck { 1.0 } else { 0.0 });
            m.fill(&mut x);
            out.push(level(&x[48_000 * 6..]));
        }
        out
    };
    let (a, b) = (play(true), play(false));
    let db = |i: usize| 20.0 * (a[i] / b[i]).log10();
    assert!(db(0).abs() < 0.01 && (db(1) + 7.0).abs() < 0.2 && db(2).abs() < 0.2, "{a:?} {b:?}");
}
