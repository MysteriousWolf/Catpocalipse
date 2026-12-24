//! The held poses: weight on the surface, joints within their range, skin in one piece, for cats, dogs and foxes.
//! `cargo test --release -p catbody --test glamour table -- --nocapture`, `WHO=fox POSE=lounge` picks some.
use catbody::{CatPose, CatRig, DogShape, Shape, Signs, anatomy::*, asset::{Pack, SkinMesh}, glamour::*};
use glam::{Quat, Vec3, vec3};

type Ground = fn(f32, f32, f32) -> f32;
fn flat(_: f32, _: f32, _: f32) -> f32 { 0.0 }
/// A bonnet or the back of a sofa: falls away to both ends.
fn arched(x: f32, z: f32, _: f32) -> f32 { -0.35 * (x * x + z * z) }
fn hollow(x: f32, z: f32, _: f32) -> f32 { 0.35 * (x * x + z * z) }

fn new(name: &str) -> CatRig {
    let cat = |age, build| CatRig::new(Shape { age, build }, 7);
    let mut r = match name { "cat" => cat(1.0, 0.0), "kitten" => cat(0.0, 0.0), "fatcat" => cat(1.0, 1.0), "leancat" => cat(1.0, -1.0), "mongrel" => CatRig::new_dog(DogShape::mongrel(), 7), "terrier" => CatRig::new_dog(DogShape::terrier(), 7), "guard" => CatRig::new_dog(DogShape::guard(), 7), "fox" => CatRig::new_dog(DogShape::fox(), 7), n => panic!("who is {n}?") };
    r.scale = 1.0; r
}
fn who() -> Vec<&'static str> { let w = std::env::var("WHO").ok(); ["cat", "kitten", "fatcat", "leancat", "mongrel", "terrier", "guard", "fox"].into_iter().filter(|x| w.as_ref().is_none_or(|w| w.split(',').any(|w| w == *x))).collect() }
fn poses() -> Vec<GlamPose> { let w = std::env::var("POSE").ok(); GlamPose::ALL.into_iter().filter(|p| w.as_ref().is_none_or(|w| w.split(',').any(|w| w == p.name()))).collect() }
fn ask(pose: GlamPose, mirror: bool) -> CatPose {
    // `PLAIN=sit` or `loaf` measures the usual posture instead, to compare the skin with.
    if let Ok(p) = std::env::var("PLAIN") { return CatPose { posture: if p == "sit" { catbody::Posture::Sit } else { catbody::Posture::Loaf }, ..Default::default() }; }
    CatPose { look: Some(vec3(if mirror { -0.9 } else { 0.9 }, 0.45, 1.6)), signs: Signs { glam: Some(Glam { pose, mirror, mood: Mood::SMOULDER, ..Default::default() }), ..Default::default() }, ..Default::default() } }

