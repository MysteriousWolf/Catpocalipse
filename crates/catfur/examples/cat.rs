//! One cat in simple light.
//!
//! Flags, besides those of `harness` (`--shot`, `--size`, `--t`, `--strip`, `--dt`):
//! `--cam x,y,z --at x,y,z --fov 30`  camera; or `--close face|eye|flank|back|ear|paw|tail|nose`
//! `--coat tabby|blotched|ginger|black|tuxedo|white|grey|tortie|calico|point|long|<seed>`
//! `--dog terrier|mongrel|guard|<seed>`  a dog, with `--coat terrier|mongrel|guard|tan|black|patches|shepherd`
//! `--whiskers <radians>`  swings them, forward positive   `--crowd 12 --mix`  cats, kittens and dogs at growing distances
//! `--pose <name>`  a scene of `catbody::demo`: stand walk trot gallop sit loaf sleep hiss swipe ...
//! `--shake` `--hackles 0..1 --blink 0..1 --pupil 0..1 --claws 0..1`
//! `--age 0..1` 0 a kitten, `--build -1..1` lean to heavy
//! `--wind x,y,z --gust 0..1`  `--wet 0..1`  `--fluff 0..1`  `--girth m`  `--groom lion|short|bald`
//! `--press`  a solid bar against the flank, `--nobar` hides it, `--grass` soft stalks, `--scar`
//! `--hide skin,shell,strand,whisker,hard,eye,lid`  leaves parts out
//! `--quality 0..2`  `--night`  `--back` (light from behind)  `--crowd n`  `--msaa off`
use bevy::{camera::Exposure, core_pipeline::tonemapping::Tonemapping, light::CascadeShadowConfigBuilder, math::{Affine3A, Vec3A}, prelude::*};
use catbody::{CatRig, demo::{self, dogs}, DogSigns, CatPose};
use catfur::*;
use harness::{Args, View};

fn main() {
    let mut app = harness::app("catfur");
    let a = app.world().resource::<Args>().clone();
    app.insert_resource(ClearColor(if a.has("night") { Color::srgb(0.01, 0.013, 0.02) } else { Color::srgb(0.46, 0.5, 0.53) }));
    app.insert_resource(FurSettings { quality: a.num("quality", 2.0) as usize, wind: a.vec3("wind", Vec3::new(0.5, 0.0, 0.2)), gust: a.num("gust", 0.5), night: a.has("night") as u32 as f32 });
    app.add_plugins(CatFurPlugin).add_systems(Startup, setup).add_systems(Update, (pose, hide)).run();
}

