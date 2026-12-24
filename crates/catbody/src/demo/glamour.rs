//! The held poses of `crate::glamour`, one scene each, for cats and dogs alike. `glam_*` looks into a camera in front
//! of the left shoulder.
use super::{Scene, flat};
use crate::{CatPose, Signs};
use crate::glamour::{Glam, GlamPose, Mood};
use glam::vec3;

fn pose(pose: GlamPose, mood: Mood) -> CatPose { CatPose { signs: Signs { glam: Some(Glam { pose, mood, ..Default::default() }), ..Default::default() }, look: Some(vec3(0.9, 0.45, 1.6)), ..Default::default() } }
/// A seat whose front edge is under the breast, for `Boss`.
fn seat(_: f32, z: f32, _: f32) -> f32 { if z < 0.24 { 0.0 } else { -0.35 } }
macro_rules! scene { ($n:literal, $p:ident, $m:ident) => { scene!($n, $p, $m, flat) }; ($n:literal, $p:ident, $m:ident, $g:ident) => { Scene { name: $n, warm: 1.0, dur: 9.0, pose: |_| pose(GlamPose::$p, Mood::$m), ground: $g } }; }
pub const SCENES: &[Scene] = &[
    scene!("glam_lounge", Lounge, SMOULDER), scene!("glam_lookback", LookBack, SMOULDER), scene!("glam_hero", Hero, DEADPAN),
    scene!("glam_leanwall", LeanWall, SMUG), scene!("glam_shampoo", Shampoo, SMOULDER), scene!("glam_sphinx", Sphinx, DEADPAN),
    scene!("glam_caught", CaughtWashing, DEADPAN), scene!("glam_boss", Boss, SMUG, seat), scene!("glam_backtoback", BackToBack, SMOULDER),
];
