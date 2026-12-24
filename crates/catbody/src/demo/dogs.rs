//! The same for dogs: each scene gives a pose and the signals that go with it.
use super::{act, dash, flat, go, on, still};
use crate::math::{mix, sat, smooth};
use crate::{Act, CatPose, DogSigns, Posture};
use glam::vec3;

#[derive(Clone, Copy)]
pub struct Scene {
    pub name: &'static str,
    pub warm: f32,
    pub dur: f32,
    pub pose: fn(f32) -> (CatPose, DogSigns),
    pub ground: fn(f32, f32, f32) -> f32,
}
const Z: DogSigns = DogSigns { wag: 0.0, wag_side: 0.0, bow: 0.0, sniff: 0.0, growl: 0.0, whine: 0.0, cower: 0.0, pant: 0.0, wait: 0.0, rear: 0.0, shake: 0.0 };
fn plain(p: CatPose) -> (CatPose, DogSigns) { (p, Z) }
/// Barks at these moments, each a little under half a second long.
fn barks(t: f32, at: &[f32], base: CatPose) -> CatPose { at.iter().fold(base, |p, s| act(t, Act::Meow, *s, 0.42, p)) }
/// Barks at something up on a wall or across the road, then goes for it and snaps.
fn charge(t: f32) -> (CatPose, DogSigns) {
    let run = 3.0; let stop = 4.1; let mut p = dash(t - run, 6.2, 11.0, stop - run);
    p.look = Some(vec3(0.0, 0.32, p.pos.z.max(0.0) + 2.6)); p.anger = 0.75 * on(t, 0.4, 99.0);
    p = barks(t, &[0.7, 1.2, 1.9, 2.35], p); p = act(t, Act::Bite, 4.35, 0.42, p);
    p.crouch = 0.35 * smooth((t - 2.75) / 0.2) * sat((run + 0.1 - t) / 0.15);
    (p, Z)
}
/// Asks for a game: a wag, a bow, a hop back up, another bow with a bark.
fn play(t: f32) -> (CatPose, DogSigns) {
    let p = barks(t, &[3.75], still(|p| { p.joy = 0.7; p.look = Some(vec3(0.0, 0.3, 1.8)); }));
    (p, DogSigns { wag: 1.0, wag_side: 0.4, bow: on(t, 1.4, 2.7) + on(t, 3.3, 4.8), pant: 0.8 * on(t, 0.0, 3.4), ..Z })
}
/// Meets something frightening: backs down, crouches, whines, looks away.
fn afraid(t: f32) -> (CatPose, DogSigns) {
    let k = on(t, 1.0, 4.6);
    (still(|p| { p.fear = k; p.look = (t < 1.6 || t > 4.8).then_some(vec3(0.0, 0.5, 1.5)); p.signs.away = 0.55 * on(t, 1.6, 4.8); p.signs.blink = 0.35 * on(t, 2.0, 4.6); }), DogSigns { whine: on(t, 2.4, 4.4), ..Z })
}
/// A fox hears a mouse under the snow: sniffs, listens stock-still with its ears on the spot, leaps high and comes down on it with
/// forepaws and nose together.
fn mousing(t: f32) -> (CatPose, DogSigns) {
    let (jump, g, vy, vz) = (3.2, 9.8f32, 3.1, 1.75); let (air, w) = (2.0 * vy / g, t - 3.2); let prey = vec3(0.0, 0.0, vz * air + 0.22);
    let base = CatPose { look: Some(prey), ..still(|_| {}) };
    if w < 0.0 { return (CatPose { look: (t > 1.3).then_some(prey), crouch: 0.75 * smooth((t - 2.3) / 0.5), charge: smooth((t - 2.6) / 0.5), signs: crate::Signs { hold: on(t, 1.4, jump), ..Default::default() }, ..base }, DogSigns { sniff: on(t, 0.1, 1.2), ..Z }); }
    if w < air { return (CatPose { mode: crate::Mode::Air, pos: vec3(0.0, vy * w - 0.5 * g * w * w, vz * w), vel: vec3(0.0, vy - g * w, vz), ..base }, Z); }
    let p = CatPose { pos: vec3(0.0, 0.0, vz * air), crouch: 0.6 * sat(1.0 - (w - air) * 1.5), look: None, ..still(|_| {}) }; (act(t, Act::Bite, jump + air + 0.05, 0.4, p), DogSigns { sniff: on(t, jump + air + 0.35, 6.5), ..Z })
}
fn step_at(z: f32) -> f32 { let k = ((z - 0.8) / 0.34).floor(); (k + 1.0).clamp(0.0, 4.0) * 0.16 }