struct Skin { s: SkinMesh, base: Vec<Vec3> }
fn skin(rig: &CatRig) -> Skin {
    let file = if rig.is_dog() { "dog.bin" } else { "cat.bin" };
    let p = Pack::from_bytes(&std::fs::read(format!("{}/{file}", std::env::var("ASSETS").unwrap_or(format!("{}/../../assets", env!("CARGO_MANIFEST_DIR"))))).unwrap()).unwrap();
    let mut s = p.skin(1).unwrap(); let base = s.pos.clone(); for p in &mut s.pos { *p = rig.morph(*p); } Skin { s, base }
}
fn posed(rig: &CatRig, a: &Skin) -> Vec<Vec3> {
    let (f, s) = (&rig.frame, &a.s);
    (0..s.pos.len()).map(|i| { let mut p = s.pos[i]; for k in 0..2 { p += s.nrm[i] * f.muscles[s.muscles[i][k] as usize] * s.muscle_weights[i][k]; } (0..4).map(|k| f.joints[s.bones[i][k] as usize].transform_point3(p) * s.weights[i][k]).sum() }).map(|p| rig.frame.root.transform_point3(p)).collect()
}
#[derive(Default, Clone, Debug)]
struct Found {
    /// Deepest skin in the surface, mm, and its bone; lowest skin over the surface.
    sunk: f32, sunk_at: String, gap: f32,
    /// Paws that should stand and do not: greatest distance of the pads from the surface, mm.
    float: f32,
    /// Skin drawn out to more than three times its length, mm2, and its worst bone; skin turned inside out, mm2.
    long: f32, long_at: String, inside: f32,
    ang: [[f32; 2]; 6], elbows: f32, knees: f32, neck: f32, back: f32, twist: f32, cross: f32, bone: f32,
}
fn distance(a: (Vec3, Vec3), b: (Vec3, Vec3)) -> f32 { let mut m = f32::MAX; for i in 0..=12 { for j in 0..=12 { m = m.min(a.0.lerp(a.1, i as f32 / 12.0).distance(b.0.lerp(b.1, j as f32 / 12.0))); } } m }
fn measure(rig: &CatRig, a: &Skin, ground: &dyn Fn(f32, f32, f32) -> f32, o: &mut Found) {
    let v = posed(rig, a); let s = &a.s; let mut low = f32::MAX;
    let main = |i: usize| (0..4).max_by(|&x, &y| s.weights[i][x].total_cmp(&s.weights[i][y])).map(|k| rig.plan.bones[s.bones[i][k] as usize].name.clone()).unwrap();
    for (i, p) in v.iter().enumerate() { let d = (p.y - ground(p.x, p.z, p.y)) * 1000.0; low = low.min(d); if -d > o.sunk { o.sunk = -d; o.sunk_at = main(i); } }
    o.gap = o.gap.max(low);
    let (mut long, mut by, mut inside) = (0.0, std::collections::HashMap::<String, f32>::new(), 0.0);
    let turned: Vec<Vec3> = (0..v.len()).map(|i| (0..4).map(|k| rig.frame.joints[s.bones[i][k] as usize].transform_vector3(s.nrm[i]) * s.weights[i][k]).sum::<Vec3>()).map(|n| rig.frame.root.transform_vector3(n).normalize_or_zero()).collect();
    for t in s.idx.chunks(3) {
        let t = [0, 1, 2].map(|k| t[k] as usize); let n = (v[t[1]] - v[t[0]]).cross(v[t[2]] - v[t[0]]); let mm2 = n.length() * 0.5e6;
        if (0..3).any(|k| { let (i, j) = (t[k], t[(k + 1) % 3]); v[i].distance(v[j]) > 3.0 * a.base[i].distance(a.base[j]).max(0.003) }) { long += mm2; *by.entry(main(t[0])).or_default() += mm2; }
        let r = (a.base[t[1]] - a.base[t[0]]).cross(a.base[t[2]] - a.base[t[0]]); if r.normalize_or_zero().dot(t.iter().map(|&i| s.nrm[i]).sum::<Vec3>().normalize_or_zero()) < 0.5 { continue; }
        if n.normalize_or_zero().dot(t.iter().map(|&i| turned[i]).sum::<Vec3>().normalize_or_zero()) < -0.2 { inside += mm2; }
    }
    if long > o.long { o.long = long; o.long_at = by.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).map(|x| format!("{} {:.0}", x.0, x.1)).unwrap(); } o.inside = o.inside.max(inside);
    for i in 0..4 { let x = rig.angles(i); for j in 0..3 { let r = &mut o.ang[j + if i < 2 { 0 } else { 3 }]; if r[1] == 0.0 { *r = [1e3, -1e3]; } r[0] = r[0].min(x[j]); r[1] = r[1].max(x[j]); } }
    // Which way elbows and knees point: their bend lies in front of or behind the straight line, in the plane of the limb.
    for (k, b) in LIMB0.into_iter().enumerate() { let bend = |u: usize, l: usize, e: usize| { let (h, m, f) = (rig.p[b + u], rig.p[b + l], rig.p[b + e]); (m - (h + f) * 0.5).normalize_or_zero() };
        let chest = rig.q[CHEST]; let hips = rig.q[SACRUM]; let _ = k; o.elbows = o.elbows.max((chest.inverse() * bend(1, 2, 3)).z); o.knees = o.knees.max(-(hips.inverse() * bend(5, 6, 7)).z); }
    let turn = |a: usize, b: usize| (rig.q[a].inverse() * rig.q[b]).angle_between(Quat::IDENTITY).to_degrees();
    o.neck = o.neck.max(turn(NECK.start - 1, SKULL)); o.back = o.back.max(turn(SACRUM, NECK.start - 1));
    for b in LUMBAR.start..NECK.end { o.twist = o.twist.max(turn(b - 1, b)); }
    // Forearms and forepaws do not run through each other.
    let seg = |i: usize| [(rig.p[LIMB0[i] + 2], rig.p[LIMB0[i] + 3], 0.0055), (rig.p[LIMB0[i] + 3], rig.p[LIMB0[i] + 4], 0.007)]; for (a, b, r) in seg(0) { for (c, d, q) in seg(1) { let w = rig.rest.warp[LIMB0[0] + 2].x_axis.x; o.cross = o.cross.max(((r + q) * w - distance((a, b), (c, d))) * 1000.0); } }
    for b in 1..HARD_BONES { let n = &rig.plan.bones[b].name; if n.starts_with("scapula") { continue; } o.bone = o.bone.max((rig.p[b].distance(rig.p[rig.plan.bones[b].parent.unwrap()]) - rig.rest.off[b].length()).abs() * 1000.0); }
}
/// Paws that carry weight or lie on the surface in each pose.
fn standing(p: GlamPose) -> &'static [usize] { match p { GlamPose::Hero | GlamPose::CaughtWashing => &[1, 2, 3], GlamPose::Boss => &[1, 2, 3], GlamPose::LeanWall => &[0, 2, 3], GlamPose::Sphinx => &[1, 2, 3], _ => &[0, 1, 2, 3] } }
fn hold(name: &str, pose: GlamPose, mirror: bool, ground: Ground) -> Found {
    let mut rig = new(name); let a = skin(&rig); let mut o = Found { gap: -1e3, ..Default::default() }; let p = ask(pose, mirror);
    let edge = if pose == GlamPose::Boss { rig.update(&Default::default(), 1e-4, &ground); let e = seat(&rig, mirror); rig = new(name); e } else { 9.0 };
    let ground = &|x: f32, z: f32, y: f32| if z > edge { -0.4 } else { ground(x, z, y) };
    for k in 0..=540 { rig.update(&p, 1.0 / 60.0, ground); if k % 60 == 59 { measure(&rig, &a, ground, &mut o); for &i in standing(pose) { let i = if mirror { i ^ 1 } else { i }; let j = rig.paw(i).0; let d = (j.y - ground(j.x, j.z, j.y) - 0.010).abs() * 1000.0; o.float = o.float.max(d); } } } o
}
fn line(n: &str, p: GlamPose, m: &Found) -> String {
    let r = |a: [f32; 2]| format!("{:.0}..{:.0}", a[0], a[1]);
    format!("{n:8} {:10} sunk {:4.1} {:9} gap {:4.1} float {:4.1} long {:5.0} ({:16}) inside {:4.0} shoulder {:9} elbow {:9} wrist {:9} hip {:9} knee {:9} ankle {:9} elbowfwd {:4.1} kneeback {:4.1} neck {:3.0} back {:3.0} each {:2.0} cross {:4.1} bone {:.2}", p.name(), m.sunk, m.sunk_at, m.gap, m.float, m.long, m.long_at, m.inside, r(m.ang[0]), r(m.ang[1]), r(m.ang[2]), r(m.ang[3]), r(m.ang[4]), r(m.ang[5]), m.elbows, m.knees, m.neck, m.back, m.twist, m.cross, m.bone)
}
/// The seat ends where `spot` says: the right paw rests on it, the left one hangs over its edge.
fn seat(rig: &CatRig, mirror: bool) -> f32 { rig.spot(GlamPose::Boss, mirror).edge.unwrap().z }
#[test]
fn table() { for n in who() { let mut r = new(n); r.update(&Default::default(), 0.016, &flat); println!("{n} seat ends at {:.3}", seat(&r, false)); for p in poses() { println!("{}", line(n, p, &hold(n, p, false, flat))); } } }
/// What is wrong with a pose, in words.
fn faults(n: &str, p: GlamPose, m: &Found) -> Vec<String> {
    let mut o = vec![]; let mut say = |bad: bool, t: String| if bad { o.push(format!("{n} {}: {t}", p.name())) };
    if p != GlamPose::Boss { say(m.sunk > 15.0, format!("{:.1} mm of {} in the surface", m.sunk, m.sunk_at)); say(m.gap > 2.0, format!("hovers {:.1} mm", m.gap)); }
    say(m.float > 7.0, format!("a paw stands {:.1} mm off the surface", m.float));
    // These limits are estimates, not measurements; see docs/ANATOMY.md.
    for (k, (j, lo, hi)) in [("shoulder", 28.0, 165.0), ("elbow", 22.0, 168.0), ("wrist", 25.0, 180.0), ("hip", 28.0, 165.0), ("knee", 20.0, 165.0), ("ankle", 28.0, 170.0)].into_iter().enumerate() { say(m.ang[k][0] < lo || m.ang[k][1] > hi, format!("{j} at {:.0}..{:.0} degrees", m.ang[k][0], m.ang[k][1])); }
    say(m.elbows > 0.05, "an elbow bends forwards".into()); say(m.knees > 0.05, "a knee bends backwards".into());
    say(m.neck > 115.0, format!("head turned {:.0} degrees from the chest", m.neck)); say(m.back > 75.0, format!("back bent {:.0} degrees", m.back)); say(m.twist > 16.0, format!("{:.0} degrees between two vertebrae", m.twist));
    say(m.cross > 2.0, format!("forelegs {:.1} mm inside each other", m.cross)); say(m.bone > 0.05, format!("a bone is {:.2} mm off its joint", m.bone));
    say(m.long > 12000.0, format!("{:.0} mm2 of skin drawn out, {}", m.long, m.long_at)); say(m.inside > 15000.0, format!("{:.0} mm2 of skin inside out", m.inside)); o
}
/// Every pose of every animal, on either side, on a flat, an arched and a hollow surface.
#[test]
fn poses_are_sound() {
    let jobs: Vec<_> = who().into_iter().flat_map(|n| poses().into_iter().flat_map(move |p| [(n, p, false, flat as Ground, "flat"), (n, p, true, flat, "mirrored"), (n, p, false, arched, "arched"), (n, p, true, hollow, "hollow")])).collect();
    let next = std::sync::atomic::AtomicUsize::new(0); let wrong = std::sync::Mutex::new(vec![]);
    std::thread::scope(|s| for _ in 0..3 { s.spawn(|| while let Some((n, p, m, g, on)) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) { let f = faults(n, *p, &hold(n, *p, *m, *g)); wrong.lock().unwrap().extend(f.into_iter().map(|x| format!("{on} {x}"))); }); });
    let w = wrong.into_inner().unwrap(); assert!(w.is_empty(), "\n{}", w.join("\n"));
}
/// Going from any pose to any other, and back to ordinary life, nothing jumps, breaks or dives through the surface.
#[test]
fn poses_blend() {
    let mut wrong = vec![];
    for n in ["cat", "kitten", "fox", "guard"].into_iter().filter(|n| who().contains(n)) { for (i, a) in GlamPose::ALL.into_iter().enumerate() { for b in GlamPose::ALL.into_iter().skip(i) {
        // Rolling over in one go is not a pose change to watch; the docs say to cut there.
        if a == b && matches!(a, GlamPose::Lounge | GlamPose::Boss) { continue; }
        let mut rig = new(n); let mut old: Option<(Vec<Vec3>, Vec<Quat>)> = None; let (mut fast, mut turn, mut deep, mut at) = (0.0f32, 0.0f32, 0.0f32, String::new());
        for k in 0..330 {
            // One pose, another (mirrored if it is the same), then back on its feet.
            let p = if k < 90 { ask(a, false) } else if k < 200 { ask(b, a == b) } else { CatPose::default() }; rig.update(&p, 1.0 / 60.0, &flat);
            assert!(rig.p.iter().all(|p| p.is_finite()) && rig.q.iter().all(|q| q.is_finite()), "{n} {} to {}: not a number", a.name(), b.name());
            if let Some((p, q)) = &old && k > 2 { for j in 0..HARD_BONES { let v = p[j].distance(rig.p[j]) * 60.0; let w = q[j].angle_between(rig.q[j]) * 60.0; if v > fast { fast = v; at = format!("{} at {:.2} s", rig.plan.bones[j].name, k as f32 / 60.0); } if !TAIL.contains(&j) && !EARS.contains(&j) { turn = turn.max(w); } } }
            for i in 0..4 { let hang = i == 0 && (a == GlamPose::Boss || b == GlamPose::Boss) || i == 1 && a == b && a == GlamPose::Boss; if !hang { deep = deep.max((0.010 - rig.paw(i).0.y) * 1000.0); } }
            old = Some((rig.p.clone(), rig.q.clone()));
        }
        if fast > 2.2 || turn > 30.0 || deep > 15.0 { wrong.push(format!("{n} {} to {}: {fast:.1} body metres a second ({at}), {turn:.0} rad/s, paw {deep:.0} mm deep", a.name(), b.name())); }
        if !(rig.frame.lids[0] > 0.2 || rig.is_dog()) { wrong.push(format!("{n} keeps its eyes shut afterwards")); }
    } } }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}
