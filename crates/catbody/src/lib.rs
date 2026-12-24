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
pub mod dog;
pub mod glamour;
pub mod math;
pub mod muscles;
pub mod plan;
pub mod rig;
pub mod shape;
pub use dog::{DogShape, DogSigns};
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
    /// Small signs of feeling, on top of whatever else the cat does.
    pub signs: Signs,
}
/// Small signs of feeling. Each is a level from 0 to 1 unless it says otherwise, and they mix freely
/// with each other and with every posture. Switch them like lamps: the animator eases in and out.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Signs {
    /// Treads with the forepaws in turn: "making biscuits". Standing, sitting or lying in a loaf.
    pub knead: f32,
    /// Closes the eyes gently: 1 for about 0.7 s, then 0, is a slow blink. 0.4 is a contented squint.
    pub blink: f32,
    /// -1 whiskers pressed back, 1 fanned forward.
    pub whiskers: f32,
    /// Trembling whiskers and lip, in short bursts: a laugh held in.
    pub twitch: f32,
    /// Quick flicks of the ear: left, right. The level sets how often.
    pub ear_flick: [f32; 2],
    /// Ears folded back, without the rest of `anger` or `fear`.
    pub ears_back: f32,
    /// Looks away and a little down: 1 to its left, -1 to its right. Overrides `look`.
    pub away: f32,
    /// Lowers the head and looks at the floor.
    pub floor: f32,
    /// Holds its breath. A deeper breath follows when it lets go.
    pub hold: f32,
    /// Pushes the brow forward against `look`, or straight ahead: a head bump.
    pub bump: f32,
    /// Licks whatever is at `look`: another cat's head, a kitten.
    pub lick: f32,
    /// Leans on a neighbour: 1 to its left, -1 to its right. To sit closer, also move the cat
    /// sideways at up to 0.05 m/s; it shuffles its paws along.
    pub lean: f32,
    /// A held pose for posters and title screens, instead of everything the animator does by itself. See the module `glamour`.
    pub glam: Option<glamour::Glam>,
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
    /// 0 shut, 1 open with a flat upper lid, above 1 wide and round (calm cats rest near 1.35, kittens at 1.6): left, right.
    pub lids: [f32; 2],
    /// 0 slit, 1 round.
    pub pupil: f32,
    pub gaze: Vec2,
    /// Raised fur along the back and tail, 0..1.
    pub hackles: f32,
    /// Claws out, 0..1.
    pub claws: f32,
    /// Swing of the whiskers about their roots, radians, forward positive: left, right.
    pub whiskers: [f32; 2],
    /// Tongue out, 0..1. 1 is about 14 mm past the lips.
    pub tongue: f32,
}
