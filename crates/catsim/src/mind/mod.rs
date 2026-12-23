//! How a cat decides what to do.
//!
//! 1. **Senses** ([`senses`]) turn the world into [`Percept`]s a few times per second.
//! 2. **Memory** keeps who was met where, and how dangerous they were.
//! 3. **Drives** are the reasons to act: a foe, an alarm, an errand, someone interesting.
//! 4. **Urges** score every behaviour from needs and moods. The best one that has a reason wins.
//! 5. **Behaviours** ([`behaviours`]) turn the winner into steering.
//!
//! Tastes are data: a species has a table of [`Urge`]s and each cat can add its own [`Response`]s.

pub mod behaviours;
pub mod dogs;
mod fight;
mod memory;
pub mod senses;
mod social;
mod travel;
mod urges;

pub use memory::{Memory, Remembered};
pub use senses::{Percept, Sense};
pub use urges::{Behaviour, CAT_URGES, DOG_URGES, Response, Signal, Signals, Urge};

use crate::math::Point;
use serde::{Deserialize, Serialize};

/// Somewhere to be, and how long it is worth trying.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Trip {
    pub goal: Point,
    pub left: f64,
}

/// Someone worth watching for a while.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Interest {
    pub subject: u32,
    pub left: f64,
}

/// A bout of play. With a mate it is tag: whoever is "it" chases the other.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Play {
    pub mate: Option<u32>,
    pub it: bool,
    pub goal: Point,
    pub left: f64,
}

/// Reasons to act. A behaviour without its reason is not considered.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Drives {
    /// Get away, to here.
    pub alarm: Option<Trip>,
    pub foe: Option<u32>,
    /// Sent somewhere by the clan.
    pub errand: Option<Trip>,
    pub interest: Option<Interest>,
    /// Told to stay here.
    pub post: Option<Point>,
    pub stroll: Option<Trip>,
    /// A dry place.
    pub shelter: Option<Point>,
    pub play: Option<Play>,
    /// A friend whose fur needs seeing to.
    pub friend: Option<Interest>,
}

/// A route being followed.
#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct Route {
    pub points: Vec<Point>,
    pub leg: usize,
    /// Seconds until it is worked out again.
    pub stale_in: f64,
    /// Seconds without getting anywhere.
    pub stuck: f64,
    pub last: Point,
    /// Seconds until the next hop is considered.
    pub hop_in: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct Mind {
    pub behaviour: Behaviour,
    pub drives: Drives,
    pub percepts: Vec<Percept>,
    pub memory: Memory,
    /// 0..1, drawn anew when a rest is over. Low values make it get up and wander.
    pub whim: f64,
    /// Dogs: seconds a chase is still worth it. Below zero: seconds until the next one is, counting up.
    pub(crate) patience: f64,
    /// Seconds of rest left.
    pub(crate) rest: f64,
    /// Seconds until it looks around again.
    pub(crate) think_in: f64,
    /// Seconds until it returns a slow blink.
    pub(crate) blink_back: f64,
    /// Which way it dodges and circles, 1 or -1.
    pub(crate) side: f64,
    pub(crate) route: Route,
}

impl Mind {
    pub(crate) fn new(at: Point, rest: f64, side: f64, think_in: f64) -> Self {
        Self {
            behaviour: Behaviour::Idle,
            drives: Drives::default(),
            percepts: Vec::new(),
            memory: Memory::default(),
            whim: 1.0,
            patience: 0.0,
            rest,
            think_in,
            blink_back: 0.0,
            side,
            route: Route {
                last: at,
                ..Route::default()
            },
        }
    }
    /// Forgets every reason to act except standing orders.
    pub(crate) fn drop_everything(&mut self) {
        self.drives = Drives {
            post: self.drives.post,
            ..Drives::default()
        };
        self.forget_route();
    }
    pub(crate) fn forget_route(&mut self) {
        self.route.points.clear();
        self.route.stale_in = 0.0;
    }
    /// Turns on a foe, and drops lesser business.
    pub(crate) fn turn_on(&mut self, foe: u32) {
        if self.drives.foe != Some(foe) {
            self.drop_everything();
            self.drives.foe = Some(foe);
        }
    }
    /// Runs for it, and drops everything else.
    pub(crate) fn run_to(&mut self, goal: Point, seconds: f64) {
        self.drop_everything();
        self.drives.alarm = Some(Trip {
            goal,
            left: seconds,
        });
    }
    pub(crate) fn send_to(&mut self, goal: Point, seconds: f64) {
        self.drop_everything();
        self.drives.errand = Some(Trip {
            goal,
            left: seconds,
        });
    }
    pub(crate) fn take_interest(&mut self, subject: u32, seconds: f64) {
        self.drives.stroll = None;
        self.drives.interest = Some(Interest {
            subject,
            left: seconds,
        });
    }
}
