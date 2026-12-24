use bevy::prelude::*;
use catsim::town::Town;
use catworld::{layout::*, region::*, *};
use std::sync::Arc;

#[test]
fn items_keep_the_place_and_size_the_simulation_gives_them() {
    let town = Arc::new(Town::first(9)); let l = Layout::new(town.clone());
    assert_eq!(l.items.len(), town.items.len());
    for (a, b) in l.items.iter().zip(&town.items) { assert_eq!((a.kind, a.transform().translation), (b.kind, b.position())); assert_eq!(Vec3::new(a.w, a.h, a.d), b.size()); let p = Vec2::new(0.3, -1.2); assert!(a.local(a.world(p)).distance(p) < 1e-3); }
}
#[test]
fn only_ponds_change_the_height_of_the_ground() {
    let town = Arc::new(Town::first(9)); let l = Layout::new(town.clone()); let pond = l.ponds().next().expect("a pond").xz(); assert!(l.pond_depth(pond) > 0.4);
    for i in 0..4000 { let p = Vec2::new((i * 37 % 211) as f32 - 105.0, (i * 53 % 209) as f32 - 104.0); if p.distance(pond) > 6.0 { let h = town.collision.terrain.height(f64::from(p.x), f64::from(p.y)) as f32; assert!((l.height(p) - h).abs() < 1e-5); } }
}
#[test]
fn looks_blend_across_a_border() {
    let mut other = Profile::cozy(); other.lawn = 0.2; other.fog_tint = Vec3::ZERO; let r = |a: f32, b: f32, p| Region { name: String::new(), min: Vec2::new(a, -50.0), max: Vec2::new(b, 50.0), blend: 10.0, profile: p }; let all = Regions(vec![r(-50.0, 0.0, Profile::cozy()), r(0.0, 50.0, other)]);
    let at = |x: f32| all.at(Vec2::new(x, 0.0)).lawn; assert!((at(-20.0) - Profile::cozy().lawn).abs() < 1e-6 && (at(20.0) - 0.2).abs() < 1e-6); let mid = at(0.0); assert!(mid > 0.1 && mid < 0.17, "{mid}"); for i in -60..60 { let x = i as f32 * 0.1; assert!((at(x + 0.1) - at(x)).abs() < 0.01, "jump at {x}"); }
}
#[test]
fn day_night_and_rain_light_the_scene_differently() {
    let day = |hour, rain| sky::daylight(&TimeOfDay { hour, ..default() }, &Weather::settled(rain), Vec3::splat(0.1), None); let (noon, night, wet) = (day(12.0, 0.0), day(0.0, 0.0), day(12.0, 1.0));
    assert!(noon.key.y > 50_000.0 && noon.lamps == 0.0 && noon.sun.y > 0.7); assert!(night.key.y < 5.0 && night.lamps == 1.0 && night.ev100 < noon.ev100 - 8.0, "night {:?} lamps {} ev {} noon ev {}", night.key, night.lamps, night.ev100, noon.ev100); assert!(wet.key.y < noon.key.y * 0.1 && wet.ambient.y > 500.0);
    for h in 0..96 { let (a, b) = (day(h as f32 * 0.25, 0.0), day(h as f32 * 0.25 + 0.05, 0.0)); assert!(a.ev100.is_finite() && (a.ev100 - b.ev100).abs() < 1.2, "exposure jumps at {h}: {} to {}", a.ev100, b.ev100); }
}
#[test]
fn wind_keeps_its_direction_and_grows_with_speed() { let mut w = Wind::default(); let (mut slow, mut fast) = (Vec3::ZERO, Vec3::ZERO); for i in 0..400 { w.time = i as f32 * 0.37; w.speed = 1.0; slow += w.at(Vec3::Y); w.speed = 8.0; fast += w.at(Vec3::Y); } assert!(slow.xz().normalize().dot(w.dir) > 0.95); assert!(fast.length() > slow.length() * 7.0); }

#[test]
fn the_docks_have_a_look_of_their_own() {
    let town = Town::first(9); let all = Regions::from_town(&town); let at = |n: &str| { let b = town.blocks.iter().find(|b| b.name == n).unwrap(); all.at(Vec2::new(b.x as f32, b.z as f32)) };
    assert_eq!((at("Old Yard").style, at("Cooper Street").style, at("Quince Lane").style), (DOCKS, DOCKS, COZY)); assert!(at("Old Yard").saturation < at("Quince Lane").saturation);
}
