//! What differs between species: skeleton, muscles, face and habits of movement. The animator in
//! `rig` reads all of it from here, and the renderer can too.
use crate::anatomy::{self, Bone};
use crate::muscles::{MUSCLES, Muscle};
use glam::Vec3;
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Cat, Dog }

pub struct Plan {
    pub kind: Kind,
    pub bones: Vec<Bone>,
    pub muscles: Vec<Muscle>,
    pub face: Face,
    pub(crate) habits: Habits,
}
/// Places on the head in the rest pose, left first. They move with the skull bone.
pub struct Face {
    pub eye: [Vec3; 2],
    pub eye_axis: [Vec3; 2],
    pub eye_r: f32,
    /// The jaw is modelled open by this angle.
    pub jaw_open: f32,
    /// Where the lips meet in front when the mouth is shut, from the skull's joint.
    pub lip: Vec3,
    /// A paw that is licked is held here, relative to the skull joint.
    pub(crate) mouth: Vec3,
}
/// Posture and carriage, in cat metres and radians.
pub(crate) struct Habits {
    /// How far the back bends and how far it twists sideways, relative to a cat.
    pub flex: f32, pub bend: f32,
    /// Where the paws stand relative to shoulder and hip joints.
    pub fore_z: f32, pub hind_z: f32,
    /// Height of hips and withers when lying, and asleep.
    pub lie: [f32; 2], pub sleep: [f32; 2],
    pub sit: f32,
    /// Longest stance, relative to a cat's.
    pub stride: f32,
    /// How much deeper or higher the neck is carried than a cat's.
    pub neck: f32,
    /// Lies with the forearms stretched out in front instead of folded under the chest.
    pub sphinx: bool,
    /// Sleeps curled up on its side (1) or flat with the chin on the ground (0).
    pub curl_up: f32,
}

pub static CAT: LazyLock<Plan> = LazyLock::new(|| Plan {
    kind: Kind::Cat, bones: anatomy::BONES.clone(), muscles: MUSCLES.clone(),
    face: Face { eye: [1.0, -1.0].map(anatomy::eye_centre), eye_axis: [1.0, -1.0].map(anatomy::eye_axis), eye_r: anatomy::EYE_R, jaw_open: anatomy::JAW_REST_OPEN, lip: Vec3::new(0.0, -0.0115, 0.0780), mouth: Vec3::new(0.004, -0.030, 0.082) },
    habits: Habits { flex: 1.0, bend: 1.0, fore_z: -0.030, hind_z: -0.007, lie: [0.118, 0.118], sleep: [0.092, 0.088], sit: 0.080, stride: 1.0, neck: 0.0, sphinx: false, curl_up: 1.0 },
});
pub static DOG: LazyLock<Plan> = LazyLock::new(crate::dog::plan);
