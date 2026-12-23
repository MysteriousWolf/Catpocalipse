//! Scripted movements for the film strips, the tests and any viewer.
use crate::math::{mix, sat, smooth};
use crate::{Act, CatPose, Mode, Posture};
use glam::vec3;

#[derive(Clone, Copy)]
pub struct Scene {
    pub name: &'static str,
    /// Seconds to run before anything is worth looking at, then how long to look.
    pub warm: f32,
    pub dur: f32,
    pub pose: fn(f32) -> CatPose,
    pub ground: fn(f32, f32, f32) -> f32,
}
fn flat(_: f32, _: f32, _: f32) -> f32 { 0.0 }
fn go(t: f32, v: f32) -> CatPose { CatPose { pos: vec3(0.0, 0.0, v * t), vel: vec3(0.0, 0.0, v), ..Default::default() } }
fn still(f: impl FnOnce(&mut CatPose)) -> CatPose { let mut p = CatPose::default(); f(&mut p); p }
fn act(t: f32, a: Act, start: f32, len: f32, base: CatPose) -> CatPose { let u = (t - start) / len; if (0.0..1.0).contains(&u) { CatPose { act: a, act_t: u, ..base } } else { base } }
/// Speeds up to `v` with acceleration `a` from t = 0, and stops again at `stop`.
fn dash(t: f32, v: f32, a: f32, stop: f32) -> CatPose {
    let up = v / a; let b = a * 1.4;
    let (z, w) = if t < 0.0 { (0.0, 0.0) } else if t < up { (0.5 * a * t * t, a * t) } else if t < stop { (0.5 * a * up * up + v * (t - up), v) } else { let u = (t - stop).min(v / b); (0.5 * a * up * up + v * (stop - up) + v * u - 0.5 * b * u * u, v - b * u) };
    CatPose { pos: vec3(0.0, 0.0, z), vel: vec3(0.0, 0.0, w), ..Default::default() }
}
fn arc(t: f32, v: f32, w: f32) -> CatPose { let y = w * t; CatPose { pos: vec3((1.0 - y.cos()) * v / w, 0.0, y.sin() * v / w), yaw: y, vel: vec3(y.sin() * v, 0.0, y.cos() * v), ..Default::default() } }
/// Winds up, leaps onto a box 0.45 m high, waits, and jumps down again.
fn leap(t: f32) -> CatPose {
    let c = smooth(t / 0.45); let u = t - 0.6; let vy = 3.6; let g = 9.8; let v = 1.7;
    if u < 0.0 { return still(|p| { p.charge = c; p.crouch = c * 0.5; }); }
    let land = (vy + (vy * vy - 2.0 * g * 0.45f32).sqrt()) / g;
    if u < land { return CatPose { mode: Mode::Air, pos: vec3(0.0, vy * u - 0.5 * g * u * u, v * u), vel: vec3(0.0, vy - g * u, v), ..Default::default() }; }
    let u2 = u - land - 0.8; let z = v * land;
    if u2 < 0.0 { return still(|p| p.pos = vec3(0.0, 0.45, z)); }
    let (vy, v) = (1.2, 1.5); let fall = (vy + (vy * vy + 2.0 * g * 0.45f32).sqrt()) / g;
    if u2 < fall { return CatPose { mode: Mode::Air, pos: vec3(0.0, 0.45 + vy * u2 - 0.5 * g * u2 * u2, z + v * u2), vel: vec3(0.0, vy - g * u2, v), ..Default::default() }; }
    still(|p| p.pos = vec3(0.0, 0.0, z + v * fall))
}
fn box_top(_: f32, z: f32, y: f32) -> f32 { if z > 0.75 && z < 1.25 && y > 0.30 { 0.45 } else { 0.0 } }
fn stair_at(z: f32) -> f32 { let k = ((z - 0.4) / 0.28).floor(); (k + 1.0).clamp(0.0, 4.0) * 0.12 }
fn stairs(_: f32, z: f32, _: f32) -> f32 { stair_at(z) }
fn right(t: f32) -> CatPose {
    let g = 9.8; let h0 = 2.2; let land = (2.0 * h0 / g as f32).sqrt();
    if t < land { let k = sat(t / 0.42); CatPose { mode: Mode::Air, pos: vec3(0.0, h0 - 0.5 * g * t * t, 0.0), vel: vec3(0.0, -g * t, 0.0), roll: std::f32::consts::PI * (1.0 - smooth(k)), ..Default::default() } } else { still(|_| {}) }
}

