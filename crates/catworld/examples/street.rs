//! The town of `catsim`, seen the way a cat sees it.
//!
//!     cargo run -p catworld --example street -- --shot out.png --size 960x540 --view gate --time 17 --rain 0 --wind 3 --quality 1
//!
//! --view gate|car|docks|door|lawn|garden|road|roofs|hedge|shed|tree|pond|trail|park|above, seen from a house (--block 9 --house 1) where it
//! applies; or --cam x,y,z --look x,y,z. Also --fov, --cloud, --fog, --haze, --wet and --puddles (after the rain), --winddir,
//! --seed, and --walk x,y,z (two stand-in cats push the plants aside there).
use bevy::{core_pipeline::tonemapping::Tonemapping, post_process::bloom::Bloom, prelude::*};
use catsim::town::{BlockKind, Town};
use catworld::*;
use std::sync::Arc;
use harness::{Args, View};

fn main() {
    let mut app = harness::app("Catpocalypse: street"); let a = app.world().resource::<Args>().clone(); let quality = a.num("quality", 1.0) as u8;
    let town = Arc::new(Town::first(a.num("seed", Town::DEFAULT_SEED as f32) as u32)); app.add_plugins(CatWorldPlugin { quality, town: town.clone() }).insert_resource(TheTown(town));
    let mut w = Weather::settled(a.num("rain", 0.0)); w.cloud = a.num("cloud", w.cloud); w.fog = a.num("fog", w.fog); w.haze = a.num("haze", w.haze); w.wet = a.num("wet", w.wet); w.puddles = a.num("puddles", w.puddles); let ang = a.num("winddir", 35.0).to_radians();
    app.insert_resource(w).insert_resource(TimeOfDay { hour: a.num("time", 10.0), rate: a.num("rate", 0.0), ..default() }).insert_resource(Wind { speed: a.num("wind", 2.5), dir: Vec2::from_angle(ang), ..default() });
    app.add_systems(Startup, camera).add_systems(Update, walk).run();
}
#[derive(Resource)]
struct TheTown(Arc<Town>);
fn camera(mut c: Commands, a: Res<Args>, v: Res<View>, town: Res<TheTown>) {
    use catsim::town::{Cover, ItemType};
    let t = &town.0; let block = a.num("block", 9.0) as usize; let e = |x, y, z| Vec3::new(x, y, z);
    // Most views are given in the frame of one house: +z is the street, 0 its middle.
    let homes: Vec<_> = t.items.iter().filter(|i| i.kind == ItemType::House && (i.block == Some(block) || t.blocks[block].kind != BlockKind::Homes)).collect(); let h = homes[a.num("house", 1.0) as usize % homes.len()]; let (hw, hf) = (h.w as f32 * 0.5, h.d as f32 * 0.5); let at = |p: Vec3| h.position() + Quat::from_rotation_y(h.yaw as f32) * p; let of = |a: Vec3, b: Vec3| (at(a), at(b));
    let park = t.blocks.iter().find(|b| b.kind == BlockKind::Park).map_or(Vec3::ZERO, |b| Vec3::new(b.x as f32, 0.0, b.z as f32)); let near = |k: ItemType, o: Vec3| t.items.iter().filter(|i| i.kind == k).min_by(|a, b| a.position().distance(o).total_cmp(&b.position().distance(o))).map_or(Vec3::ZERO, |i| i.position());
    let (p, l) = match a.get("view").unwrap_or("gate") {
        "door" => of(e(hw * 0.24 + 0.7, 0.25, hf + 2.4), e(hw * 0.24 - 0.15, 0.85, hf)), "lawn" => of(e(2.6, 0.2, 7.0), e(-3.0, 0.15, 5.4)), "garden" => of(e(-2.0, 0.25, -11.8), e(0.8, 1.6, -hf)), "road" => of(e(6.0, 0.18, 13.0), e(-10.0, 1.4, 7.0)), "roofs" => of(e(9.0, 6.0, 12.0), e(-1.0, 4.5, 0.0)),
        "hedge" => { let k = near(ItemType::Hedge, at(e(0.0, 0.0, 8.0))); (k + e(1.5, 0.25, 1.2 * (h.yaw as f32).cos()), k + e(-0.2, 0.32, 0.0)) } "shed" => { let k = near(ItemType::Shed, at(e(0.0, 0.0, -10.0))); (k + e(-2.4, 0.25, 2.6 * (h.yaw as f32).cos()), k + e(0.2, 0.85, 0.0)) } "tree" => { let k = near(ItemType::Tree, park); (k + e(1.1, 0.3, 1.3), k + e(0.0, 1.6, 0.0)) }
        "car" => { let k = near(ItemType::Car, h.position()); (k + e(2.3, 0.26, 2.9), k + e(0.0, 0.55, 0.2)) } "docks" => { let k = t.blocks.iter().find(|b| b.name == "Old Yard").map_or(Vec3::ZERO, |b| e(b.x as f32, 0.0, b.z as f32)); let free = |p: Vec3| t.items.iter().all(|i| { let q = i.position(); let s = i.size(); (q.x - p.x).hypot(q.z - p.z) > s.x.hypot(s.z) * 0.5 + 0.7 }); let eye = (0..60).map(|i| { let a = i as f32 * 2.4; k + e(a.cos(), 0.0, a.sin()) * (14.0 + i as f32 * 0.1) + Vec3::Y * 0.28 }).find(|p| free(*p)).unwrap_or(k); (eye, k + e(0.0, 1.6, 0.0)) } "pond" => { let k = near(ItemType::Pond, park); (k + e(2.5, 0.14, 2.3), k + e(-1.6, -0.1, -1.6)) } "park" => (park + e(0.0, 0.25, 16.0), park + e(-3.0, 0.9, 0.0)), "above" => (at(e(18.0, 26.0, 30.0)), at(e(-6.0, 0.0, -6.0))),
        "trail" => { // where a worn trail runs through the tallest grass
            let tall = |p: &catsim::math::Point| (-3..=3).flat_map(|x| (-3..=3).map(move |z| (x, z))).filter(|(x, z)| t.footing(p.x + f64::from(*x) * 0.5, p.z + f64::from(*z) * 0.5).cover == Cover::TallGrass).count(); let (w, _) = t.cat_paths.iter().flat_map(|p| p.windows(4)).map(|w| (w, w.iter().map(&tall).sum::<usize>())).max_by_key(|x| x.1).expect("trails"); let f = |p: &catsim::math::Point| e(p.x as f32, t.collision.terrain.height(p.x, p.z) as f32, p.z as f32); let (a, b) = (f(&w[0]), f(&w[3])); let d = (b - a).normalize(); (a - d * 0.3 + Vec3::Y * 0.25, a + d * 3.0 + Vec3::Y * 0.12) }
        _ => of(e(2.8, 0.27, 11.6), e(-1.6, 1.35, 2.0)),
    };
    let (p, l) = (a.vec3("cam", p), a.vec3("look", l));
    let id = c.spawn((Camera3d::default(), v.target(), WorldCamera, bevy::camera::ShadowLodOrigin, Tonemapping::AgX, bevy::camera::Hdr, Bloom { intensity: 0.06, ..Bloom::NATURAL }, Projection::from(PerspectiveProjection { fov: a.num("fov", 62.0).to_radians(), near: 0.02, far: 400.0, ..default() }), Transform::from_translation(p).looking_at(l, Vec3::Y))).id();
    if a.num("quality", 1.0) < 0.5 { c.entity(id).insert(Msaa::Off); }
}
/// Two stand-in cats that push the grass aside and touch the pond.
fn walk(a: Res<Args>, t: Res<Time>, mut w: ResMut<Walkers>, mut r: ResMut<Ripples>, mut last: Local<f32>) {
    if !a.has("walk") { return; } let s = t.elapsed_secs(); let p = a.vec3("walk", Vec3::ZERO); let at = p + Vec3::new((s * 0.6).sin() * 0.5, 0.0, (s * 0.4).cos() * 0.3);
    w.0 = vec![(at + Vec3::Y * 0.05, 0.10), (at + Vec3::new(0.17, 0.05, 0.05), 0.09)]; if s - *last > 0.45 { *last = s; r.add(Vec2::new(at.x, at.z), 0.6); }
}
