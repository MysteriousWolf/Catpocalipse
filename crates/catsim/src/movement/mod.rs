//! How a body moves: one 60 Hz step at a time, on foot, in the air and on walls.
//!
//! A client can run the same step to predict its own cat, so nothing here may depend on the rest of
//! the world.

mod air;
mod climb;
mod ground;
mod landing;

pub use landing::{Ledge, find_ledge};

use crate::collision::{Collision, Contact};
use crate::math::hypot;
use crate::species::Body;
use serde::{Deserialize, Serialize};

/// Seconds per step.
pub const TICK: f64 = 1.0 / 60.0;
pub const GRAVITY: f64 = 9.81;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Ground,
    Air,
    Climb,
    /// Knocked out.
    Down,
}

/// Everything movement needs, as plain numbers so it can be sent, stored and replayed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Motion {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub vx: f64,
    pub vy: f64,
    pub vz: f64,
    pub yaw: f64,
    pub mode: Mode,
    /// While climbing: the direction away from the wall, and the shape held.
    pub nx: f64,
    pub nz: f64,
    pub shape: Option<u32>,
    /// Speed on foot along the heading.
    pub speed: f64,
    /// 0..1.
    pub stamina: f64,
    /// 0 upright, 1 flat.
    pub crouch: f64,
    /// How far a leap is wound up, 0..1.
    pub charge: f64,
    /// Turn around the long axis while falling. 0 is paws down.
    pub roll: f64,
    /// Time since leaving the ground.
    pub air: f64,
    /// Time in the air before the cat can steer again.
    pub hold: f64,
    /// Jump was held on the last step.
    pub held: bool,
}

impl Motion {
    pub fn new(x: f64, y: f64, z: f64, yaw: f64) -> Self {
        Self {
            x,
            y,
            z,
            yaw,
            nz: 1.0,
            stamina: 1.0,
            ..Self::default()
        }
    }
    pub fn on_ground(&self) -> bool {
        self.mode == Mode::Ground
    }
    pub(crate) fn take_off(&mut self) {
        self.mode = Mode::Air;
        self.air = 0.0;
    }
    /// Top and bottom of the part that bumps into walls.
    fn sides(&self, body: &Body, clearance: f64) -> (f64, f64) {
        let height = if self.crouch > 0.5 {
            body.crouched_height
        } else {
            body.height
        };
        let low = self.y + clearance;
        (low, (self.y + height).max(low + 0.02))
    }

    /// Moves horizontally in short sub-steps and pushes out of walls. Returns the first wall met.
    fn slide(
        &mut self,
        dx: f64,
        dz: f64,
        body: &Body,
        world: &Collision,
        clearance: f64,
    ) -> Option<Contact> {
        let n = (hypot(dx, dz) / 0.05).ceil().max(1.0);
        let sides = self.sides(body, clearance);
        let mut first = None;
        for _ in 0..n as u32 {
            self.x += dx / n;
            self.z += dz / n;
            for _ in 0..3 {
                let Some(wall) = world.overlap(self.x, self.z, sides, body.radius) else {
                    break;
                };
                first = first.or(Some(wall));
                self.x += wall.nx * (wall.depth + 1e-4);
                self.z += wall.nz * (wall.depth + 1e-4);
            }
        }
        first
    }
}

/// Where the cat is told to go. The direction is in world axes, at most 1 long.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Steer {
    pub x: f64,
    pub z: f64,
    pub sprint: bool,
    pub crouch: bool,
    pub jump: bool,
}

/// Steering split into a unit direction and a strength.
struct Push {
    x: f64,
    z: f64,
    amount: f64,
}
impl Push {
    fn new(s: &Steer) -> Self {
        let l = hypot(s.x, s.z);
        let (x, z) = if l > 1e-3 {
            (s.x / l, s.z / l)
        } else {
            (0.0, 0.0)
        };
        Self {
            x,
            z,
            amount: l.min(1.0),
        }
    }
}

/// How wounds, size and the like scale what the body can do.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fitness {
    pub speed: f64,
    pub jump: f64,
    /// How fast sprinting uses up stamina.
    pub tiring: f64,
}
impl Default for Fitness {
    fn default() -> Self {
        Self {
            speed: 1.0,
            jump: 1.0,
            tiring: 1.0,
        }
    }
}

/// Things that happened during a step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MoveEvent {
    Jump {
        speed: f64,
    },
    /// `shape` is what it landed on, `None` for bare ground.
    Land {
        speed: f64,
        roll: f64,
        shape: Option<u32>,
    },
    Bump {
        shape: u32,
        speed: f64,
    },
    Grab,
    Mantle,
    Slip,
}

/// Advances one body by one tick.
pub fn step(
    m: &mut Motion,
    steer: &Steer,
    world: &Collision,
    body: &Body,
    fitness: Fitness,
    events: &mut Vec<MoveEvent>,
) {
    if m.mode == Mode::Down {
        ground::lie(m, world, body);
        return;
    }
    let push = Push::new(steer);
    let crouch = if steer.crouch { 1.0 } else { 0.0 };
    m.crouch += (crouch - m.crouch) * crate::math::ease(10.0, TICK);
    let mut step = Step {
        steer,
        push,
        world,
        body,
        fitness,
        events,
    };
    match m.mode {
        Mode::Ground => step.on_foot(m),
        Mode::Air => step.in_air(m),
        Mode::Climb => step.on_wall(m),
        Mode::Down => {}
    }
}

/// One step's surroundings, shared by the ways of moving.
struct Step<'a> {
    steer: &'a Steer,
    push: Push,
    world: &'a Collision,
    body: &'a Body,
    fitness: Fitness,
    events: &'a mut Vec<MoveEvent>,
}