pub const SCENES: &[Scene] = &[
    Scene { name: "stand", warm: 1.0, dur: 2.0, pose: |_| still(|_| {}), ground: flat },
    Scene { name: "walk", warm: 2.0, dur: 0.75, pose: |t| go(t, 0.65), ground: flat },
    Scene { name: "slow", warm: 2.0, dur: 1.0, pose: |t| go(t, 0.35), ground: flat },
    Scene { name: "trot", warm: 2.0, dur: 0.42, pose: |t| go(t, 2.1), ground: flat },
    Scene { name: "canter", warm: 2.0, dur: 0.30, pose: |t| go(t, 4.0), ground: flat },
    Scene { name: "gallop", warm: 2.0, dur: 0.25, pose: |t| go(t, 8.2), ground: flat },
    Scene { name: "stalk", warm: 2.5, dur: 0.95, pose: |t| CatPose { crouch: 1.0, ..go(t, 0.5) }, ground: flat },
    Scene { name: "crouch", warm: 1.5, dur: 1.0, pose: |_| still(|p| p.crouch = 1.0), ground: flat },
    Scene { name: "turn", warm: 1.0, dur: 1.2, pose: |t| still(|p| p.yaw = smooth((t - 1.0) / 0.5) * 2.0), ground: flat },
    Scene { name: "curve", warm: 2.0, dur: 0.5, pose: |t| arc(t, 2.1, 2.2), ground: flat },
    Scene { name: "sprintcurve", warm: 2.0, dur: 0.3, pose: |t| arc(t, 6.5, 2.4), ground: flat },
    Scene { name: "start", warm: 1.0, dur: 1.0, pose: |t| dash(t - 1.0, 2.1, 9.0, 9.0), ground: flat },
    Scene { name: "sprint", warm: 1.0, dur: 1.2, pose: |t| dash(t - 1.0, 8.2, 15.0, 9.0), ground: flat },
    Scene { name: "stop", warm: 2.0, dur: 1.0, pose: |t| dash(t - 0.5, 6.0, 15.0, 1.7), ground: flat },
    Scene { name: "leap", warm: 0.5, dur: 0.75, pose: leap, ground: box_top },
    Scene { name: "land", warm: 1.85, dur: 0.8, pose: leap, ground: box_top },
    Scene { name: "climb", warm: 1.5, dur: 0.8, pose: |t| CatPose { mode: Mode::Climb, pos: vec3(0.0, 0.3 + 0.8 * t, 0.0), vel: vec3(0.0, 0.8, 0.0), wall: vec3(0.0, 0.0, -1.0), ..Default::default() }, ground: flat },
    Scene { name: "right", warm: 0.02, dur: 1.0, pose: right, ground: flat },
    Scene { name: "sit", warm: 0.5, dur: 1.8, pose: |t| still(|p| if t > 0.5 { p.posture = Posture::Sit }), ground: flat },
    Scene { name: "seated", warm: 4.0, dur: 1.0, pose: |_| still(|p| p.posture = Posture::Sit), ground: flat },
    Scene { name: "loaf", warm: 0.5, dur: 3.2, pose: |t| still(|p| if t > 0.5 { p.posture = Posture::Loaf }), ground: flat },
    Scene { name: "sleep", warm: 0.5, dur: 5.5, pose: |t| still(|p| if t > 0.5 { p.posture = Posture::Sleep }), ground: flat },
    Scene { name: "limp", warm: 2.0, dur: 0.75, pose: |t| CatPose { limp: [0.8, 0.0, 0.0, 0.0], ..go(t, 0.65) }, ground: flat },
    Scene { name: "swipe", warm: 1.0, dur: 0.5, pose: |t| act(t, Act::SwipeL, 1.0, 0.45, still(|p| p.anger = 0.8)), ground: flat },
    Scene { name: "hiss", warm: 0.8, dur: 1.2, pose: |t| act(t, Act::Hiss, 1.0, 1.0, still(|p| { p.anger = 0.7; p.fear = sat((t - 0.8) * 3.0) })), ground: flat },
    Scene { name: "groom", warm: 2.0, dur: 1.2, pose: |t| act(t, Act::Groom, 1.5, 4.0, still(|p| p.posture = Posture::Sit)), ground: flat },
    Scene { name: "eat", warm: 1.0, dur: 1.0, pose: |t| act(t, Act::Eat, 0.6, 3.0, still(|_| {})), ground: flat },
    Scene { name: "bite", warm: 1.0, dur: 0.5, pose: |t| act(t, Act::Bite, 1.0, 0.45, still(|p| p.anger = 0.6)), ground: flat },
    Scene { name: "mark", warm: 1.0, dur: 1.0, pose: |t| act(t, Act::Mark, 0.6, 2.0, still(|_| {})), ground: flat },
    Scene { name: "down", warm: 0.5, dur: 1.5, pose: |t| still(|p| if t > 0.5 { p.mode = Mode::Down }), ground: flat },
    Scene { name: "stairs", warm: 0.6, dur: 1.6, pose: |t| { let mut p = go(t, 0.8); p.pos.y = stair_at(p.pos.z); p }, ground: stairs },
    Scene { name: "greet", warm: 2.0, dur: 0.75, pose: |t| CatPose { joy: 1.0, ..go(t, 0.65) }, ground: flat },
    Scene { name: "ramp", warm: 0.0, dur: 6.0, pose: |t| { let v = mix(0.0, 8.2, sat(t / 4.0)); CatPose { pos: vec3(0.0, 0.0, if t < 4.0 { 8.2 * t * t / 8.0 } else { 16.4 + 8.2 * (t - 4.0) }), vel: vec3(0.0, 0.0, v), ..Default::default() } }, ground: flat },
];
pub fn scene(name: &str) -> Option<&'static Scene> { SCENES.iter().find(|s| s.name == name) }
