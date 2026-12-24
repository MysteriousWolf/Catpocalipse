//! Dogs keep to the same limits as cats. `cargo test -p catbody --test dogs table -- --nocapture`
use catbody::{CatPose, CatRig, DogShape, DogSigns, Posture, anatomy::*, demo::{self, dogs::{SCENES, Scene}}, dog::LIPS};
use glam::{Quat, Vec3};

fn kinds() -> [(&'static str, DogShape); 5] { [("terrier", DogShape::terrier()), ("mongrel", DogShape::mongrel()), ("guard", DogShape::guard()), ("fox", DogShape::fox()), ("puppy", DogShape { age: 0.5, ..DogShape::mongrel() })] }
#[derive(Debug)]
struct Stats { slip: f32, low: f32, joint: (f32, String, f32), tail: f32, head: (f32, f32), hips: [f32; 2], withers: [f32; 2], bone: f32, ang: [[f32; 2]; 6], reach: f32, flex: [f32; 2], nose: f32 }
fn run(sc: &Scene, hz: f32, shape: DogShape) -> Option<Stats> {
    let mut rig = CatRig::new_dog(shape, 7); let bones = &rig.plan.bones; let dt = 1.0 / hz; let wide = [1e3f32, -1e3];
    let mut st = Stats { slip: 0.0, low: 1e3, joint: Default::default(), tail: 0.0, head: (0.0, 0.0), hips: wide, withers: wide, bone: 0.0, ang: [wide; 6], reach: 0.0, flex: wide, nose: 1e3 };
    let mut stance = [None::<Vec3>; 4]; let mut old: Vec<Quat> = vec![];
    for k in 0..=((sc.warm + sc.dur) * hz) as usize {
        let t = k as f32 * dt; let (pose, signs) = (sc.pose)(t); rig.dog = signs; rig.update(&pose, dt, &sc.ground);
        if rig.p.iter().any(|p| !p.is_finite()) || rig.q.iter().any(|q| !q.is_finite()) { return None; }
        let measure = t >= 0.3;
        for i in 0..4 {
            let (p, on, _) = rig.paw(i); let tip = rig.toe_tip(i);
            if on { let a = *stance[i].get_or_insert(tip); if measure { st.slip = st.slip.max((tip - a).length() * 1000.0 / rig.scale); st.reach = st.reach.max(rig.reach(i)); } } else { stance[i] = None; }
            if on || sc.name != "steps" { st.low = st.low.min((p.y - (sc.ground)(p.x, p.z, p.y)) * 1000.0 / rig.scale); }
            if measure { for (j, a) in rig.angles(i).into_iter().enumerate() { let r = &mut st.ang[j + if i < 2 { 0 } else { 3 }]; r[0] = r[0].min(a); r[1] = r[1].max(a); } }
        }
        let loc: Vec<Quat> = (0..HARD_BONES).map(|b| bones[b].parent.map_or(rig.q[b], |p| rig.q[p].inverse() * rig.q[b])).collect();
        if measure && !old.is_empty() { for b in 0..HARD_BONES {
            let w = old[b].angle_between(loc[b]) * hz; let toe = matches!(bones[b].name.trim_end_matches(['L', 'R']), "manus" | "pes" | "ear" | "mandible");
            if TAIL.contains(&b) { st.tail = st.tail.max(w); } else if b == SKULL { if w > st.head.0 { st.head = (w, t); } } else if !toe && w > st.joint.0 { st.joint = (w, bones[b].name.clone(), t); }
        } }
        old = loc;
        if measure { let (h, w, f) = rig.trunk(); for (r, v) in [(&mut st.hips, h), (&mut st.withers, w), (&mut st.flex, f)] { r[0] = r[0].min(v); r[1] = r[1].max(v); }
            let nose = rig.world_of(SKULL, bones[SKULL].tail); st.nose = st.nose.min((nose.y - (sc.ground)(nose.x, nose.z, nose.y)) * 1000.0 / rig.scale); }
        for b in 1..HARD_BONES { if bones[b].name.starts_with("scapula") { continue; } let p = bones[b].parent.unwrap(); st.bone = st.bone.max((rig.p[b].distance(rig.p[p]) - rig.rest.off[b].length()).abs() * 1000.0); }
    }
    Some(st)
}
#[test]
fn table() {
    let v = |k: &str| std::env::var(k).ok().filter(|s| !s.is_empty()); let hz = v("HZ").and_then(|s| s.parse().ok()).unwrap_or(60.0); let (scene, dog) = (v("SCENE"), v("DOG").unwrap_or("mongrel".into()));
    for (name, shape) in kinds().into_iter().filter(|k| dog.split(',').any(|d| d == k.0)) { for sc in SCENES.iter().filter(|s| scene.as_ref().is_none_or(|o| o.split(',').any(|x| x == s.name))) {
        let Some(s) = run(sc, hz, shape) else { println!("{name} {} NOT A NUMBER", sc.name); continue }; let r = |a: [f32; 2], k: f32| format!("{:.0}..{:.0}", a[0] * k, a[1] * k);
        println!("{name:8} {:10} slip {:4.1} low {:5.1} joint {:5.1} {:9}@{:4.2} tail {:5.1} head {:4.1}@{:4.2} bone {:.2} reach {:.2} nose {:4.0} hips {:8} withers {:8} flex {:8} | {}", sc.name, s.slip, s.low, s.joint.0, s.joint.1, s.joint.2, s.tail, s.head.0, s.head.1, s.bone, s.reach, s.nose, r(s.hips, 1000.0), r(s.withers, 1000.0), r(s.flex, 57.3), s.ang.iter().map(|a| r(*a, 1.0)).collect::<Vec<_>>().join(" "));
    } }
}
/// What every scene has to keep to: body millimetres, radians a second, degrees.
fn check(name: &str, shape: DogShape, sc: &Scene, hz: f32, wrong: &mut Vec<String>) {
    let Some(s) = run(sc, hz, shape) else { wrong.push(format!("{name} {} at {hz} Hz: not a number", sc.name)); return };
    let mut say = |what: &str, v: f32, max: f32| if v.is_nan() || v > max { wrong.push(format!("{name} {} at {hz} Hz: {what} {v:.1}, allowed {max:.1}", sc.name)) }; let young = shape.age < 0.9;
    let fast = matches!(sc.name, "gallop" | "sprint" | "flee" | "steps" | "ramp" | "charge" | "mousing"); let down = matches!(sc.name, "bow" | "play" | "rear"); let voice = matches!(sc.name, "bark" | "charge" | "play" | "wait");
    // A step of 16 cm reaches a terrier to the elbow: it scrambles.
    let short = name == "terrier" && sc.name == "steps";
    say("paw slip", s.slip, if short { 10.0 } else if fast || young { 8.0 } else if sc.name == "trot" { 7.0 } else { 6.0 }); say("paw joint sinks", 10.0 - s.low, if young { 6.0 } else if down { 3.5 } else { 2.5 }); say("bone stretch", s.bone, 3.0);
    say("nose in the ground", -s.nose, 0.0); say("tail speed", s.tail, 12.5); say("head speed", s.head.0, if sc.name == "shake" { 22.0 } else if young || voice { 14.0 } else { 12.0 });
    let calm = matches!(sc.name, "stand" | "bark" | "growl" | "whine" | "wag" | "shake" | "wait" | "eat"); say("joint speed", s.joint.0, if calm { 30.0 } else if short { 290.0 } else if fast { 185.0 } else if down { 145.0 } else { 90.0 });
    if !young { for (n, a, lo, hi) in [("shoulder", s.ang[0], 26.0, 176.0), ("elbow", s.ang[1], 14.0, 175.5), ("hip", s.ang[3], 25.0, 178.0), ("knee", s.ang[4], 8.0, 172.0), ("ankle", s.ang[5], 8.0, 170.0)] { say(&format!("{n} closes below {lo} by"), lo - a[0], 0.0); say(&format!("{n} opens above {hi} by"), a[1] - hi, 0.0); } }
}
#[test]
fn dogs_move_within_limits() {
    let mut wrong = vec![]; for (n, d) in kinds() { for hz in [60.0, 90.0, 144.0] { for sc in SCENES { if n == "puppy" && (sc.name == "steps" || hz > 60.0) || sc.name == "mousing" && n != "fox" { continue; } check(n, d, sc, hz, &mut wrong); } } }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}
/// Slow and uneven frames, any dog: finite, bounded, on the ground.
#[test]
fn stable_at_any_rate() {
    for seed in 0..9 { let d = DogShape::from_seed(seed); for hz in [15.0, 24.0, 30.0] { for sc in SCENES {
        let s = run(sc, hz, d).unwrap_or_else(|| panic!("{d:?} {} {hz}", sc.name));
        assert!(s.hips[0] > 0.05 && s.hips[1] < 0.45 && s.withers[0] > 0.05 && s.withers[1] < 0.55 && s.low > -1.0 && s.tail < 13.0, "{} {hz} Hz {d:?}: {s:?}", sc.name);
    } } }
}
/// A cat's scenes do not break a dog either.
#[test]
fn dogs_survive_cat_scenes() {
    for sc in demo::SCENES { let mut rig = CatRig::new_dog(DogShape::mongrel(), 3); for k in 0..((sc.warm + sc.dur) * 60.0) as u32 { rig.update(&(sc.pose)(k as f32 / 60.0), 1.0 / 60.0, &sc.ground); let (h, w, _) = rig.trunk(); assert!(rig.q.iter().all(|q| q.is_finite()) && h < 0.5 && w < 0.5 && h > 0.04, "{} {h} {w}", sc.name); } }
}
/// Every signal on every posture: smooth, visible, and gone again afterwards. And a cat ignores them.
#[test]
fn signals_layer_on_every_posture() {
    let z = DogSigns::default();
    let all: [(&str, DogSigns); 11] = [("wag", DogSigns { wag: 1.0, ..z }), ("bow", DogSigns { bow: 1.0, ..z }), ("sniff", DogSigns { sniff: 1.0, ..z }), ("growl", DogSigns { growl: 1.0, ..z }), ("whine", DogSigns { whine: 1.0, ..z }), ("cower", DogSigns { cower: 1.0, ..z }), ("pant", DogSigns { pant: 1.0, ..z }), ("wait", DogSigns { wait: 1.0, ..z }), ("rear", DogSigns { rear: 1.0, ..z }), ("shake", DogSigns { shake: 1.0, ..z }),
        ("all", DogSigns { wag: 1.0, wag_side: 1.0, bow: 0.4, sniff: 0.3, growl: 0.5, whine: 0.5, cower: 0.5, pant: 0.5, wait: 0.5, rear: 0.0, shake: 1.0 })];
    let mut wrong = vec![];
    for posture in [Posture::Stand, Posture::Sit, Posture::Loaf, Posture::Sleep] { for (name, on) in all {
        if name == "rear" && posture != Posture::Stand { continue; }
        let new = || CatRig::new_dog(DogShape::mongrel(), 7); let (mut a, mut b) = (new(), new()); let bones = &a.plan.bones; let mut old: Vec<Quat> = vec![]; let (mut most, mut after) = (0.0f32, 0.0f32);
        for k in 0..900 {
            let t = k as f32 / 60.0; let p = CatPose { posture, look: Some(Vec3::new(0.0, 0.4, 1.5)), ..Default::default() }; let lit = (6.0..8.5).contains(&t);
            a.dog = if lit { on } else { z }; a.update(&p, 1.0 / 60.0, &|_, _, _| 0.0); b.update(&p, 1.0 / 60.0, &|_, _, _| 0.0);
            assert!(a.p.iter().all(|p| p.is_finite()) && a.q.iter().all(|q| q.is_finite()), "{name} {posture:?}");
            let q: Vec<Quat> = (0..HARD_BONES).map(|b| bones[b].parent.map_or(a.q[b], |p| a.q[p].inverse() * a.q[b])).collect();
            if t > 5.8 { for (i, (x, y)) in old.iter().zip(&q).enumerate() { let w = x.angle_between(*y) * 60.0; if w > 75.0 { wrong.push(format!("{name} {posture:?} at {t:.2} s: {} turns at {w:.0} rad/s", bones[i].name)); } } } old = q;
            let f = |r: &CatRig| { let mut v = vec![r.frame.tongue]; for b in [SKULL, SACRUM, EARS[0], LIPS[0], TAIL.start + 5, LIMB0[0] + 4] { v.extend((r.frame.joints[b].transform_point3(bones[b].tail) * 12.0).to_array()); } v };
            let d = f(&a).iter().zip(f(&b)).map(|(x, y)| (x - y).abs()).fold(0.0, f32::max); if lit { most = most.max(d); } if t > 14.5 { after = after.max(d); }
        }
        if most < 0.02 { wrong.push(format!("{name} does nothing in {posture:?}: {most}")); } if name != "all" && after > 0.75 { wrong.push(format!("{name} does not wear off in {posture:?}: {after}")); }
    } }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
    let (mut a, mut b) = (CatRig::new(Default::default(), 7), CatRig::new(Default::default(), 7)); a.dog = all[10].1;
    for _ in 0..120 { a.update(&CatPose::default(), 1.0 / 60.0, &|_, _, _| 0.0); b.update(&CatPose::default(), 1.0 / 60.0, &|_, _, _| 0.0); } assert_eq!(a.p, b.p);
}
/// The skeleton is a dog's: same bones as the cat, other proportions, and the dogs differ among themselves.
#[test]
fn dogs_are_not_scaled_cats() {
    let (c, d) = (&catbody::plan::CAT.bones, &catbody::plan::DOG.bones); assert_eq!(c.len(), d.len()); assert!(c.iter().zip(d).all(|(a, b)| a.parent == b.parent || LIPS.contains(&bone(&a.name))));
    let len = |b: &[Bone], i: usize| b[i].head.distance(b[i].tail); let high = |b: &[Bone]| b[LIMB0[0]].head.y;
    let muzzle = |p: &catbody::plan::Plan| (p.bones[SKULL].tail.z - p.face.eye[0].z) / len(&p.bones, SKULL); let (mc, md) = (muzzle(&catbody::plan::CAT), muzzle(&catbody::plan::DOG)); assert!(md > 1.25 * mc, "muzzle {md} against {mc}"); assert!(high(d) > high(c));
    let tall = |s: DogShape| { let mut r = CatRig::new_dog(s, 1); r.update(&CatPose::default(), 0.1, &|_, _, _| 0.0); r.joint(LIMB0[0]).y }; let (t, m, g) = (tall(DogShape::terrier()), tall(DogShape::mongrel()), tall(DogShape::guard()));
    println!("top of the shoulder blade: terrier {t:.2} mongrel {m:.2} guard {g:.2} m"); assert!(t < 0.36 && (0.42..0.54).contains(&m) && g > 0.56);
}
#[test]
fn baked_file_loads() {
    let p = catbody::asset::Pack::from_bytes(&std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/dog.bin")).unwrap()).unwrap();
    for lod in 0..4 { let m = p.skin(lod).unwrap(); assert!(m.pos.len() > 150 && m.idx.len().is_multiple_of(3) && m.idx.iter().all(|&i| (i as usize) < m.pos.len()));
        assert!(m.weights.iter().all(|w| (w.iter().sum::<f32>() - 1.0).abs() < 0.02) && m.bones.iter().flatten().all(|&b| (b as usize) < BONE_COUNT)); }
    assert!(p.rigid("hard").unwrap().bone.iter().all(|&b| (b as usize) < BONE_COUNT));
}
/// `wag_side` above zero leans the wag to the dog's own right, which is -X.
#[test]
fn wag_leans_to_the_right() {
    let mean = |side: f32| { let mut r = CatRig::new_dog(DogShape::mongrel(), 7); r.dog = DogSigns { wag: 1.0, wag_side: side, ..Default::default() }; let mut sum = 0.0;
        for k in 0..600 { r.update(&CatPose::default(), 1.0 / 60.0, &|_, _, _| 0.0); if k >= 120 { sum += r.joint(TAIL.start + 12).x - r.joint(SACRUM).x; } } sum / 480.0 / r.scale };
    let (l, m, r) = (mean(-1.0), mean(0.0), mean(1.0)); println!("mean sideways place of the tail: {l:.4} {m:.4} {r:.4}"); assert!(r < m - 0.003 && l > m + 0.003);
}
