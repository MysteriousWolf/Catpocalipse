//! The cat itself: skeleton, muscles, baked body and procedural animation. No engine types.
//!
//! This file is the contract between the animator and the renderer. Add to it freely, but
//! change existing fields only together with `catfur` and `game`.
use glam::{Affine3A, Vec2, Vec3};

pub mod anatomy;
pub mod asset;
#[cfg(feature = "bake")]
pub mod bake;
pub mod demo;
pub mod math;
pub mod muscles;
pub mod rig;
pub mod shape;
pub use rig::{CatRig, Footfall};
pub use shape::Shape;

/// What the animator needs to know about a cat, from the simulation or the network.
#[derive(Clone, Debug, Default)]
pub struct CatPose {
    pub pos: Vec3,
    pub yaw: f32,
    pub vel: Vec3,
    pub mode: Mode,
    /// Outward surface normal while climbing.
    pub wall: Vec3,
    pub crouch: f32,
    /// Roll away from upright in the air, radians. Drives the righting reflex.
    pub roll: f32,
    pub act: Act,
    /// Progress of `act`, 0..1.
    pub act_t: f32,
    pub posture: Posture,
    pub anger: f32,
    pub fear: f32,
    pub joy: f32,
    /// World point the cat looks at.
    pub look: Option<Vec3>,
    /// Lameness per limb, 0..1: left fore, right fore, left hind, right hind.
    pub limp: [f32; 4],
    /// Wind-up of a leap, 0..1.
    pub charge: f32,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mode { #[default] Ground, Air, Climb, Down }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Posture { #[default] Stand, Sit, Loaf, Sleep }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Act { #[default] None, SwipeL, SwipeR, Bite, Hiss, Meow, Eat, Groom, Mark, Rub, Hit, Blink }

/// What the renderer draws, in the cat's own space (metres, +Z forward, before body scale).
#[derive(Clone, Debug, Default)]
pub struct CatFrame {
    /// Cat space to world space, including body scale.
    pub root: Affine3A,
    /// Skinning matrix per bone: rest-pose point to posed point.
    pub joints: Vec<Affine3A>,
    /// Outward skin movement per muscle, metres. Negative when stretched thin.
    pub muscles: Vec<f32>,
    /// 0 shut, 1 open: left, right.
    pub lids: [f32; 2],
    /// 0 slit, 1 round.
    pub pupil: f32,
    pub gaze: Vec2,
    /// Raised fur along the back and tail, 0..1.
    pub hackles: f32,
    /// Claws out, 0..1.
    pub claws: f32,
}