/// The eyes hold the point they are given, half shut for a smoulder, one eye less than the other when smug; a frozen pose is frozen.
#[test]
fn faces() {
    let run = |n: &str, mood: Mood, still: f32, at: Vec3| { let mut r = new(n); let mut p = ask(GlamPose::Sphinx, false); p.look = Some(at); let g = p.signs.glam.as_mut().unwrap(); g.mood = mood; g.still = still; for _ in 0..150 { r.update(&p, 1.0 / 60.0, &flat); } let (a, q) = (r.frame.lids, r.q.clone()); for _ in 0..30 { r.update(&p, 1.0 / 60.0, &flat); } (a, r.frame.gaze, r.q[SKULL] * Vec3::Z, (0..NECK.end).map(|b| q[b].angle_between(r.q[b])).fold(0.0f32, f32::max)) };
    let c = vec3(0.3, 0.4, 1.6);
    for n in ["cat", "fox"] {
        let (calm, ..) = run(n, Mood::default(), 0.0, c); let (smoulder, ..) = run(n, Mood::SMOULDER, 0.0, c); let (smug, ..) = run(n, Mood::SMUG, 0.0, c);
        let k = smoulder[0] / calm[0]; assert!((0.35..0.65).contains(&k), "{n}: smouldering lids at {k:.2} of calm ones"); assert!((smug[0] - smug[1]).abs() > 0.2 * calm[0], "{n}: a smug face is lopsided, not {smug:?}");
        for x in [-0.9f32, 0.0, 0.9] { let to = vec3(x, 0.4, 1.6); let (_, gaze, face, _) = run(n, Mood::DEADPAN, 0.0, to); let off = (face.x.atan2(face.z) - x.atan2(1.55)).to_degrees(); println!("{n} looks at {x}: head {off:.0} degrees off, eyes {gaze:?}"); assert!(off.abs() < 14.0, "{n}: head {off:.0} degrees off the camera"); }
        let (.., moved) = run(n, Mood::DEADPAN, 1.0, c); assert!(moved < 2e-3, "{n}: a frozen pose moves by {moved}");
    }
}
/// A paw on a football or a kerb reaches the very spot, for every animal and whatever its size.
#[test]
fn paw_on_a_prop() {
    let mut wrong = vec![];
    for n in ["cat", "fatcat", "mongrel", "terrier", "guard", "fox"] { for (what, at) in [("football", vec3(0.05, 0.21, 0.20)), ("kerb", vec3(0.04, 0.10, 0.19))] {
        let mut r = new(n); r.scale = match n { "mongrel" => DogShape::mongrel().size(), "terrier" => DogShape::terrier().size(), "guard" => DogShape::guard().size(), "fox" => DogShape::fox().size(), _ => 1.0 };
        let at = at * vec3(1.0, 1.0, r.scale); let mut p = ask(GlamPose::Hero, false); p.signs.glam.as_mut().unwrap().prop = Some(at); for _ in 0..200 { r.update(&p, 1.0 / 60.0, &flat); }
        let off = (r.paw(0).0 - Vec3::Y * 0.010 * r.scale).distance(at) * 1000.0; println!("{n} on a {what}: {off:.0} mm off, elbow {:.0}", r.angles(0)[1]); if off > 12.0 { wrong.push(format!("{n}: paw {off:.0} mm off the {what}")); }
    } }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}
/// Over the shoulder means behind: the head gets round to a camera abeam and behind, on either side, without wringing the neck.
#[test]
fn looks_over_the_shoulder() {
    for n in ["cat", "fox", "guard"] { for mirror in [false, true] { for at in [vec3(1.2, 0.35, -0.1), vec3(1.0, 0.35, -0.6)] {
        let at = if mirror { at * vec3(-1.0, 1.0, 1.0) } else { at }; let mut r = new(n); let mut p = ask(GlamPose::LookBack, mirror); p.look = Some(at); for _ in 0..240 { r.update(&p, 1.0 / 60.0, &flat); }
        let to = (at - r.joint(SKULL)).normalize(); let face = r.q[SKULL] * Vec3::Z; let off = (face.x.atan2(face.z) - to.x.atan2(to.z)).to_degrees(); let neck = (r.q[NECK.start - 1].inverse() * r.q[SKULL]).angle_between(Quat::IDENTITY).to_degrees();
        println!("{n} {at}: {off:.0} degrees off, neck {neck:.0}"); assert!(off.abs() < 20.0 && neck < 115.0, "{n}: {off:.0} degrees off a camera at {at}, neck {neck:.0}");
    } } }
}
