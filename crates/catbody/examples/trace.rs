//! Prints how a scene moves over time: cargo run --release -p catbody --example trace -- walk 0.3 1.0
//! Each limb: # when it stands, load / stretch, paw position ahead of the root and height in mm,
//! and the fastest joint of that limb in rad/s.
use catbody::{CatRig, Shape, anatomy::*, demo};
use glam::Quat;
fn main() {
    let a: Vec<String> = std::env::args().collect(); let sc = demo::scene(a.get(1).map_or("walk", |s| s)).expect("unknown scene");
    let f = |i: usize, d: f32| a.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
    let (from, to, hz) = (f(2, sc.warm), f(3, sc.warm + sc.dur), f(4, 60.0));
    let mut rig = CatRig::new(Shape::default(), 7);
    let mut last: Vec<Quat> = vec![Quat::IDENTITY; BONE_COUNT];
    for k in 0..(to * hz) as usize {
        let t = k as f32 / hz; rig.update(&(sc.pose)(t), 1.0 / hz, &sc.ground);
        let now: Vec<Quat> = (0..BONE_COUNT).map(|b| BONES[b].parent.map_or(rig.q[b], |p| rig.q[p].inverse() * rig.q[b])).collect();
        let w: Vec<f32> = now.iter().zip(&last).map(|(a, b)| a.angle_between(*b) * hz).collect(); last = now;
        if t < from { continue; }
        let (h, w2, fl) = rig.trunk();
        let legs: String = (0..4).map(|i| { let (p, on, load) = rig.paw(i); let b0 = LIMB0[i % 2] + if i < 2 { 0 } else { 5 }; let j = (b0..b0 + if i < 2 { 4 } else { 3 }).max_by(|a, b| w[*a].total_cmp(&w[*b])).unwrap(); format!(" {}{:4.2}/{:4.2} z{:+5.0} y{:3.0} {}{:3.0}", if on { '#' } else { ' ' }, load, rig.reach(i), (p.z - rig.pos.z) * 1000.0, p.y * 1000.0, &BONES[j].name[..2], w[j]) }).collect();
        println!("{t:5.3} hip {:4.0} with {:4.0} flex {:+5.2} head y{:4.0} {:4.1} |{legs}", h * 1000.0, w2 * 1000.0, fl, rig.p[SKULL].y * 1000.0, w[SKULL]);
    }
}
