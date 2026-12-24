use super::{GRAVITY, Mode, Motion, MoveEvent, Step, TICK};
use crate::collision::{Contact, ShapeKind};
use crate::math::{atan2, ease, hypot, sign, wrap_angle};

const FASTEST_FALL: f64 = 24.0;
const FASTEST_DRIFT: f64 = 9.5;

impl Step<'_> {
    pub(super) fn in_air(&mut self, m: &mut Motion) {
        m.air += TICK;
        m.charge = 0.0;
        m.held = false;
        m.stamina = (m.stamina + 0.03 * TICK).min(1.0);
        m.vy = (m.vy - GRAVITY * TICK).max(-FASTEST_FALL);
        // The righting reflex takes roughly a third of a second from fully upside down.
        if m.air > 0.06 {
            m.roll -= sign(m.roll) * m.roll.abs().min(8.5 * TICK);
        }
        if self.push.amount > 0.1 && m.air > m.hold {
            m.vx += self.push.x * 3.4 * TICK;
            m.vz += self.push.z * 3.4 * TICK;
        }
        let drift = hypot(m.vx, m.vz);
        if drift > FASTEST_DRIFT {
            m.vx *= FASTEST_DRIFT / drift;
            m.vz *= FASTEST_DRIFT / drift;
        }
        if drift > 0.6 && m.roll == 0.0 {
            m.yaw = wrap_angle(m.yaw + wrap_angle(atan2(m.vx, m.vz) - m.yaw) * ease(6.0, TICK));
        }
        if m.vy > 0.0 {
            let ceiling = self.world.ceiling(m.x, m.z, m.y + 0.1);
            if m.y + self.body.height + m.vy * TICK > ceiling {
                m.vy = 0.0;
            }
        }
        let from = m.y;
        m.y += m.vy * TICK;
        if let Some(wall) = m.slide(m.vx * TICK, m.vz * TICK, self.body, self.world, 0.05)
            && self.meet_wall(m, wall)
        {
            return;
        }

        let floor = self.world.ground(m.x, m.z, from.max(m.y) + 0.05);
        if m.vy <= 0.0 && m.y <= floor.y {
            let (speed, roll) = (-m.vy, m.roll.abs());
            m.y = floor.y;
            m.mode = Mode::Ground;
            m.speed = hypot(m.vx, m.vz) * if speed > 6.0 { 0.5 } else { 0.92 };
            m.vy = 0.0;
            m.roll = 0.0;
            m.hold = 0.0;
            self.events.push(MoveEvent::Land {
                speed,
                roll,
                shape: floor.shape,
            });
        }
    }

    /// Grabs hold (true) or bounces off (false).
    fn meet_wall(&mut self, m: &mut Motion, mut wall: Contact) -> bool {
        let grip_of =
            |c: &Contact| self.world.shapes[c.shape as usize].material.grip() * self.body.claws;
        // Claws go for the best hold in reach: the pipe or ivy, not the brick behind it.
        if grip_of(&wall) < 0.8 {
            let reach = (m.y + 0.05, m.y + self.body.height);
            let better = self
                .world
                .overlap_gripping(m.x, m.z, reach, self.body.radius + 0.09, 0.8);
            wall = better.unwrap_or(wall);
        }
        let shape = &self.world.shapes[wall.shape as usize];
        let grip = grip_of(&wall);
        let into = -(self.push.x * wall.nx + self.push.z * wall.nz);
        let speed = -(m.vx * wall.nx + m.vz * wall.nz);
        let wants_to = into > 0.35 || (self.push.amount < 0.1 && speed > 0.8);
        let able =
            m.roll == 0.0 && grip > 0.0 && m.stamina > 0.08 && shape.kind != ShapeKind::Gable;
        let in_reach = m.y + 0.12 < shape.top && m.y > self.world.terrain.floor(m.x, m.z) + 0.08;
        if wants_to && able && in_reach {
            m.mode = Mode::Climb;
            m.shape = Some(shape.id);
            m.nx = wall.nx;
            m.nz = wall.nz;
            m.vx = 0.0;
            m.vz = 0.0;
            m.vy = m.vy.max(0.0) * grip;
            m.y += 0.12;
            m.hug(shape);
            m.air = 0.0;
            self.events.push(MoveEvent::Grab);
            return true;
        }
        // On the way up over an edge the push forward is kept, or a cat would never get past a thin fence.
        let peak = m.y + m.vy * m.vy / (2.0 * GRAVITY);
        // So is a hop from right in front of it, which has hardly any push to begin with.
        let hops_up = speed < 0.7 && peak > shape.top;
        let clears = m.vy > 0.0 && m.air < m.hold && (m.y + 0.2 > shape.top || hops_up);
        if speed > 0.0 && !clears {
            m.vx += wall.nx * speed;
            m.vz += wall.nz * speed;
            if speed > 3.2 {
                self.events.push(MoveEvent::Bump {
                    shape: shape.id,
                    speed,
                });
            }
        }
        false
    }
}
