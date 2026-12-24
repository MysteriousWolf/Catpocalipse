//! Held poses for title screens, posters and cutscenes: animals with the bearing of film stars.
//!
//! # Use
//!
//! ```no_run
//! use catbody::{CatPose, CatRig, Shape, Signs, glamour::{Glam, GlamPose, Mood}};
//! use glam::vec3;
//! let mut rig = CatRig::new(Shape::default(), 1); let camera = vec3(0.6, 0.4, 1.6);
//! let pose = CatPose {
//!     pos: vec3(0.0, 0.0, 0.0), yaw: 0.4,
//!     // What the eyes hold: the camera, or a point under the mouse. It may move every frame.
//!     look: Some(camera),
//!     signs: Signs { glam: Some(Glam { pose: GlamPose::Lounge, mood: Mood::SMOULDER, ..Default::default() }), ..Default::default() },
//!     ..Default::default()
//! };
//! rig.update(&pose, 1.0 / 60.0, &|_x, _z, _y| 0.0); // height of the surface it is on
//! ```
//!
//! * Works for `CatRig::new`, `new_dog` and foxes (`DogShape::fox()`), of any age and build.
//! * `CatPose.pos` and `yaw` place the animal as always. `ground` is the surface it lies or sits on: flat, or
//!   gently curved (up to about 0.12 body metres either way). Keep `vel` at zero and `mode` on the ground.
//! * Change `signs.glam` to another pose and the animal moves there in `Glam::blend` seconds. `None` hands it back to the
//!   normal animator in the same time. The very first pose of a new rig is taken at once, without a blend.
//!   The one change that is no sight is `mirror` in `Lounge` and `Boss`: it rolls over like a log. Cut there.
//! * `CatPose.look` is followed by the eyes at once and by the head as far as the pose allows; some poses give the
//!   head a will of its own (`LeanWall` looks past you, `Shampoo` turns). Without `look` it looks the way the pose faces.
//! * `CatPose.signs` still works on top: `blink: 1` for 0.9 s is a deliberate slow blink, `ear_flick`, `whiskers`.
//!   Breathing, tail tip, ear flicks and a slow blink now and then come by themselves; `Glam::still` turns them down.
//!
//! # Where the furniture goes
//!
//! `CatRig::spot(pose, mirror)` tells, in world metres, where to put a ball, wall, seat edge or second animal for this
//! very animal, so nothing has to be guessed. See [`Spot`].
use glam::Vec3;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub enum GlamPose {
    /// Draped along a surface on its right side, propped on that elbow. The legs and the face point to its left:
    /// put the camera there, or in front of its left shoulder.
    #[default] Lounge,
    /// Sits with its side to you and looks back over the left shoulder. Camera behind its left shoulder or beside it.
    LookBack,
    /// Sits bolt upright, chest out, chin high, left forepaw on a ball or kerb. Camera in front.
    Hero,
    /// Stands with the left shoulder against a wall, forelegs crossed, looking past the camera. Camera in front.
    LeanWall,
    /// Sits and turns its head slowly from right to left, eyes half shut, ears catching up; holds, and starts again.
    Shampoo,
    /// Lies like a sphinx with crossed paws. Unimpressed.
    Sphinx,
    /// Washes the raised left forepaw, stops mid-lick and stares at you. Then goes on.
    CaughtWashing,
    /// Sunk deep into a seat, chin up, the left forepaw hanging over the front edge.
    Boss,
    /// Sits with its back against another animal's back, forelegs crossed, head turned to its left. The partner
    /// takes the same pose with the opposite `yaw` and the opposite `mirror`; see [`Spot::partner`].
    BackToBack,
}
impl GlamPose {
    pub const ALL: [GlamPose; 9] = [GlamPose::Lounge, GlamPose::LookBack, GlamPose::Hero, GlamPose::LeanWall, GlamPose::Shampoo, GlamPose::Sphinx, GlamPose::CaughtWashing, GlamPose::Boss, GlamPose::BackToBack];
    pub fn name(self) -> &'static str { ["lounge", "lookback", "hero", "leanwall", "shampoo", "sphinx", "caught", "boss", "backtoback"][self as usize] }
}

/// Look on the face: levels from 0 to 1 that mix. All zero is the animal's everyday face.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mood {
    /// Lids about half down, narrow pupils, chin a little lowered: looks at you from under the brow.
    pub smoulder: f32,
    /// One eye narrower than the other, head tilted, whiskers forward.
    pub smug: f32,
    /// Flat lids, no tilt, hardly a movement.
    pub deadpan: f32,
}
impl Mood {
    pub const SMOULDER: Mood = Mood { smoulder: 1.0, smug: 0.0, deadpan: 0.0 };
    pub const SMUG: Mood = Mood { smoulder: 0.0, smug: 1.0, deadpan: 0.0 };
    pub const DEADPAN: Mood = Mood { smoulder: 0.0, smug: 0.0, deadpan: 1.0 };
}

/// A held pose. `Glam { pose, mood, ..Default::default() }` is enough.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Glam {
    pub pose: GlamPose,
    pub mood: Mood,
    /// Left and right swapped: lies on the other side, uses the other paw.
    pub mirror: bool,
    /// Seconds to move into this pose; 0 means 1.2.
    pub blend: f32,
    /// 0 alive, 1 frozen for a photograph.
    pub still: f32,
    /// `Hero`: the point on top of the ball or kerb, in the world, where the paw rests. Without it the paw goes to
    /// `Spot::prop`. Out of reach it goes as near as the leg allows.
    pub prop: Option<Vec3>,
}

/// Where the things around a pose belong, in world metres, for one animal at its present place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// `Hero`: where the paw rests. A ball has its top here; a kerb its upper edge.
    pub prop: Option<Vec3>,
    /// `LeanWall`: a point on the wall at the height of the shoulder, and its normal, towards the animal.
    pub wall: Option<(Vec3, Vec3)>,
    /// `Boss`: middle of the front edge of the seat, on the surface. The seat runs backwards from here.
    pub edge: Option<Vec3>,
    /// `BackToBack`: `pos` for a partner of the same size, whose `yaw` is this one's plus half a turn and whose
    /// `mirror` is the opposite.
    pub partner: Option<Vec3>,
}
