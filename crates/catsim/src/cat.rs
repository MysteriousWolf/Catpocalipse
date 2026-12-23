//! One animal: its body, its state and its character.

use crate::math::{Point, Rng, dist, lerp, wrap_angle};
use crate::mind::{Mind, Response};
use crate::movement::{Fitness, Mode, Motion};
use crate::species::{Species, SpeciesData};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Player,
    Leader,
    Member,
    Stray,
}

/// Something a cat does with its body that takes a moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Act {
    SwipeLeft,
    SwipeRight,
    Bite,
    Hiss,
    Meow,
    Eat,
    Groom,
    Mark,
    /// Head-bump.
    Rub,
    /// Flinch from a blow.
    Hit,
    Blink,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Action {
    pub kind: Act,
    /// 0..1.
    pub progress: f64,
    /// Seconds from start to finish.
    pub duration: f64,
    /// The blow has already been dealt.
    pub struck: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Posture {
    #[default]
    Stand,
    Sit,
    Loaf,
    Sleep,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Food {
    Fish,
    Scraps,
    Mouse,
    Bird,
}

impl Food {
    pub fn name(self) -> &'static str {
        match self {
            Self::Fish => "fish",
            Self::Scraps => "scraps",
            Self::Mouse => "mouse",
            Self::Bird => "bird",
        }
    }
    /// How much hunger it takes away.
    pub fn filling(self) -> f64 {
        match self {
            Self::Fish => 0.6,
            Self::Bird => 0.5,
            Self::Mouse => 0.4,
            Self::Scraps => 0.28,
        }
    }
}

/// A bare line in the fur, in metres in the cat's own space.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scar {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub w: f64,
}

impl Scar {
    pub const MOST: usize = 4;

    pub(crate) fn random(rng: &mut Rng) -> Self {
        let side = rng.side();
        if rng.chance(0.35) {
            return Self {
                x: side * 0.03,
                y: 0.262,
                z: 0.215,
                w: 0.008,
            };
        }
        Self {
            x: side * 0.045,
            y: rng.range(0.15, 0.2),
            z: rng.range(-0.1, 0.1),
            w: rng.range(0.012, 0.02),
        }
    }
}

/// Stages of a cat's life. Nothing depends on them yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LifeStage {
    /// First year.
    Kitten,
    /// One to six years.
    Young,
    /// Seven to ten years.
    Mature,
    Senior,
}

impl LifeStage {
    pub fn at(years: f64) -> Self {
        if years < 1.0 {
            Self::Kitten
        } else if years < 7.0 {
            Self::Young
        } else if years <= 10.0 {
            Self::Mature
        } else {
            Self::Senior
        }
    }
}

/// The five sides of a cat's personality found by Litchfield et al. (2017), each 0..1.
/// Nothing depends on them yet.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Personality {
    pub skittish: f64,
    pub outgoing: f64,
    pub dominant: f64,
    pub spontaneous: f64,
    pub friendly: f64,
}

impl Default for Personality {
    fn default() -> Self {
        Self {
            skittish: 0.5,
            outgoing: 0.5,
            dominant: 0.5,
            spontaneous: 0.5,
            friendly: 0.5,
        }
    }
}

/// What makes this one different from others of its kind. Plain data, saved with the game.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Traits {
    /// Scales every blow. 1 is average.
    pub strength: f64,
    /// 0..1: how long it stands its ground, how briskly it walks.
    pub boldness: f64,
    #[serde(default)]
    pub personality: Personality,
    /// Personal likes and dislikes, on top of those of its species. Empty by default.
    #[serde(default)]
    pub responses: Vec<Response>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Feelings {
    pub anger: f64,
    pub fear: f64,
    pub joy: f64,
}

/// Where a cat was one tick ago, for smooth drawing between ticks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Pose {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
}

