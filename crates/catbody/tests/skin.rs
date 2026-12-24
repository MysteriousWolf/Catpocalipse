//! The baked skin on the moving skeleton: no tooth shows in a relaxed mouth, the nape bends without tearing up, ears are thin.
//! `cargo test --release -p catbody --test skin table -- --nocapture`
use catbody::{CatRig, DogShape, Shape, anatomy::*, asset::{Pack, RigidMesh, SkinMesh}, demo};
use glam::{Vec3, vec3};

struct Animal { skin: SkinMesh, hard: RigidMesh, base: Vec<Vec3> }
/// Meshes with the shape of this rig, as the renderer prepares them.
fn animal(rig: &CatRig, lod: usize) -> Animal {
    let file = if rig.is_dog() { "dog.bin" } else { "cat.bin" };
    let p = Pack::from_bytes(&std::fs::read(format!("{}/{file}", std::env::var("ASSETS").unwrap_or(format!("{}/../../assets", env!("CARGO_MANIFEST_DIR"))))).unwrap()).unwrap();
    let (mut skin, mut hard) = (p.skin(lod).unwrap(), p.rigid("hard").unwrap()); let base = skin.pos.clone();
    for p in skin.pos.iter_mut().chain(&mut hard.pos) { *p = rig.morph(*p); }
    Animal { skin, hard, base }
}
fn posed(rig: &CatRig, a: &Animal) -> Vec<Vec3> {
    let (f, s) = (&rig.frame, &a.skin);
    (0..s.pos.len()).map(|i| {
        let mut p = s.pos[i]; for k in 0..2 { p += s.nrm[i] * f.muscles[s.muscles[i][k] as usize] * s.muscle_weights[i][k]; }
        (0..4).map(|k| f.joints[s.bones[i][k] as usize].transform_point3(p) * s.weights[i][k]).sum()
    }).collect()
}
fn hits(o: Vec3, d: Vec3, t: [Vec3; 3]) -> bool {
    let (a, b) = (t[1] - t[0], t[2] - t[0]); let p = d.cross(b); let det = a.dot(p); if det.abs() < 1e-14 { return false; }
    let s = o - t[0]; let u = s.dot(p) / det; let q = s.cross(a); let v = d.dot(q) / det; u >= 0.0 && v >= 0.0 && u + v <= 1.0 && b.dot(q) / det > 1e-6
}
/// Points of teeth that can be seen from in front, from the sides or from a little above or below, in per cent.
fn teeth_seen(rig: &CatRig, a: &Animal) -> f32 {
    let (f, s) = (&rig.frame, &a.skin); let v = posed(rig, a); let skull = &f.joints[SKULL];
    let near = skull.transform_point3(rig.plan.face.eye[0] * vec3(0.0, 1.0, 1.0)); let reach = 0.10 * rig.rest.warp[SKULL].x_axis.x;
    let tris: Vec<([Vec3; 3], f32)> = s.idx.chunks(3).map(|t| [0, 1, 2].map(|k| v[t[k] as usize])).filter(|t| t[0].distance(near) < reach).map(|t| (t, t[0].distance_squared(t[1]).max(t[0].distance_squared(t[2])))).collect();
    let mut dirs = vec![]; for yaw in [-90.0f32, -60.0, -30.0, 0.0, 30.0, 60.0, 90.0] { for up in [-20.0f32, 0.0, 25.0] { let (y, u) = (yaw.to_radians(), up.to_radians()); dirs.push(skull.transform_vector3(vec3(y.sin() * u.cos(), u.sin(), y.cos() * u.cos())).normalize()); } }
    let teeth: Vec<usize> = (0..a.hard.pos.len()).filter(|&i| a.hard.mat[i] == 0).collect();
    let seen = teeth.iter().filter(|&&i| { let p = f.joints[a.hard.bone[i] as usize].transform_point3(a.hard.pos[i]); dirs.iter().any(|d| !tris.iter().any(|(t, r)| (t[0] - p).cross(*d).length_squared() <= *r && hits(p, *d, *t))) }).count();
    100.0 * seen as f32 / teeth.len() as f32
}
/// Area of skin that faces into the body, in square millimetres, by the bone that holds most of it; the worst bones first.
fn inside_out(rig: &CatRig, a: &Animal) -> Vec<(f32, String)> {
    let (f, s) = (&rig.frame, &a.skin); let v = posed(rig, a); let mut by = vec![0.0f32; BONE_COUNT];
    let turned: Vec<Vec3> = (0..v.len()).map(|i| (0..4).map(|k| f.joints[s.bones[i][k] as usize].transform_vector3(s.nrm[i]) * s.weights[i][k]).sum::<Vec3>().normalize_or_zero()).collect();
    for t in s.idx.chunks(3) {
        let t = [0, 1, 2].map(|k| t[k] as usize); let n = (v[t[1]] - v[t[0]]).cross(v[t[2]] - v[t[0]]); let r = (a.base[t[1]] - a.base[t[0]]).cross(a.base[t[2]] - a.base[t[0]]);
        // Only triangles the baker laid properly can be turned over by a pose.
        if r.normalize_or_zero().dot(t.iter().map(|&i| s.nrm[i]).sum::<Vec3>().normalize_or_zero()) < 0.5 { continue; }
        if n.normalize_or_zero().dot(t.iter().map(|&i| turned[i]).sum::<Vec3>().normalize_or_zero()) < -0.2 { let k = (0..4).max_by(|&x, &y| s.weights[t[0]][x].total_cmp(&s.weights[t[0]][y])).unwrap(); by[s.bones[t[0]][k] as usize] += n.length() * 0.5e6; }
    }
    let mut o: Vec<(f32, String)> = by.into_iter().enumerate().filter(|x| x.1 > 0.5).map(|(i, x)| (x, rig.plan.bones[i].name.clone())).collect(); o.sort_by(|a, b| b.0.total_cmp(&a.0)); o
}
/// Skin of the neck drawn out to more than `by` times its baked length in some direction, square millimetres.
fn stretched(rig: &CatRig, a: &Animal, by: f32) -> f32 {
    let s = &a.skin; let v = posed(rig, a);
    s.idx.chunks(3).map(|t| { let t = [0, 1, 2].map(|k| t[k] as usize);
        let neck = t.iter().all(|&i| (0..4).map(|k| if (18..28).contains(&(s.bones[i][k] as usize)) { s.weights[i][k] } else { 0.0 }).sum::<f32>() > 0.5);
        if neck && (0..3).any(|k| { let (i, j) = (t[k], t[(k + 1) % 3]); v[i].distance(v[j]) > by * a.base[i].distance(a.base[j]).max(0.002) }) { (v[t[1]] - v[t[0]]).cross(v[t[2]] - v[t[0]]).length() * 0.5e6 } else { 0.0 } }).sum()
}
/// Every scene, sampled ten times: the largest inside-out area at any moment.
fn folds(dog: Option<DogShape>) -> Vec<(&'static str, f32, Vec<(f32, String)>, f32)> {
    let new = || match dog { Some(d) => CatRig::new_dog(d, 7), None => CatRig::new(Shape::default(), 7) };
    let one = |name: &'static str, warm: f32, dur: f32, ground: fn(f32, f32, f32) -> f32, play: &dyn Fn(&mut CatRig, f32) -> catbody::CatPose| {
        let mut rig = new(); rig.scale = 1.0; let a = animal(&rig, 0); let mut worst = (name, 0.0, vec![], 0.0f32); let every = (dur * 6.0).ceil().max(1.0) as usize;
        for k in 0..((warm + dur) * 60.0) as usize { let t = k as f32 / 60.0; let p = play(&mut rig, t); rig.update(&p, 1.0 / 60.0, &ground); if t >= warm.min(0.5) && k % every == 0 { let o = inside_out(&rig, &a); let sum: f32 = o.iter().map(|x| x.0).sum(); if sum > worst.1 { (worst.1, worst.2) = (sum, o); } worst.3 = worst.3.max(stretched(&rig, &a, 3.0)); } }
        worst
    };
    let only = std::env::var("SCENE").ok().filter(|s| !s.is_empty()); let want = |n: &str| only.as_ref().is_none_or(|o| o.split(',').any(|x| x == n));
    if dog.is_some() { demo::dogs::SCENES.iter().filter(|s| want(s.name)).map(|s| one(s.name, s.warm, s.dur, s.ground, &|r, t| { let (p, d) = (s.pose)(t); r.dog = d; p })).collect() }
    else { demo::SCENES.iter().filter(|s| want(s.name)).map(|s| one(s.name, s.warm, s.dur, s.ground, &|_, t| (s.pose)(t))).collect() }
}
fn relaxed() -> Vec<(String, CatRig)> {
    let mut v: Vec<(String, CatRig)> = vec![];
    for age in [0.0, 0.3, 0.6, 1.0] { for build in [-1.0, 0.0, 1.0] { v.push((format!("cat, age {age}, build {build}"), CatRig::new(Shape { age, build }, 7))); } }
    for (n, d) in [("terrier", DogShape::terrier()), ("mongrel", DogShape::mongrel()), ("guard", DogShape::guard()), ("fox", DogShape::fox())] { for age in [0.0, 0.5, 1.0] { v.push((format!("{n}, age {age}"), CatRig::new_dog(DogShape { age, ..d }, 7))); } }
    for s in 0..12 { v.push((format!("dog from seed {s}"), CatRig::new_dog(DogShape::from_seed(s), 7))); }
    for (_, r) in &mut v { for _ in 0..90 { r.update(&Default::default(), 1.0 / 60.0, &|_, _, _| 0.0); } }
    v
}
#[test]
fn table() {
    for (n, r) in relaxed() { println!("teeth {n}: {:.1} %", teeth_seen(&r, &animal(&r, 0))); }
    let (cat, dog) = std::thread::scope(|s| { let a = s.spawn(|| folds(None)); let b = folds(Some(DogShape::mongrel())); (a.join().unwrap(), b) });
    for (who, list) in [("cat", cat), ("dog", dog)] { for (n, sum, by, neck) in list { println!("{who} {n:10} inside out {sum:6.0} mm2, neck stretched {neck:5.0}  {}", by.iter().take(6).map(|(a, b)| format!("{b} {a:.0}")).collect::<Vec<_>>().join(", ")); } }
}
fn after(rig: &mut CatRig, pose: catbody::CatPose, signs: catbody::DogSigns) -> f32 { rig.dog = signs; let mut most = 0.0f32; let a = animal(rig, 0); for k in 0..90 { rig.update(&pose, 1.0 / 60.0, &|_, _, _| 0.0); if k % 15 == 14 { most = most.max(teeth_seen(rig, &a)); } } most }
/// No tooth pokes out of a relaxed mouth, whatever the age, build or breed; a snarl or an open mouth bares them.
#[test]
fn teeth_show_only_when_meant() {
    let mut wrong = vec![];
    for (n, r) in relaxed() { let a = animal(&r, 0); let s = teeth_seen(&r, &a); if s > 0.0 { wrong.push(format!("{n}: {s:.1} % of the teeth show in a relaxed mouth")); } }
    for (n, d) in [("terrier", DogShape::terrier()), ("mongrel", DogShape::mongrel()), ("guard", DogShape::guard()), ("fox", DogShape::fox()), ("puppy", DogShape { age: 0.5, ..DogShape::mongrel() })] {
        let s = after(&mut CatRig::new_dog(d, 7), Default::default(), catbody::DogSigns { growl: 1.0, ..Default::default() }); println!("{n} growling: {s:.0} %"); if s < 25.0 { wrong.push(format!("{n} growls with only {s:.0} % of the teeth bare")); }
    }
    for age in [0.0, 1.0] { let s = after(&mut CatRig::new(Shape { age, build: 0.0 }, 7), catbody::CatPose { act: catbody::Act::Hiss, act_t: 0.5, ..Default::default() }, Default::default()); println!("cat of age {age} hissing: {s:.0} %"); if s < 15.0 { wrong.push(format!("a cat of age {age} hisses with only {s:.0} % of the teeth bare")); } }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// With the head down the skin of the nape is drawn out evenly; it used to be pulled up into a jagged crest by one joint.
#[test]
fn nape_bends_smoothly() {
    let only = |list: Vec<(&'static str, f32, Vec<(f32, String)>, f32)>, names: &[&str]| -> Vec<(&'static str, f32)> { list.into_iter().filter(|x| names.contains(&x.0)).map(|x| (x.0, x.3)).collect() };
    let (cat, dog) = std::thread::scope(|s| { let a = s.spawn(|| folds(None)); let b = folds(Some(DogShape::mongrel())); (a.join().unwrap(), b) });
    let mut wrong = vec![];
    for (who, list, most) in [("cat", only(cat, &["lick", "eat", "groom", "hunt", "sleep"]), 4000.0), ("dog", only(dog, &["sniff", "sniffstill", "eat", "sleep"]), 500.0)] {
        for (n, mm2) in list { println!("{who} {n}: {mm2:.0} mm2 of the nape drawn out to three times its length"); if mm2 > most { wrong.push(format!("{who} {n}: {mm2:.0} mm2, at most {most:.0}")); } }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}
/// The hollow of a cat's ear has about two millimetres of skin and cartilage behind it.
#[test]
fn ears_are_thin() {
    let rig = CatRig::new(Shape::default(), 7); let a = animal(&rig, 0); let (s, v) = (&a.skin, &a.base);
    let ear = |i: usize| (0..4).map(|k| if rig.plan.bones[s.bones[i][k] as usize].name.contains("ear") { s.weights[i][k] } else { 0.0 }).sum::<f32>() > 0.6;
    let tris: Vec<[Vec3; 3]> = s.idx.chunks(3).filter(|t| t.iter().any(|&i| ear(i as usize))).map(|t| [0, 1, 2].map(|k| v[t[k] as usize])).collect();
    let mut wall: Vec<f32> = (0..v.len()).filter(|&i| ear(i) && s.nrm[i].z > 0.5).map(|i| { let d = -s.nrm[i]; let o = v[i] + d * 1e-5;
        tris.iter().filter(|t| hits(o, d, **t)).map(|t| { let n = (t[1] - t[0]).cross(t[2] - t[0]); (t[0] - o).dot(n) / d.dot(n) }).filter(|x| *x > 1e-5).fold(1.0f32, f32::min) * 1000.0 }).collect();
    wall.sort_by(f32::total_cmp); let mid = wall[wall.len() / 2]; println!("ear wall {mid:.1} mm");
    assert!((1.4..3.2).contains(&mid), "the ear wall is {mid:.1} mm thick");
}