pub const SCENES: &[Scene] = &[
    Scene { name: "mousing", warm: 0.1, dur: 5.4, pose: mousing, ground: flat },
    Scene { name: "stand", warm: 1.0, dur: 2.0, pose: |_| plain(still(|_| {})), ground: flat },
    Scene { name: "walk", warm: 2.0, dur: 0.95, pose: |t| plain(go(t, 1.0)), ground: flat },
    Scene { name: "trot", warm: 2.0, dur: 0.56, pose: |t| plain(go(t, 2.5)), ground: flat },
    Scene { name: "gallop", warm: 2.0, dur: 0.36, pose: |t| plain(go(t, 7.8)), ground: flat },
    Scene { name: "sprint", warm: 1.0, dur: 1.6, pose: |t| plain(dash(t - 1.0, 7.8, 9.0, 9.0)), ground: flat },
    Scene { name: "turn", warm: 1.0, dur: 1.2, pose: |t| plain(still(|p| p.yaw = smooth((t - 1.0) / 0.6) * 2.0)), ground: flat },
    Scene { name: "steps", warm: 0.8, dur: 1.8, pose: |t| { let mut p = go(t, 1.0); p.pos.y = step_at(p.pos.z); plain(p) }, ground: |_, z, _| step_at(z) },
    Scene { name: "sit", warm: 0.5, dur: 1.8, pose: |t| plain(still(|p| if t > 0.5 { p.posture = Posture::Sit })), ground: flat },
    Scene { name: "seated", warm: 4.0, dur: 1.0, pose: |_| plain(still(|p| p.posture = Posture::Sit)), ground: flat },
    Scene { name: "lie", warm: 0.5, dur: 3.0, pose: |t| plain(still(|p| if t > 0.5 { p.posture = Posture::Loaf })), ground: flat },
    Scene { name: "sleep", warm: 0.5, dur: 5.5, pose: |t| plain(still(|p| if t > 0.5 { p.posture = Posture::Sleep })), ground: flat },
    Scene { name: "sniff", warm: 1.5, dur: 1.6, pose: |t| (go(t, 0.55), DogSigns { sniff: 1.0, ..Z }), ground: flat },
    Scene { name: "sniffstill", warm: 1.8, dur: 1.5, pose: |_| (still(|_| {}), DogSigns { sniff: 1.0, ..Z }), ground: flat },
    Scene { name: "bark", warm: 1.0, dur: 0.9, pose: |t| plain(barks(t, &[1.05, 1.5], still(|p| p.look = Some(vec3(0.0, 0.5, 2.0))))), ground: flat },
    Scene { name: "growl", warm: 0.8, dur: 1.6, pose: |t| (still(|p| p.look = Some(vec3(0.0, 0.3, 1.6))), DogSigns { growl: on(t, 1.0, 99.0), ..Z }), ground: flat },
    Scene { name: "whine", warm: 1.5, dur: 1.6, pose: |_| (still(|p| p.look = Some(vec3(0.0, 0.7, 1.4))), DogSigns { whine: 1.0, ..Z }), ground: flat },
    Scene { name: "cower", warm: 0.6, dur: 1.6, pose: |t| plain(still(|p| p.fear = on(t, 0.8, 99.0))), ground: flat },
    Scene { name: "flee", warm: 1.0, dur: 1.2, pose: |t| plain(CatPose { fear: 1.0, ..dash(t - 1.0, 6.5, 9.0, 9.0) }), ground: flat },
    Scene { name: "wag", warm: 2.0, dur: 0.6, pose: |_| (still(|p| p.joy = 0.6), DogSigns { wag: 1.0, pant: 1.0, ..Z }), ground: flat },
    Scene { name: "bow", warm: 0.8, dur: 1.6, pose: |t| (still(|p| p.look = Some(vec3(0.0, 0.3, 1.6))), DogSigns { bow: on(t, 1.0, 99.0), wag: 1.0, ..Z }), ground: flat },
    Scene { name: "bite", warm: 1.0, dur: 0.6, pose: |t| plain(act(t, Act::Bite, 1.05, 0.45, still(|p| p.anger = 0.8))), ground: flat },
    Scene { name: "wait", warm: 1.5, dur: 1.6, pose: |t| (barks(t, &[2.6], still(|p| p.look = Some(vec3(0.0, 1.5, 0.75)))), DogSigns { wait: 1.0, ..Z }), ground: flat },
    Scene { name: "rear", warm: 0.8, dur: 2.2, pose: |t| (still(|p| p.look = Some(vec3(0.0, 1.6, 0.6))), DogSigns { rear: on(t, 1.0, 2.4), wait: 1.0, ..Z }), ground: flat },
    Scene { name: "shake", warm: 0.9, dur: 2.0, pose: |t| (still(|_| {}), DogSigns { shake: on(t, 1.0, 2.3), ..Z }), ground: flat },
    Scene { name: "hit", warm: 1.0, dur: 0.6, pose: |t| plain(act(t, Act::Hit, 1.05, 0.4, still(|_| {}))), ground: flat },
    Scene { name: "eat", warm: 1.0, dur: 1.0, pose: |t| plain(act(t, Act::Eat, 0.6, 3.0, still(|_| {}))), ground: flat },
    Scene { name: "limp", warm: 2.0, dur: 0.95, pose: |t| plain(CatPose { limp: [0.8, 0.0, 0.0, 0.0], ..go(t, 1.0) }), ground: flat },
    Scene { name: "ramp", warm: 0.0, dur: 6.0, pose: |t| plain(CatPose { pos: vec3(0.0, 0.0, if t < 4.0 { 7.8 * t * t / 8.0 } else { 15.6 + 7.8 * (t - 4.0) }), vel: vec3(0.0, 0.0, mix(0.0, 7.8, sat(t / 4.0))), ..Default::default() }), ground: flat },
    // For film clips.
    Scene { name: "charge", warm: 0.2, dur: 5.0, pose: charge, ground: flat },
    Scene { name: "play", warm: 0.4, dur: 5.2, pose: play, ground: flat },
    Scene { name: "afraid", warm: 0.4, dur: 5.4, pose: afraid, ground: flat },
];
pub fn scene(name: &str) -> Option<&'static Scene> { SCENES.iter().find(|s| s.name == name) }
