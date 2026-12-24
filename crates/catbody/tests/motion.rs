//! Movement by numbers. `cargo test -p catbody -- --nocapture` prints the table.
use catbody::{CatPose, CatRig, Shape, anatomy::*, demo};
use glam::{Quat, Vec3};

#[derive(Debug, Default, Clone)]
struct Stats {
    /// Largest shift of a standing paw's toes, millimetres, over one stance.
    slip: f32,
    /// Lowest paw joint over the ground, millimetres (10 is standing).
    low: f32,
    /// Fastest turn of any limb or trunk joint, and of the tail, rad/s, at 60 Hz.
    joint: f32, joint_at: String, jt: f32,
    tail: f32, tt: f32,
    head: f32, ht: f32,
    hips: [f32; 2], withers: [f32; 2],
    bone: f32,
    /// Range of each joint angle in degrees: shoulder elbow wrist hip knee ankle.
    ang: [[f32; 2]; 6],
    reach: f32, flex: [f32; 2],
    nan: bool,
}
fn run(sc: &demo::Scene, hz: f32, shape: Shape) -> Stats {
    let mut rig = CatRig::new(shape, 7); rig.scale = shape.size(); let sscale = rig.scale;
    let dt = 1.0 / hz; let mut st = Stats { low: 1e3, hips: [1e3, -1e3], withers: [1e3, -1e3], ang: [[1e3, -1e3]; 6], flex: [1e3, -1e3], ..Default::default() };
    let mut stance: [Option<Vec3>; 4] = [None; 4]; let mut old: Option<Vec<Quat>> = None; let mut was_ground = 0;
    let n = ((sc.warm + sc.dur) * hz) as usize;
    for k in 0..=n {
        let t = k as f32 * dt; let pose = (sc.pose)(t); rig.update(&pose, dt, &sc.ground);
        if rig.p.iter().any(|p| !p.is_finite()) || rig.q.iter().any(|q| !q.is_finite()) { st.nan = true; return st; }
        let measure = t >= if sc.warm < 0.1 { 0.12 } else { 0.3 }; // a scene may begin in mid-air, on its back: the first moments are a jump cut
        for i in 0..4 {
            let (p, on, _) = rig.paw(i); let tip = rig.toe_tip(i);
            if on { match stance[i] { Some(a) => if measure { st.slip = st.slip.max((tip - a).length() * 1000.0) }, None => stance[i] = Some(tip) } } else { stance[i] = None; }
            // On stairs a swinging paw may brush a riser; a standing one must be on top.
            if pose.mode == catbody::Mode::Ground && (on || sc.name != "stairs") { st.low = st.low.min((p.y - (sc.ground)(p.x, p.z, p.y)) * 1000.0 / sscale); }
            if measure { let a = rig.angles(i); for j in 0..3 { let r = &mut st.ang[j + if i < 2 { 0 } else { 3 }]; r[0] = r[0].min(a[j]); r[1] = r[1].max(a[j]); } if on { st.reach = st.reach.max(rig.reach(i)); } }
        }
        was_ground += 1;
        // Joint speed relative to the parent bone, so that turning the whole cat does not count.
        let loc: Vec<Quat> = (0..HARD_BONES).map(|b| BONES[b].parent.map_or(rig.q[b], |p| rig.q[p].inverse() * rig.q[b])).collect();
        if let (Some(o), true) = (&old, measure) { for b in 0..HARD_BONES {
            let w = o[b].angle_between(loc[b]) * hz; let toe = matches!(BONES[b].name.trim_end_matches(['L', 'R']), "manus" | "pes" | "ear" | "mandible");
            if TAIL.contains(&b) { if w > st.tail { st.tail = w; st.tt = t; } } else if b == SKULL { if w > st.head { st.head = w; st.ht = t; } } else if !toe && w > st.joint { st.joint = w; st.joint_at = BONES[b].name.clone(); st.jt = t; }
        } }
        old = Some(loc);
        if measure { let (h, w, f) = rig.trunk(); for (r, v) in [(&mut st.hips, h), (&mut st.withers, w), (&mut st.flex, f)] { r[0] = r[0].min(v); r[1] = r[1].max(v); } }
        // Bones keep their length: every joint sits where its parent carries it. The blades slide.
        for b in 1..HARD_BONES { let name = &BONES[b].name; if name.starts_with("scapula") { continue; } let p = BONES[b].parent.unwrap(); let want = rig.rest.off[b].length(); st.bone = st.bone.max((rig.p[b].distance(rig.p[p]) - want).abs() * 1000.0); }
    }
    let _ = was_ground; st
}
fn show(name: &str, s: &Stats) {
    let r = |a: [f32; 2], k: f32| format!("{:.0}..{:.0}", a[0] * k, a[1] * k);
    if s.nan { println!("{name} NOT A NUMBER"); return; }
    println!("{name:12} slip {:4.1} low {:5.1} joint {:5.1} {:9}@{:4.2} tail {:5.1}@{:4.2} head {:4.1}@{:4.2} bone {:.2} reach {:.2} hips {:9} withers {:9} flex {:9} | {}", s.slip, s.low, s.joint, s.joint_at, s.jt, s.tail, s.tt, s.head, s.ht, s.bone, s.reach, r(s.hips, 1000.0), r(s.withers, 1000.0), r(s.flex, 57.3), s.ang.iter().map(|a| r(*a, 1.0)).collect::<Vec<_>>().join(" "));
}
/// Every scene, one line each. `SCENE=walk,trot HZ=30 AGE=0.3 cargo test -p catbody table -- --nocapture`
#[test]
fn table() {
    let v = |k: &str| std::env::var(k).ok().filter(|s| !s.is_empty()); let only = v("SCENE"); let f = |k: &str, d: f32| v(k).and_then(|s| s.parse().ok()).unwrap_or(d);
    for s in demo::SCENES { if only.as_ref().is_none_or(|o| o.split(',').any(|x| x == s.name)) { show(s.name, &run(s, f("HZ", 60.0), Shape { age: f("AGE", 1.0), build: f("BUILD", 0.0) })); } }
}

