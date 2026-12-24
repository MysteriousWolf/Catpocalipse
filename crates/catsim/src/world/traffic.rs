use super::{GameEvent, SoundKind, World};
use crate::cat::Role;
use crate::math::{PI, Rng, wrap_angle};
use crate::movement::{Mode, TICK};
use crate::town::{Grid, PITCH};
use serde::{Deserialize, Serialize};

/// The way a road runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Axis {
    X,
    Z,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Car {
    pub id: u32,
    pub x: f64,
    pub z: f64,
    pub yaw: f64,
    pub speed: f64,
    axis: Axis,
    /// 1 or -1 along the axis.
    dir: f64,
    /// Crossings to pass before it turns.
    pass: i32,
    /// Which paint, 0..=7.
    pub color: i32,
}

/// Cars keep this far to one side of the middle of the road.
const LANE: f64 = -1.35;
const CRUISE: f64 = 8.5;

/// Roads are one-way, alternating, with the outer ones circling the town.
fn direction(axis: Axis, line: usize, last: usize) -> f64 {
    let first = if axis == Axis::Z { -1.0 } else { 1.0 };
    if line == last || line % 2 == 1 {
        -first
    } else {
        first
    }
}

/// Number of the last road that runs along an axis.
fn last_line(grid: Grid, axis: Axis) -> usize {
    if axis == Axis::Z {
        grid.columns
    } else {
        grid.rows
    }
}

impl Car {
    pub(super) fn new(id: u32, grid: Grid, rng: &mut Rng) -> Self {
        let axis = if id % 2 == 1 { Axis::X } else { Axis::Z };
        let last = last_line(grid, axis);
        let line = rng.int(0, last as i32) as usize;
        let dir = direction(axis, line, last);
        let (length, across) = if axis == Axis::X {
            (grid.edge_x(), grid.edge_z())
        } else {
            (grid.edge_z(), grid.edge_x())
        };
        let along = rng.range(-length + 8.0, length - 8.0);
        let lane = line as f64 * PITCH - across + LANE;
        let (x, z) = if axis == Axis::X {
            (along, lane)
        } else {
            (lane, along)
        };
        let mut car = Self {
            id,
            x,
            z,
            yaw: 0.0,
            speed: 6.0,
            axis,
            dir,
            pass: rng.int(0, 2),
            color: rng.int(0, 7),
        };
        car.yaw = car.course();
        car
    }

    fn course(&self) -> f64 {
        match self.axis {
            Axis::X => self.dir * PI / 2.0,
            Axis::Z if self.dir > 0.0 => 0.0,
            Axis::Z => PI,
        }
    }
    fn forward(&self) -> (f64, f64) {
        if self.axis == Axis::X {
            (self.dir, 0.0)
        } else {
            (0.0, self.dir)
        }
    }
    /// How far a point is ahead, and how far to the side.
    fn relative(&self, x: f64, z: f64) -> (f64, f64) {
        let ((fx, fz), dx, dz) = (self.forward(), x - self.x, z - self.z);
        (dx * fx + dz * fz, (dx * fz - dz * fx).abs())
    }
    fn along(&mut self) -> &mut f64 {
        if self.axis == Axis::X {
            &mut self.x
        } else {
            &mut self.z
        }
    }

    /// Drives on for a tick at close to `want` m/s, turning at crossings.
    fn drive(&mut self, mut want: f64, grid: Grid, rng: &mut Rng) {
        let cross = if self.axis == Axis::X {
            Axis::Z
        } else {
            Axis::X
        };
        let last = last_line(grid, cross) as f64;
        let edge = last * PITCH / 2.0;
        let from = *self.along();
        let u = (from - LANE + edge) / PITCH;
        let next = if self.dir > 0.0 {
            (u - 1e-6).ceil()
        } else {
            (u + 1e-6).floor()
        };
        let crossing = next * PITCH - edge + LANE;
        if (crossing - from).abs() < 7.0 {
            want = want.min(4.2);
        }
        self.speed = (self.speed + (want - self.speed).clamp(-14.0 * TICK, 3.2 * TICK)).max(0.0);
        let to = from + self.dir * self.speed * TICK;
        *self.along() = to;
        let passed = (from - crossing) * (to - crossing) <= 0.0 && from != crossing;
        if passed && (0.0..=last).contains(&next) {
            self.reach_crossing(next as usize, crossing, cross, grid, rng);
        }
        let turn = wrap_angle(self.course() - self.yaw).clamp(-1.0, 1.0);
        self.yaw = wrap_angle(self.yaw + turn * (TICK * 5.0).min(1.0));
    }

