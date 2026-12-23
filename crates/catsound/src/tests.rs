use crate::bank::{Bank, Clip, Entry, Kind, RATE, Shape};
use crate::rng::Rng;
use crate::*;

const SR: f32 = 48_000.0;

/// A made-up bank, so that the machinery can be tested against sounds whose
/// pitch is known exactly.
fn toy() -> Arc<Bank> {
    let note = |hz: f32, secs: f32| -> Vec<f32> {
        (0..(secs * RATE) as usize)
            .map(|i| {
                let t = i as f32 / RATE;
                (1..8).map(|h| (std::f32::consts::TAU * hz * h as f32 * t).sin() / h as f32).sum::<f32>() * 0.15
            })
            .collect()
    };
    let mut r = Rng::new(5);
    let mut noise = |secs: f32| -> Vec<f32> { (0..(secs * RATE) as usize).map(|_| r.bell() * 0.3).collect() };
    let mut clips = vec![];
    let mut add = |name, kind, shape, who, x| {
        let e = Entry {
            name,
            kind,
            shape,
            who,
            #[cfg(feature = "embed")]
            ogg: &[],
        };
        clips.push(Clip::from_samples(&e, x));
    };
    add("m0", Kind::Meow, Shape::Voiced, 0, note(500.0, 0.8));
    add("m1", Kind::Meow, Shape::Voiced, 1, note(620.0, 0.7));
    add("m2", Kind::Meow, Shape::Voiced, 1, note(560.0, 0.9));
    add("hiss", Kind::Hiss, Shape::Noise, 0, noise(0.7));
    add("bark", Kind::Bark, Shape::Hit, 2, note(400.0, 0.2));
    add("purr", Kind::Purr, Shape::Loop, 0, note(100.0, 4.0));
    add("rain", Kind::Rain, Shape::Loop, 0, noise(5.0));
    add("step", Kind::StepHard, Shape::Hit, 0, noise(0.1));
    Arc::new(Bank { clips })
}

fn flat(clip: u16) -> Call {
    Call {
        clip,
        wait: 0.0,
        gain: 1.0,
        pitch: [1.0; 3],
        body: 1.0,
        stretch: 1.0,
        lilt: 1.0,
        rough: 0.0,
        tone: 0.0,
        tremble: 0.0,
        roll: 0.0,
        part: [0.0, 1.0],
        weight: 1.0,
    }
}

const HERE: Spot = Spot { at: [0.0, 0.0, 1.0], wall: 0.0 };