impl Pose {
    pub fn of(m: &Motion) -> Self {
        Self {
            x: m.x,
            y: m.y,
            z: m.z,
            yaw: m.yaw,
        }
    }
    /// The pose a share `t` of the way to `next`.
    pub fn towards(&self, next: &Self, t: f64) -> Self {
        Self {
            x: lerp(self.x, next.x, t),
            y: lerp(self.y, next.y, t),
            z: lerp(self.z, next.z, t),
            yaw: self.yaw + wrap_angle(next.yaw - self.yaw) * t,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Cat {
    pub id: u32,
    pub name: String,
    pub species: Species,
    /// `None` for strays.
    pub clan: Option<u32>,
    pub role: Role,
    /// Decides the coat.
    pub seed: u32,
    pub scale: f64,
    /// Extra thickness in metres.
    pub girth: f64,
    /// Years.
    pub age: f64,
    pub traits: Traits,

    pub motion: Motion,
    pub last_pose: Pose,

    /// 0..100.
    pub health: f64,
    /// Willingness to fight on, 1 at rest.
    pub morale: f64,
    /// 0 full, 1 starving.
    pub hunger: f64,
    /// One per leg, 0..1.
    pub wounds: [f64; 4],
    pub scars: Vec<Scar>,
    pub feelings: Feelings,
    pub posture: Posture,
    /// Cat it is looking at.
    pub look: Option<u32>,
    pub carry: Option<Food>,

    pub action: Option<Action>,
    /// Which blow of a series comes next.
    pub combo: u8,
    /// Seconds until the next attack.
    pub cooldown: f64,
    pub blink_cooldown: f64,
    pub pouncing: bool,
    /// Seconds left knocked out.
    pub down_left: f64,
    /// Did not get up and never will.
    pub lost: bool,
    /// Seconds spent doing nothing.
    pub idle: f64,
    /// Tick until which traffic cannot hit it again.
    pub(crate) safe_from_cars_until: u64,
    /// Tick of its last hiss or meow.
    pub(crate) voiced_at: Option<u64>,
    /// Where it last left its scent in passing.
    pub(crate) trail: Point,

    /// Home block.
    pub home: usize,
    /// Trust in each player, 0..100, sorted by player.
    pub trust: Vec<(u32, f64)>,
    pub mind: Mind,
}

impl Cat {
    pub fn kind(&self) -> &'static SpeciesData {
        self.species.data()
    }
    pub fn life_stage(&self) -> LifeStage {
        LifeStage::at(self.age)
    }
    pub fn is_down(&self) -> bool {
        self.motion.mode == Mode::Down
    }
    pub fn is_stray(&self) -> bool {
        self.clan.is_none()
    }
    pub fn motion_point(&self) -> Point {
        Point {
            x: self.motion.x,
            z: self.motion.z,
        }
    }
    /// Whether it would fight that one: any living cat of another clan, but never a stray.
    pub fn is_hostile_to(&self, other: &Self) -> bool {
        self.clan.is_some()
            && other.clan.is_some()
            && self.clan != other.clan
            && other.health > 0.0
            && !other.lost
    }
    /// Distance on the ground plane.
    pub fn distance(&self, other: &Self) -> f64 {
        self.distance_to(other.motion.x, other.motion.z)
    }
    pub fn distance_to(&self, x: f64, z: f64) -> f64 {
        dist(self.motion.x, self.motion.z, x, z)
    }
    pub fn acting(&self, kind: Act) -> bool {
        self.action.is_some_and(|a| a.kind == kind)
    }
    pub fn trust_in(&self, player: u32) -> f64 {
        self.trust
            .binary_search_by_key(&player, |t| t.0)
            .map_or(0.0, |k| self.trust[k].1)
    }
    pub(crate) fn set_trust(&mut self, player: u32, value: f64) {
        match self.trust.binary_search_by_key(&player, |t| t.0) {
            Ok(k) => self.trust[k].1 = value,
            Err(k) => self.trust.insert(k, (player, value)),
        }
    }

    pub(crate) fn begin(&mut self, kind: Act, duration: f64) {
        self.action = Some(Action {
            kind,
            progress: 0.0,
            duration,
            struck: false,
        });
    }

    /// What wounds, weight and size leave of its speed and leap.
    pub fn fitness(&self) -> Fitness {
        let lame = self.wounds.iter().copied().fold(0.0, f64::max);
        let light = 1.0 - self.girth * 12.0;
        Fitness {
            speed: (1.0 - lame * 0.45) * light * (0.94 + self.scale * 0.06),
            jump: (1.0 - lame * 0.4) * light,
        }
    }
}