fn setup(mut c: Commands, a: Res<Args>, view: Res<View>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let night = a.has("night");
    let (cam, at, fov) = match a.get("close") {
        Some("face") => (Vec3::new(0.12, 0.31, 0.6), Vec3::new(0.0, 0.283, 0.23), 22.0),
        Some("eye") => (Vec3::new(0.07, 0.3, 0.42), Vec3::new(0.018, 0.281, 0.235), 14.0),
        Some("nose") => (Vec3::new(0.06, 0.27, 0.45), Vec3::new(0.0, 0.268, 0.26), 12.0),
        Some("ear") => (Vec3::new(0.12, 0.36, 0.5), Vec3::new(0.03, 0.33, 0.2), 14.0),
        Some("flank") => (Vec3::new(0.5, 0.3, 0.05), Vec3::new(0.0, 0.2, 0.0), 20.0),
        Some("back") => (Vec3::new(0.25, 0.5, -0.25), Vec3::new(0.0, 0.24, 0.0), 20.0),
        Some("paw") => (Vec3::new(0.2, 0.08, 0.35), Vec3::new(0.034, 0.025, 0.1), 16.0),
        Some("tail") => (Vec3::new(0.45, 0.3, -0.45), Vec3::new(0.0, 0.2, -0.28), 24.0),
        _ => (Vec3::new(0.85, 0.34, 0.65), Vec3::new(0.0, 0.17, -0.02), 30.0),
    };
    let (cam, at) = (a.vec3("cam", cam), a.vec3("at", at));
    let sky = if night { EnvironmentMapLight::hemispherical_gradient(&mut images, Color::linear_rgb(0.012, 0.018, 0.035), Color::linear_rgb(0.01, 0.012, 0.02), Color::linear_rgb(0.004, 0.004, 0.005)).with_intensity(1500.0) }
        else { EnvironmentMapLight::hemispherical_gradient(&mut images, Color::linear_rgb(0.5, 0.68, 1.0), Color::linear_rgb(0.62, 0.66, 0.68), Color::linear_rgb(0.17, 0.15, 0.12)).with_intensity(5500.0) };
    let mut e = c.spawn((Camera3d::default(), view.target(), Projection::Perspective(PerspectiveProjection { fov: a.num("fov", fov).to_radians(), near: 0.02, ..default() }), Transform::from_translation(cam).looking_at(at, Vec3::Y), Eye(cam, at), Exposure { ev100: if night { 8.0 } else { 13.1 } }, sky, Tonemapping::AgX));
    if a.get("msaa") == Some("off") { e.insert(Msaa::Off); }
    let sun = if a.has("back") { Vec3::new(-0.7, 0.7, -0.8) } else { Vec3::new(0.7, 1.1, 0.75) };
    c.spawn((DirectionalLight { illuminance: if night { 60.0 } else { 26_000.0 }, color: if night { Color::srgb(0.6, 0.7, 1.0) } else { Color::srgb(1.0, 0.95, 0.87) }, shadow_maps_enabled: true, ..default() },
        CascadeShadowConfigBuilder { num_cascades: 2, first_cascade_far_bound: 1.2, maximum_distance: 8.0, ..default() }.build(), Transform::from_translation(sun).looking_at(Vec3::ZERO, Vec3::Y)));
    if night { c.spawn((PointLight { intensity: 9000.0, range: 6.0, color: Color::srgb(1.0, 0.72, 0.45), shadow_maps_enabled: true, ..default() }, Transform::from_xyz(-0.9, 1.0, 0.9))); }
    c.spawn((Mesh3d(meshes.add(Plane3d::default().mesh().size(60.0, 60.0))), MeshMaterial3d(mats.add(StandardMaterial { base_color: Color::srgb(0.36, 0.34, 0.31), perceptual_roughness: 0.95, ..default() }))));
    if a.has("press") && !a.has("nobar") { c.spawn((Mesh3d(meshes.add(Capsule3d::new(0.012, 0.3))), MeshMaterial3d(mats.add(Color::srgb(0.4, 0.25, 0.15))), Transform::from_translation(BAR).with_rotation(Quat::from_rotation_x(0.5)))); }
    if a.has("grass") {
        let blade = meshes.add(Cone::new(1.0, 1.0).mesh().resolution(5)); let mut r = catfur::coat::Rng(5);
        let green: Vec<_> = [(0.2, 0.27, 0.09), (0.27, 0.31, 0.12), (0.36, 0.33, 0.17)].map(|(x, y, z)| mats.add(StandardMaterial { base_color: Color::srgb(x, y, z), perceptual_roughness: 0.8, ..default() })).into();
        let mut put = |p: Vec3, q: Vec3, w: f32, k: usize| { c.spawn((Mesh3d(blade.clone()), MeshMaterial3d(green[k % 3].clone()), Transform::from_translation((p + q) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, (q - p).normalize())).with_scale(Vec3::new(w, (q - p).length(), w * 0.4)))); };
        for (k, (p, q)) in STEMS.iter().enumerate() { put(*p, *q, 0.0032, k); }
        for k in 0..900 {
            let p = Vec3::new(r.f() * 1.6 - 0.8, 0.0, r.f() * 1.8 - 0.9); let h = 0.06 + 0.2 * r.f() * r.f();
            let q = p + Vec3::new((r.f() - 0.5) * 0.12, h, (r.f() - 0.5) * 0.12);
            if p.x.abs().min(q.x.abs()) < 0.1 && p.z.abs() < 0.42 || (p.x > 0.1 && p.z.abs() < 0.3 && h > 0.1) { continue; }
            put(p, q, 0.0022, k);
        }
    }
    let coat = a.get("coat").and_then(Coat::named).unwrap_or_else(Coat::brown_tabby);
    let n = a.num("crowd", 1.0) as u32;
    let shape = Shape { age: a.num("age", 1.0), build: a.num("build", 0.0) };
    let dog = a.get("dog").map(|n| match n { "terrier" => DogShape::terrier(), "guard" => DogShape::guard(), "mongrel" => DogShape::mongrel(), "fox" => DogShape::fox(), n => DogShape::from_seed(n.parse().unwrap_or(0)) });
    let coat = match a.get("dog") { Some(d) => Coat::dog(a.get("coat").unwrap_or(d)).unwrap_or_else(|| Coat::dog_from_seed(0)), None => coat };
    let sc = scene(a.get("pose").unwrap_or("stand"), dog.is_some()).expect("no such scene in catbody::demo");
    for i in 0..n {
        // A mixed street: every third one a dog, every fourth a kitten, farther and farther away.
        let mix = a.has("mix"); let (mut shape, mut dog) = (shape, dog);
        if mix && i > 0 { dog = (i % 3 == 1).then(|| DogShape::from_seed(i)); if dog.is_none() && i % 4 == 0 { shape.age = 0.0; } }
        let sc = if mix && i > 0 { scene(["stand", "sit", "walk"][i as usize % 3], dog.is_some()).expect("these scenes exist") } else { sc };
        let (rig, body) = match dog { Some(mut d) => { d.age = shape.age; let mut r = CatRig::new_dog(d, i + 1); r.scale = d.size(); (r, Body::Dog(d)) } None => { let mut r = CatRig::new(shape, i + 1); r.scale = shape.size(); (r, Body::Cat(shape)) } };
        let far = i as f32; let mut slot = Slot { at: if mix { Vec3::new(-0.75 * far.powf(1.25) * 0.55 + if i % 2 == 0 { 0.0 } else { 0.75 + 0.1 * far }, 0.0, -0.5 * far.powf(1.35)) } else { Vec3::new((i % 6) as f32 * 0.5 * if i % 2 == 0 { 1.0 } else { -1.0 }, 0.0, -(i as f32) * 0.35) }, rig, scene: sc, t: 0.0 };
        let k = (sc.warm * 60.0) as u32 + i * 7; for _ in 0..k { step(&mut slot, 1.0 / 60.0); }
        let mut cat = Cat { body, coat: if i == 0 { coat.clone() } else if dog.is_some() { Coat::dog_from_seed(i) } else { Coat::from_seed(i * 13 + 1) }, seed: i + a.num("seed", 0.0) as u32, wet: Wetness::all(a.num("wet", 0.0)), girth: a.num("girth", 0.0), ..default() };
        cat.wet.fluff = [a.num("fluff", 0.0); 6];
        cat.groom = match a.get("groom") { Some("lion") => Groom::lion(), Some("short") => Groom { length: [0.35; 6], ..default() }, Some("bald") => Groom { density: [0.0; 6], ..default() }, _ => default() };
        if a.has("scar") { cat.scars = vec![Scar { pos: Vec3::new(0.05, 0.2, 0.0), dir: Vec3::new(0.0, 0.6, 0.8), len: 0.05, width: 0.004 }, Scar { pos: Vec3::new(0.03, 0.27, 0.215), dir: Vec3::new(0.0, 1.0, 0.3), len: 0.02, width: 0.0022 }]; }
        c.spawn((cat, slot));
    }
}
/// Camera place and target relative to the first cat.
#[derive(Component)]
struct Eye(Vec3, Vec3);