/// What every scene has to keep to. Millimetres, radians a second, degrees.
fn check(sc: &demo::Scene, hz: f32, shape: Shape, wrong: &mut Vec<String>) {
    let s = run(sc, hz, shape); let kit = shape.age < 0.7; let mut say = |what: &str, v: f32, max: f32| if v.is_nan() || v > max { wrong.push(format!("{} at {hz} Hz, age {}: {what} {v:.1}, allowed {max:.1}", sc.name, shape.age)) };
    if s.nan { say("not a number", f32::NAN, 0.0); return; }
    let fast = matches!(sc.name, "gallop" | "sprint" | "sprintcurve" | "stop" | "ramp" | "climb" | "stairs");
    say("paw slip", s.slip, if fast { 8.0 } else { 6.0 });
    say("paw below the ground", -(s.low - 0.0).min(0.0), 0.0); if !kit { say("paw joint sinks", 10.0 - s.low, 2.5); }
    say("bone stretch", s.bone, 3.0);
    say("tail speed", s.tail, 12.5);
    say("head speed", s.head, if kit { 14.0 } else { 12.0 });
    // At high frame rates a short snap shows in full, at low ones it is averaged.
    say("joint speed", s.joint, match sc.name { "stand" | "crouch" | "hiss" | "eat" | "bite" | "mark" => 25.0, "walk" | "slow" | "limp" | "greet" | "sit" | "seated" | "groom" | "loaf" | "sleep" | "turn" | "stalk" => 45.0, "biscuits" | "biscuitsup" | "biscuitsloaf" | "slowblink" | "away" | "trying" | "earflick" | "lick" | "closer" => 45.0, "bump" => 25.0, _ => 185.0 } * if kit { 1.5 } else { 1.0 });
    if !kit { for (name, a, lo, hi) in [("shoulder", s.ang[0], 28.0, 176.0), ("elbow", s.ang[1], 14.0, 174.0), ("wrist", s.ang[2], 5.0, 180.0), ("hip", s.ang[3], 25.0, 170.0), ("knee", s.ang[4], 8.0, 170.0), ("ankle", s.ang[5], 14.0, 165.0)] { say(&format!("{name} closes too far, below {lo}: by"), lo - a[0], 0.0); say(&format!("{name} opens too far, above {hi}: by"), a[1] - hi, 0.0); } }
}
fn check_all(rates: &[f32], shape: Shape, skip: &[&str]) {
    let mut wrong = vec![];
    for &hz in rates { for s in demo::SCENES { if !skip.contains(&s.name) { check(s, hz, shape, &mut wrong); } } }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}
