use crate::math::{Point, atan2, dist, heading, hypot};
use crate::movement::{Mode, Steer, TICK, find_ledge};
use crate::world::World;

/// How to get somewhere: share of full walking speed, and whether to sprint the long stretches.
#[derive(Clone, Copy)]
pub(super) struct Gait {
    pub pace: f64,
    pub run: bool,
}

pub(super) const fn walk(pace: f64) -> Gait {
    Gait { pace, run: false }
}

impl World {
    /// Steers towards a point, following a route when the way is long and hopping what can be hopped.
    /// True once there.
    pub(super) fn travel(&mut self, i: usize, steer: &mut Steer, goal: Point, gait: Gait) -> bool {
        let (x, z) = (self.cats[i].motion.x, self.cats[i].motion.z);
        let far = dist(x, z, goal.x, goal.z);
        if far < 0.45 {
            return true;
        }
        let next = self.next_waypoint(i, goal, far);
        let mut yaw = atan2(next.x - x, next.z - z);

        let cat = &mut self.cats[i];
        let body = &cat.kind().body;
        let (m, mind) = (&mut cat.motion, &mut cat.mind);
        let route = &mut mind.route;
        let moved = hypot(m.x - route.last.x, m.z - route.last.z);
        route.stuck = if moved < 0.35 * TICK {
            route.stuck + TICK
        } else {
            (route.stuck - TICK * 2.0).max(0.0)
        };
        route.last = Point { x: m.x, z: m.z };
        route.hop_in -= TICK;

        let ahead = heading(yaw);
        if m.on_ground() && route.hop_in < 0.0 {
            let (px, pz) = (m.x + ahead.0 * 0.42, m.z + ahead.1 * 0.42);
            let blocked = self
                .town
                .collision
                .overlap(
                    px,
                    pz,
                    (m.y + body.step + 0.01, m.y + body.height + 0.05),
                    0.09,
                )
                .is_some();
            if blocked || route.stuck > 0.3 {
                if find_ledge(&self.town.collision, m, ahead, body.leap, 2.0).is_some() {
                    m.yaw = yaw;
                    m.held = true;
                    m.charge = 1.0;
                    route.hop_in = 0.9;
                } else {
                    route.hop_in = 0.35;
                    if route.stuck > 0.5 {
                        mind.side = -mind.side;
                        route.stale_in = route.stale_in.min(0.3);
                        route.stuck = 0.0;
                    }
                }
            }
        }
        if route.stuck > 0.15 && route.hop_in < 0.35 {
            yaw += mind.side * 1.15;
        }
        if m.mode == Mode::Climb {
            steer.x = -m.nx;
            steer.z = -m.nz;
            return false;
        }
        let (dx, dz) = heading(yaw);
        steer.x = dx * gait.pace;
        steer.z = dz * gait.pace;
        steer.sprint = gait.run && far > 1.5;
        // Get down from narrow tops instead of balancing forever.
        if m.on_ground()
            && route.hop_in < 0.0
            && m.y > self.town.collision.terrain.floor(m.x, m.z) + 0.3
        {
            m.held = true;
            m.charge = 0.02;
            m.yaw = yaw;
            route.hop_in = 0.8;
        }
        false
    }

    /// The goal itself, or the next corner on the way to it.
    fn next_waypoint(&mut self, i: usize, goal: Point, far: f64) -> Point {
        let Point { x, z } = self.cats[i].motion_point();
        let route = &mut self.cats[i].mind.route;
        route.stale_in -= TICK;
        if route.stale_in < 0.0 {
            route.stale_in = 1.6 + self.rng.unit();
            route.leg = 1;
            let found = if far > 2.5 {
                self.town.nav.path(Point { x, z }, goal, 2600)
            } else {
                None
            };
            route.points = found.unwrap_or_default();
        }
        let last = route.points.len().saturating_sub(1);
        while route.leg < last {
            let p = route.points[route.leg];
            let close = if self.town.nav.is_narrow(p) {
                0.14
            } else {
                0.85
            };
            if dist(p.x, p.z, x, z) >= close {
                break;
            }
            route.leg += 1;
        }
        if route.leg < last {
            route.points[route.leg]
        } else {
            goal
        }
    }
}