fn hide(a: Res<Args>, mats: Res<Assets<catfur::material::FurMaterial>>, mut q: Query<(&MeshMaterial3d<catfur::material::FurMaterial>, &mut Visibility)>, mut known: Local<Vec<(AssetId<catfur::material::FurMaterial>, bool)>>) {
    let Some(list) = a.get("hide") else { return };
    for (m, mut v) in &mut q {
        if let Some(x) = mats.get(&m.0) { known.push((m.id(), list.contains(&format!("{:?}", x.key.part).to_lowercase()))); }
        if known.iter().any(|k| k.0 == m.id() && k.1) { *v = Visibility::Hidden; }
    }
}

#[derive(Component)]
struct Slot { at: Vec3, rig: CatRig, scene: Scene, t: f32 }
/// Grass stems that lean on the first cat's flank and foreleg.
const STEMS: [(Vec3, Vec3); 5] = [
    (Vec3::new(0.085, 0.0, 0.05), Vec3::new(0.036, 0.25, 0.035)), (Vec3::new(0.085, 0.0, 0.0), Vec3::new(0.034, 0.27, -0.015)), (Vec3::new(0.08, 0.0, -0.05), Vec3::new(0.036, 0.24, -0.045)),
    (Vec3::new(0.09, 0.0, 0.025), Vec3::new(0.04, 0.22, 0.0)), (Vec3::new(0.09, 0.0, -0.025), Vec3::new(0.036, 0.26, -0.04))];