/// Left channel of `call`, played `secs` long.
fn hear_call(bank: &Arc<Bank>, call: Call, spot: Spot, secs: f32) -> Vec<f32> {
    let (mut e, mut s) = new(SR, bank.clone(), 1);
    s.ring.send(Message::Call { from: 1, spot, call });
    let mut x = vec![0.0; (secs * SR) as usize * 2];
    e.fill(&mut x);
    x.chunks(2).map(|f| f[0]).collect()
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

/// Includes a little echo, so up to 60 ms too long.
fn length(x: &[f32]) -> f32 {
    let top = x.iter().fold(0.0f32, |a, v| a.max(v.abs()));
    x.iter().rposition(|v| v.abs() > top * 0.1).unwrap_or(0) as f32 / SR
}

/// Pitch by counting upward crossings of the filtered wave.
fn hz(x: &[f32]) -> f32 {
    let (mut p, mut q) = (space::Pole::default(), space::Pole::default());
    p.set(300.0, SR);
    q.set(300.0, SR);
    let y: Vec<f32> = x.iter().map(|v| q.run(p.run(*v))).collect();
    let up: Vec<usize> = (1..y.len()).filter(|&i| y[i - 1] < 0.0 && y[i] >= 0.0).collect();
    (up.len() - 1) as f32 * SR / (up[up.len() - 1] - up[0]) as f32
}

#[test]
fn left_alone_it_sounds_as_recorded() {
    let b = toy();
    let x = hear_call(&b, flat(0), HERE, 0.9);
    let mid = &x[9_600..28_800];
    assert!((hz(mid) / 500.0 - 1.0).abs() < 0.01, "{}", hz(mid));
    let want = rms(&b.clips[0].samples()[6_400..19_200]);
    assert!((rms(mid) / want / 0.85 - 1.0).abs() < 0.2, "{} {want}", rms(mid));
    assert!((length(&x) - 0.83).abs() < 0.035, "{}", length(&x));
}

#[test]
fn pitch_length_and_body_change_on_their_own() {
    let b = toy();
    for p in [0.6, 0.8, 1.25, 1.7] {
        let x = hear_call(&b, Call { pitch: [p; 3], ..flat(0) }, HERE, 0.9);
        assert!((hz(&x[9_600..28_800]) / 500.0 / p - 1.0).abs() < 0.02, "{p}: {}", hz(&x[9_600..28_800]));
        assert!((length(&x) - 0.83).abs() < 0.035, "{p}: {}", length(&x));
    }
    for s in [0.5, 1.8] {
        let x = hear_call(&b, Call { stretch: s, ..flat(0) }, HERE, 1.7);
        assert!((hz(&x[4_800..16_800]) / 500.0 - 1.0).abs() < 0.02, "{s}");
        assert!((length(&x) - 0.8 * s - 0.03).abs() < 0.04, "{s}: {}", length(&x));
    }
    for k in [0.75, 1.4] {
        let x = hear_call(&b, Call { body: k, ..flat(0) }, HERE, 0.9);
        assert!((hz(&x[9_600..28_800]) / 500.0 - 1.0).abs() < 0.02, "{k}");
    }
}

#[test]
fn a_call_can_go_up() {
    let x = hear_call(&toy(), Call { pitch: [0.8, 1.0, 1.3], ..flat(0) }, HERE, 0.9);
    let (a, b) = (hz(&x[2_400..7_200]), hz(&x[31_200..36_000]));
    assert!(a < 430.0 && b > 610.0, "{a} {b}");
}

#[test]
fn no_two_calls_are_the_same() {
    let b = toy();
    let (_, mut s) = new(SR, b.clone(), 3);
    let v = Voice::new(Species::Cat, 4, 1.0, 1.0);
    let mut seen: Vec<Call> = vec![];
    let mut last = None;
    for _ in 0..200 {
        let p = s.say(9, &v, Mood::Sad, 0.2, HERE);
        let c = p.calls().next().unwrap().1;
        assert_ne!(Some(c.clip), last, "same recording twice in a row");
        assert!(!seen.contains(&c));
        last = Some(c.clip);
        seen.push(c);
    }
}

#[test]
fn moods_choose_their_calls() {
    let b = toy();
    let (_, mut s) = new(SR, b, 3);
    let v = Voice::new(Species::Cat, 4, 1.0, 1.0);
    let mut all = |m, x| -> Vec<(Kind, Call)> { (0..60).flat_map(|_| s.say(1, &v, m, x, HERE).calls().collect::<Vec<_>>()).collect() };
    let mean = |c: &[(Kind, Call)], f: fn(&Call) -> f32| c.iter().map(|c| f(&c.1)).sum::<f32>() / c.len() as f32;
    // Trills belong to good moods only.
    for (m, x) in [(Mood::Afraid, 0.2), (Mood::Afraid, 0.9), (Mood::Angry, 0.2), (Mood::Angry, 0.9), (Mood::Sad, 0.7)] {
        assert!(all(m, x).iter().all(|c| c.0 != Kind::Trill), "{m:?}");
    }
    assert!(all(Mood::Friendly, 0.7).iter().any(|c| c.0 == Kind::Trill));
    assert!(all(Mood::Angry, 0.9).iter().any(|c| c.0 == Kind::Yowl));
    assert!(all(Mood::Afraid, 0.9).iter().any(|c| c.0 == Kind::Hiss));
    let (sad, play) = (all(Mood::Sad, 0.6), all(Mood::Playful, 0.6));
    assert!(mean(&sad, |c| c.stretch) > 1.5 * mean(&play, |c| c.stretch));
    assert!(mean(&sad, |c| c.pitch[2] / c.pitch[0]) < 0.85);
    assert!(mean(&play, |c| c.pitch[1]) > 1.15 * mean(&sad, |c| c.pitch[1]));
    assert!(mean(&all(Mood::Angry, 0.9), |c| c.weight) > 0.9);
}

#[test]
fn hush_and_distance_make_it_quiet() {
    let b = toy();
    let (mut e, mut s) = new(SR, b.clone(), 1);
    s.ring.send(Message::Call { from: 1, spot: HERE, call: flat(0) });
    let mut x = vec![0.0; 9_600];
    e.fill(&mut x);
    s.hush(1);
    e.fill(&mut x);
    e.fill(&mut x);
    assert_eq!(e.playing(), 0);
    let far = |z| rms(&hear_call(&b, flat(0), Spot { at: [0.0, 0.0, z], wall: 0.0 }, 0.8));
    assert!(far(1.0) > far(6.0) * 2.0 && far(6.0) > far(30.0) * 2.0);
}

#[test]
fn a_purr_starts_deepens_and_stops() {
    let (mut e, mut s) = new(SR, toy(), 1);
    let v = Voice::new(Species::Cat, 1, 1.0, 1.0);
    let mut x = vec![0.0; SR as usize * 2 * 4];
    let mut at = |level| {
        s.purr(1, &v, level, HERE);
        e.fill(&mut x);
        (rms(&x[SR as usize * 6..]), e.playing())
    };
    let (low, _) = at(0.3);
    let (high, _) = at(1.0);
    let (off, n) = at(0.0);
    assert!(high > low * 2.0 && low > 0.005 && off < 1e-3 && n == 0, "{low} {high} {off} {n}");
}

#[test]
fn important_calls_push_the_music_back() {
    let (mut e, mut s) = new(SR, toy(), 1);
    let d = s.duck();
    s.ring.send(Message::Call { from: 1, spot: HERE, call: flat(0) });
    let mut x = vec![0.0; 9_600 * 2];
    e.fill(&mut x);
    assert!(d.get() > 0.8, "{}", d.get());
    for _ in 0..20 {
        e.fill(&mut x);
    }
    assert!(d.get() < 0.02, "{}", d.get());
}

#[test]
fn buffer_size_does_not_matter() {
    let play = |n: usize| {
        let (mut e, mut s) = new(SR, toy(), 8);
        let v = Voice::new(Species::Cat, 2, 1.0, 1.0);
        s.bed(Bed::Rain, 0.6);
        s.say(1, &v, Mood::Angry, 0.9, HERE);
        let mut x = vec![0.0; 46_080];
        x.chunks_mut(n).for_each(|c| e.fill(c));
        x
    };
    let a = play(46_080);
    assert_eq!(a, play(256));
    assert_eq!(a, play(90));
}

#[test]
fn nothing_breaks_on_nonsense() {
    let (mut e, mut s) = new(SR, toy(), 8);
    let v = Voice::new(Species::Dog, 2, f32::NAN, 1e30);
    let bad = Spot { at: [f32::NAN, 1e30, 0.0], wall: f32::NAN };
    s.listen([0.0; 3], [f32::NAN, 0.0], f32::NAN);
    for i in 0..400u32 {
        let spot = if i % 7 == 0 { bad } else { Spot { at: [0.0; 3], wall: 9.0 } };
        s.say(i, &v, Mood::ALL[i as usize % 6], f32::NAN, spot);
        s.step(Ground::Hard, f32::NAN, f32::NAN, HERE);
        s.purr(i, &v, f32::INFINITY, spot);
        s.bed(Bed::Rain, f32::NAN);
        let mut x = vec![0.0; 2_000];
        e.fill(&mut x);
        assert!(x.iter().all(|v| v.is_finite() && v.abs() < 1.0));
    }
    s.listen([0.0; 3], [0.0, 1.0], 0.0);
    s.say(1, &v, Mood::Angry, 1.0, HERE);
    let mut x = vec![0.0; 40_000];
    e.fill(&mut x);
    assert!(rms(&x) > 0.0, "it must recover");
}

/// Tests on the real recordings.
#[cfg(feature = "embed")]
mod real {
    use super::*;

    #[test]
    fn every_sound_is_there_and_fits() {
        let b = Bank::builtin();
        for k in [Kind::Meow, Kind::Mew, Kind::Trill, Kind::Purr, Kind::Hiss, Kind::Yowl, Kind::Chatter] {
            assert!(b.has(k), "{k:?}");
        }
        for k in [Kind::DogGrowl, Kind::Whine, Kind::Bark, Kind::Gull, Kind::StepGravel, Kind::Rain, Kind::Thunder] {
            assert!(b.has(k), "{k:?}");
        }
        let bytes: usize = crate::clips::CLIPS.iter().map(|e| e.ogg.len()).sum();
        assert!(bytes < 3_000_000, "{bytes}");
        let cats: std::collections::HashSet<u8> = b.of(Kind::Meow).map(|c| c.1.who).collect();
        assert!(cats.len() >= 4, "only {} cats meow", cats.len());
        for c in &b.clips {
            let top = c.samples().iter().fold(0.0f32, |a, v| a.max(v.abs()));
            assert!(top > 0.05 && top < 1.0 && c.samples().iter().all(|v| v.is_finite()), "{} {top}", c.name);
            if c.shape == Shape::Voiced {
                assert!(c.voiced() > 0.6 && c.hz() > 170.0 && c.hz() < 1700.0, "{} {} {}", c.name, c.voiced(), c.hz());
            }
        }
    }

    #[test]
    fn every_effect_is_heard_and_never_the_same_twice() {
        let b: Arc<Bank> = Bank::builtin().into();
        for (i, f) in Effect::ALL.into_iter().enumerate() {
            assert_eq!(f as usize, i);
            let (mut e, mut s) = new(SR, b.clone(), 3);
            let mut takes = vec![];
            for _ in 0..2 {
                s.effect(f, 0.8, 1.0, HERE);
                let mut out = vec![0.0; (2.5 * SR) as usize * 2];
                e.fill(&mut out);
                assert_eq!(e.playing(), 0, "{f:?} does not end");
                let top = out.iter().fold(0.0f32, |a, v| a.max(v.abs()));
                assert!((0.02..0.9).contains(&top), "{f:?}: {top}");
                takes.push(out);
            }
            assert!(takes[0] != takes[1], "{f:?}");
        }
    }

    #[test]
    fn what_is_made_never_carries_a_recorded_name() {
        let b = Bank::builtin();
        let made = b.clips.iter().filter(|c| c.name.starts_with("made_")).count();
        assert_eq!(made + crate::clips::CLIPS.len(), b.clips.len());
        assert!(b.clips.iter().filter(|c| c.kind == Kind::Made).all(|c| c.name.starts_with("made_")));
    }

    #[test]
    fn every_credit_is_written_down() {
        let text = include_str!("../../../assets/sound/CREDITS.md");
        for e in crate::clips::CLIPS {
            assert!(text.contains(&format!("`{}`", e.name)), "{}", e.name);
        }
        for bad in ["BY-SA", "BY-NC", "BY-ND", "GFDL"] {
            assert!(!text.contains(bad), "{bad}");
        }
    }

    #[test]
    fn calls_are_clean_and_about_equally_loud() {
        let b: Arc<Bank> = Bank::builtin().into();
        for (species, m, x) in [
            (Species::Cat, Mood::Friendly, 0.8),
            (Species::Cat, Mood::Angry, 0.9),
            (Species::Cat, Mood::Afraid, 0.9),
            (Species::Cat, Mood::Playful, 0.8),
            (Species::Dog, Mood::Angry, 0.9),
            (Species::Dog, Mood::Sad, 0.8),
        ] {
            for id in 0..12 {
                let (mut e, mut s) = new(SR, b.clone(), id as u64);
                let v = Voice::new(species, id, if id % 3 == 2 { 0.2 } else { 1.0 }, 1.0);
                let p = s.say(1, &v, m, x, HERE);
                let mut out = vec![0.0; ((p.seconds + 0.2) * SR) as usize * 2];
                e.fill(&mut out);
                let top = out.iter().fold(0.0f32, |a, v| a.max(v.abs()));
                assert!((0.04..0.98).contains(&top), "{species:?} {m:?} {id}: {top}");
                // No clicks: no bend in the wave that stands far out from the 20 ms around it.
                let one: Vec<f32> = out.chunks(2).map(|f| f[0]).collect();
                let bend: Vec<f32> = one.windows(3).map(|w| (w[2] - 2.0 * w[1] + w[0]).abs()).collect();
                for (i, w) in bend.windows(960).enumerate().step_by(240) {
                    let mean = w.iter().sum::<f32>() / 960.0;
                    let most = w[360..600].iter().fold(0.0f32, |a, v| a.max(*v));
                    assert!(most < 0.02 || most < 18.0 * mean, "{species:?} {m:?} {id} at {i}: {most} against {mean}");
                }
            }
        }
    }
}