#[test]
fn adult_moves_within_limits() { check_all(&[60.0, 90.0, 144.0], Shape::default(), &[]); }
#[test]
fn builds_move_within_limits() { check_all(&[60.0], Shape { age: 1.0, build: 1.0 }, &[]); check_all(&[60.0], Shape { age: 1.0, build: -1.0 }, &[]); }
/// Half-grown kittens manage everything but full-size stairs, which they have to hop.
#[test]
fn half_grown_moves_within_limits() { check_all(&[60.0], Shape { age: 0.5, build: 0.0 }, &["stairs"]); }
/// Slow and uneven frames, any age: finite, bounded, on the ground.
#[test]
fn stable_at_any_rate() {
    for age in [0.0, 0.3, 1.0] { for hz in [15.0, 24.0, 30.0, 144.0] { for sc in demo::SCENES {
        if age < 0.5 && sc.name == "stairs" { continue; }
        let s = run(sc, hz, Shape { age, build: 0.0 });
        assert!(!s.nan && s.hips[0] > 0.04 && s.hips[1] < 0.4 && s.withers[0] > 0.04 && s.withers[1] < 0.4 && s.low > -1.0 && s.tail < 13.0, "{} {hz} Hz age {age}: {s:?}", sc.name);
    } } }
    let mut rig = CatRig::new(Shape::default(), 3); let sc = demo::scene("ramp").unwrap(); let (mut t, mut k) = (0.0, 0u32);
    while t < 6.0 { k = k.wrapping_mul(1664525).wrapping_add(1013904223); let dt = 0.004 + 0.07 * (k >> 16) as f32 / 65535.0; t += dt; rig.update(&(sc.pose)(t), dt, &sc.ground); let (h, w, _) = rig.trunk(); assert!(h > 0.12 && h < 0.32 && w > 0.12 && w < 0.32, "{t}: {h} {w}"); }
}
#[test]
fn baked_files_load() {
    let load = |f: &str| catbody::asset::Pack::from_bytes(&std::fs::read(format!("{}/../../assets/{f}", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap();
    let cat = load("cat.bin");
    for lod in 0..4 { let m = cat.skin(lod).unwrap();
        assert!(m.pos.len() > 200 && m.idx.len().is_multiple_of(3) && m.idx.iter().all(|&i| (i as usize) < m.pos.len()));
        assert!(m.weights.iter().all(|w| (w.iter().sum::<f32>() - 1.0).abs() < 0.02) && m.bones.iter().flatten().all(|&b| (b as usize) < BONE_COUNT));
    }
    let bones = load("skeleton.bin").rigid("bones").unwrap(); assert!(bones.bone.iter().all(|&b| (b as usize) < BONE_COUNT));
    assert!(catbody::asset::Pack::from_bytes(b"not a cat").is_none());
}
/// Muscles thicken as they shorten, and soft parts swing after a landing and come to rest again.
#[test]
fn flesh_follows_and_settles() {
    let play = |name: &str, until: f32| { let sc = demo::scene(name).unwrap(); let mut r = CatRig::new(Shape::default(), 7); let mut t = 0.0; while t < until { r.update(&(sc.pose)(t), 1.0 / 60.0, &sc.ground); t += 1.0 / 60.0; } r };
    let (up, low) = (play("stand", 2.0), play("crouch", 2.0));
    let mut changed = 0;
    for (i, m) in catbody::muscles::MUSCLES.iter().enumerate() {
        let len = |r: &CatRig| { let at = |b: usize, p: Vec3| r.frame.joints[b].transform_point3(p); at(m.origin.0, m.origin.1).distance(at(m.insertion.0, m.insertion.1)) };
        let (shorter, thicker) = (1.0 - len(&low) / len(&up), low.frame.muscles[i] - up.frame.muscles[i]);
        if shorter.abs() > 0.08 { changed += 1; assert_eq!(shorter > 0.0, thicker > 0.0, "muscle {i}: shorter by {shorter:.2}, thicker by {thicker:.4}"); }
    }
    assert!(changed > 8, "only {changed} muscles changed length");
    let sc = demo::scene("land").unwrap(); let mut r = CatRig::new(Shape::default(), 7); let still = |t: f32| CatPose { vel: Vec3::ZERO, ..(sc.pose)(t) };
    let end = sc.warm + sc.dur; let (mut t, mut last, mut most, mut rest) = (0.0, vec![], 0.0f32, 0.0f32);
    while t < end + 3.0 {
        let p = if t < end { (sc.pose)(t) } else { still(end) }; r.update(&p, 1.0 / 60.0, &sc.ground); t += 1.0 / 60.0;
        if !last.is_empty() { let d = r.frame.muscles.iter().zip(&last).map(|(a, b): (&f32, &f32)| (a - b).abs()).fold(0.0, f32::max); if t < end { most = most.max(d); } else if t > end + 2.5 { rest = rest.max(d); } }
        last = r.frame.muscles.clone();
    }
    assert!(most > 0.0003 && rest < most * 0.1, "moved {most}, at rest {rest}");
}
/// Where a paw slips and which joints snap. `WHERE=stairs HZ=144 cargo test ... whereabouts -- --nocapture`
#[test]
fn whereabouts() {
    let Ok(name) = std::env::var("WHERE") else { return }; let hz: f32 = std::env::var("HZ").ok().and_then(|s| s.parse().ok()).unwrap_or(60.0);
    let sc = demo::scene(&name).unwrap(); let mut rig = CatRig::new(Shape::default(), 7); let mut at = [None::<Vec3>; 4]; let mut old: Vec<Quat> = vec![]; let n = ((sc.warm + sc.dur) * hz) as usize;
    for k in 0..=n { let t = k as f32 / hz; rig.update(&(sc.pose)(t), 1.0 / hz, &sc.ground);
        let mut line = String::new();
        for i in 0..4 { let (_, on, load) = rig.paw(i); let p = rig.toe_tip(i); if on { let a = at[i].get_or_insert(p); let d = (p - *a) * 1000.0; if d.length() > 4.0 { line += &format!(" paw{i} {d:.1} load {load:.2} reach {:.3}", rig.reach(i)); } } else { at[i] = None; } }
        let loc: Vec<Quat> = (0..HARD_BONES).map(|b| BONES[b].parent.map_or(rig.q[b], |p| rig.q[p].inverse() * rig.q[b])).collect();
        if !old.is_empty() { for b in 52..HARD_BONES { let w = old[b].angle_between(loc[b]) * hz; if w > 60.0 && !BONES[b].name.starts_with("manus") && !BONES[b].name.starts_with("pes") { let i = if b < 61 { 0 } else { 1 } + if (b - 52) % 9 > 4 { 2 } else { 0 }; line += &format!(" {} {w:.0} (reach {:.3}, down {})", BONES[b].name, rig.reach(i), rig.paw(i).1); } } }
        for i in 0..2 { let a = rig.angles(i)[0]; if a < 30.0 { line += &format!(" shoulder{i} {a:.1} (reach {:.2})", rig.reach(i)); } }
        old = loc; if !line.is_empty() { println!("{t:.3}{line}"); }
    }
}
/// Every sign on every posture, alone and all together: smooth, finite, visible, and gone again afterwards.
#[test]
fn signs_layer_on_every_posture() {
    use catbody::{Posture, Signs};
    let z = Signs::default();
    let signs: [(&str, Signs); 13] = [("knead", Signs { knead: 1.0, ..z }), ("blink", Signs { blink: 1.0, ..z }), ("whiskers", Signs { whiskers: 1.0, ..z }), ("twitch", Signs { twitch: 1.0, ..z }), ("ear_flick", Signs { ear_flick: [1.0; 2], ..z }), ("ears_back", Signs { ears_back: 1.0, ..z }), ("away", Signs { away: -1.0, ..z }), ("floor", Signs { floor: 1.0, ..z }), ("hold", Signs { hold: 1.0, ..z }), ("bump", Signs { bump: 1.0, ..z }), ("lick", Signs { lick: 1.0, ..z }), ("lean", Signs { lean: 1.0, ..z }),
        ("all", Signs { knead: 1.0, blink: 0.4, whiskers: 1.0, twitch: 1.0, ear_flick: [1.0; 2], ears_back: 0.5, away: 1.0, floor: 0.5, hold: 1.0, bump: 0.5, lick: 0.5, lean: 1.0, glam: None })];
    for posture in [Posture::Stand, Posture::Sit, Posture::Loaf, Posture::Sleep] { for (name, on) in signs {
        let (mut a, mut b) = (CatRig::new(Shape::default(), 7), CatRig::new(Shape::default(), 7)); let mut old: Vec<Quat> = vec![]; let (mut most, mut after) = (0.0f32, 0.0f32);
        for k in 0..900 {
            let t = k as f32 / 60.0; let look = Some(Vec3::new(0.0, 0.2, 0.8)); let p = CatPose { posture, look, ..Default::default() };
            a.update(&CatPose { signs: if (6.0..8.5).contains(&t) { on } else { z }, ..p.clone() }, 1.0 / 60.0, &|_, _, _| 0.0); b.update(&p, 1.0 / 60.0, &|_, _, _| 0.0);
            assert!(a.p.iter().all(|p| p.is_finite()) && a.q.iter().all(|q| q.is_finite()), "{name} {posture:?}");
            let q: Vec<Quat> = (0..HARD_BONES).map(|b| BONES[b].parent.map_or(a.q[b], |p| a.q[p].inverse() * a.q[b])).collect();
            if t > 5.8 { for (i, (x, y)) in old.iter().zip(&q).enumerate() { let w = x.angle_between(*y) * 60.0; assert!(w < 45.0, "{name} {posture:?} at {t:.2} s: {} turns at {w:.0} rad/s", BONES[i].name); } }
            old = q;
            let f = |r: &CatRig| { let mut v = vec![r.frame.lids[0], r.frame.whiskers[0], r.frame.whiskers[1], r.frame.tongue]; for b in [SKULL, EARS[0], EARS[1], POUCH, LIMB0[0] + 4] { v.extend((r.frame.joints[b].transform_point3(BONES[b].tail) * 12.0).to_array()); } v };
            let d = f(&a).iter().zip(f(&b)).map(|(x, y)| (x - y).abs()).fold(0.0, f32::max);
            if (6.0..8.5).contains(&t) { most = most.max(d); } if t > 14.5 { after = after.max(d); }
        }
        let quiet = posture == Posture::Sleep && matches!(name, "knead" | "blink"); // asleep, eyes are shut already
        assert!(quiet || most > 0.007, "{name} does nothing in {posture:?}: {most}");
        if !matches!(name, "all" | "ear_flick" | "hold") { assert!(after < 0.75, "{name} does not wear off in {posture:?}: {after}"); }
    } }
}