    fn reach_crossing(
        &mut self,
        line: usize,
        crossing: f64,
        cross: Axis,
        grid: Grid,
        rng: &mut Rng,
    ) {
        let last = last_line(grid, cross);
        let at_edge = if self.dir > 0.0 {
            line == last
        } else {
            line == 0
        };
        if !at_edge {
            self.pass -= 1;
            if self.pass >= 0 {
                return;
            }
        }
        // The road it is on, seen from the crossing road: is there any of that left to drive?
        let dir = direction(cross, line, last);
        let own_last = last_line(grid, self.axis);
        let across = if self.axis == Axis::X { self.z } else { self.x };
        let here = ((across - LANE) / PITCH + own_last as f64 / 2.0).round();
        let leads_on = if dir > 0.0 {
            here < own_last as f64
        } else {
            here > 0.0
        };
        if leads_on || at_edge {
            *self.along() = crossing;
            self.axis = cross;
            self.dir = dir;
            self.pass = rng.int(0, 3);
        }
    }
}

impl World {
    pub(super) fn step_traffic(&mut self) {
        for k in 0..self.traffic.len() {
            let mut want = self.keep_distance(k);
            let mut car = self.traffic[k];
            for i in 0..self.cats.len() {
                let cat = &self.cats[i];
                if cat.motion.y > 1.2 {
                    continue;
                }
                let (ahead, aside) = car.relative(cat.motion.x, cat.motion.z);
                if aside < 1.25 && ahead > 0.0 && ahead < 9.5 {
                    if want > 2.0 && cat.role == Role::Player && self.rng.chance(TICK * 4.0) {
                        let at = [car.x, 0.0, car.z];
                        self.events.push(GameEvent::Sound {
                            sound: SoundKind::Honk,
                            id: car.id,
                            at,
                            v: 1.0,
                        });
                    }
                    want = if ahead < 5.0 { 0.0 } else { 3.0 };
                }
                let ducked = cat.motion.crouch > 0.6 && aside < 0.6;
                let touching = aside < 0.98 && ahead.abs() < 2.15 && car.speed > 1.6;
                if touching && !ducked && !cat.is_down() && cat.safe_from_cars_until < self.tick {
                    self.run_over(i, &car);
                }
            }
            car.drive(want, self.town.grid, &mut self.rng);
            self.traffic[k] = car;
        }
    }

    /// The speed at which a car stays clear of the others.
    fn keep_distance(&self, k: usize) -> f64 {
        let car = &self.traffic[k];
        let mut want = CRUISE;
        for (o, other) in self.traffic.iter().enumerate() {
            let (ahead, aside) = car.relative(other.x, other.z);
            if o == k || ahead <= 0.0 {
                continue;
            }
            if ahead < 9.0 && aside < 2.0 {
                want = want.min(if ahead > 6.0 { 3.0 } else { 0.0 });
            } else if ahead < 8.0 && aside < 6.0 && other.axis != car.axis && other.id < car.id {
                want = 1.0;
            }
        }
        want
    }

    fn run_over(&mut self, i: usize, car: &Car) {
        self.cats[i].safe_from_cars_until = self.tick + 60;
        self.hurt(i, car.speed * 6.5, None);
        let steady = self.uses(i, crate::ability::AbilityKind::Unshakable);
        let cat = &mut self.cats[i];
        let (fx, fz) = car.forward();
        let m = &mut cat.motion;
        if cat.health > 0.0 && !steady {
            m.mode = Mode::Air;
            m.air = 0.0;
            m.hold = 2.0;
            m.roll = 3.0;
        }
        if !steady {
            m.vx = fx * car.speed * 0.7;
            m.vy = 2.6;
            m.vz = fz * car.speed * 0.7;
            m.y += 0.05;
        }
        self.events.push(GameEvent::Hit {
            id: cat.id,
            by: None,
            at: [m.x, m.y + 0.2, m.z],
            v: 30.0,
        });
    }
}