const BAR: Vec3 = Vec3::new(0.056, 0.2, 0.0);

#[derive(Clone, Copy)]
enum Script { Cat(fn(f32) -> CatPose), Dog(fn(f32) -> (CatPose, DogSigns)) }
#[derive(Clone, Copy)]
struct Scene { warm: f32, pose: Script, ground: fn(f32, f32, f32) -> f32 }
fn scene(name: &str, dog: bool) -> Option<Scene> {
    if dog && let Some(s) = dogs::scene(name) { return Some(Scene { warm: s.warm, pose: Script::Dog(s.pose), ground: s.ground }); }
    demo::scene(name).map(|s| Scene { warm: s.warm, pose: Script::Cat(s.pose), ground: s.ground })
}

/// Runs the rig one step along its scripted scene.
fn step(s: &mut Slot, dt: f32) {
    s.t += dt;
    let p = match s.scene.pose { Script::Cat(f) => f(s.t), Script::Dog(f) => { let (p, d) = f(s.t); s.rig.dog = d; p } };
    let g = s.scene.ground;
    s.rig.update(&p, dt, &|x, z, y| g(x, z, y));
}

fn pose(time: Res<Time>, a: Res<Args>, mut cats: Query<(&mut Cat, &mut Slot)>, mut cams: Query<(&mut Transform, &Eye)>) {
    let night = a.has("night"); let dt = time.delta_secs().max(1e-4);
    let mut lead = None;
    for (mut cat, mut slot) in &mut cats {
        step(&mut slot, dt);
        let mut f = slot.rig.frame.clone();
        // Scenes that travel do so past a camera that follows the first cat.
        f.root.translation += Vec3A::from(slot.at);
        if lead.is_none() { lead = Some((slot.rig.pos, slot.rig.scale)); }
        if a.has("shake") { let r = 0.12 * (slot.t * 38.0).sin(); f.root = f.root * Affine3A::from_rotation_z(r); }
        if let Some(b) = a.get("blink").and_then(|x| x.parse::<f32>().ok()) { f.lids = [1.0 - b; 2]; }
        if let Some(b) = a.get("pupil").and_then(|x| x.parse::<f32>().ok()) { f.pupil = b; } else if night { f.pupil = 0.8; } else { f.pupil = f.pupil.clamp(0.35, 0.45); }
        f.hackles = f.hackles.max(a.num("hackles", 0.0)); f.claws = f.claws.max(a.num("claws", 0.0));
        let ground = (slot.scene.ground)(f.root.translation.x, f.root.translation.z, f.root.translation.y + 0.05);
        cat.frame = f;
        cat.near = default();
        cat.near.planes.push(catfur::Plane::ground(ground));
        if a.has("press") { let d = Quat::from_rotation_x(0.5) * Vec3::Y * 0.15; cat.near.capsules.push(Capsule { a: BAR - d, b: BAR + d, ra: 0.012, rb: 0.012, ..default() }); }
        if a.has("grass") { for (p, q) in STEMS { cat.near.capsules.push(Capsule { a: p, b: q, ra: 0.0045, rb: 0.002, soft: 0.3, ..default() }); } }
        if let Some(w) = a.get("whiskers").and_then(|x| x.parse::<f32>().ok()) { cat.frame.whiskers = [w; 2]; }
    }
    if let Some((p, _)) = lead { for (mut t, e) in &mut cams { let turned = Transform::from_translation(e.0 + p).looking_at(e.1 + p, Vec3::Y); *t = turned; } }
}
