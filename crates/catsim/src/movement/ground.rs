use super::{GRAVITY, Motion, MoveEvent, Step, TICK, find_ledge};
use crate::collision::{Collision, ShapeKind};
use crate::math::{atan2, cos, ease, exp, heading, hypot, wrap_angle};
use crate::species::Body;

/// A knocked-out body slides to a halt and drops to the ground.
pub(super) fn lie(m: &mut Motion, world: &Collision, body: &Body) {
    let drag = exp(-5.0 * TICK);
    m.vx *= drag;
    m.vz *= drag;
    m.vy -= GRAVITY * TICK;
    let floor = world.ground(m.x, m.z, m.y + body.step).y;
    m.y += m.vy * TICK;
    if m.y <= floor {
        m.y = floor;
        m.vy = 0.0;
    }
    m.slide(m.vx * TICK, m.vz * TICK, body, world, body.step);
    m.speed = 0.0;
}

impl Step<'_> {
    pub(super) fn on_foot(&mut self, m: &mut Motion) {
        let running =
            self.steer.sprint && self.push.amount > 0.3 && m.stamina > 0.02 && !self.steer.crouch;
        self.change_pace(m, running);
        let (fx, fz) = self.keep_off_edges(m);

        m.vx = fx * m.speed;
        m.vz = fz * m.speed;
        m.vy = 0.0;
        let before = m.speed;
        if let Some(wall) = m.slide(
            m.vx * TICK,
            m.vz * TICK,
            self.body,
            self.world,
            self.body.step,
        ) {
            let into = -(fx * wall.nx + fz * wall.nz);
            if into > 0.5 {
                if before > 3.0 {
                    self.events.push(MoveEvent::Bump {
                        shape: wall.shape,
                        speed: before * into,
                    });
                }
                m.speed = m.speed.min(before * (1.0 - into) + 0.25);
            }
        }
        let floor = self.world.ground(m.x, m.z, m.y + self.body.step).y;
        if floor < m.y - 0.3 {
            m.take_off();
            m.vy = 0.0;
            m.roll = 0.0;
        } else {
            if floor < m.y - 0.02 && before > 0.1 {
                m.vy = -0.1;
            }
            m.y = floor;
        }

        // Coil, then spring.
        if self.steer.jump {
            m.held = true;
            m.charge = (m.charge + TICK / 0.42).min(1.0);
        } else if m.held {
            self.leap(m);
        }
    }

    fn change_pace(&self, m: &mut Motion, running: bool) {
        let (push, body) = (&self.push, self.body);
        let recovery = if running {
            -0.075 * self.fitness.tiring
        } else if push.amount > 0.1 {
            0.09
        } else {
            0.17
        };
        m.stamina = (m.stamina + recovery * TICK).clamp(0.0, 1.0);
        if push.amount <= 0.05 {
            m.speed = (m.speed - 15.0 * TICK).max(0.0);
            return;
        }
        let pace = if self.steer.crouch {
            body.stalk * if self.steer.sprint { 1.8 } else { 1.0 }
        } else if running {
            body.sprint
        } else {
            body.walk * push.amount
        };
        let coiled = if m.charge > 0.0 { 0.35 } else { 1.0 };
        let water = 1.0 - 0.6 * self.world.terrain.wading(m.x, m.z);
        let want = pace * self.fitness.speed * coiled * water;

        // The faster it goes, the wider it turns.
        let diff = wrap_angle(atan2(push.x, push.z) - m.yaw);
        let rate = if m.speed < 0.6 {
            9.0
        } else if m.speed < 3.0 {
            7.5
        } else {
            4.6
        };
        m.yaw = wrap_angle(m.yaw + (diff * 9.0).clamp(-rate, rate) * TICK);
        let ahead = if diff.abs() > 1.4 {
            0.12
        } else {
            0.35 + 0.65 * cos(diff).max(0.0)
        };
        let gain = if running { 15.0 } else { 9.0 };
        m.speed += (want * ahead - m.speed).clamp(-26.0 * TICK, gain * TICK);
    }

    /// A cat that is not sprinting will not walk off an edge; it follows it. Returns the direction to go.
    fn keep_off_edges(&self, m: &mut Motion) -> (f64, f64) {
        const AHEAD: f64 = 0.09;
        let (fx, fz) = heading(m.yaw);
        let world = self.world;
        let reach = m.y + self.body.step;
        let floor = |dx: f64, dz: f64| world.ground(m.x + dx * AHEAD, m.z + dz * AHEAD, reach);
        let cautious = m.speed > 0.05 && m.speed < 3.2;
        if !cautious || floor(fx, fz).y >= m.y - 0.42 {
            return (fx, fz);
        }
        if let Some(id) = floor(0.0, 0.0).shape
            && let shape = &world.shapes[id as usize]
            && shape.kind == ShapeKind::Box
        {
            let (ax, az) = if shape.half_x > shape.half_z {
                (shape.cos, -shape.sin)
            } else {
                (shape.sin, shape.cos)
            };
            let along = fx * ax + fz * az;
            let side = if along < 0.0 { -1.0 } else { 1.0 };
            if along.abs() > 0.3 && floor(ax * side, az * side).y > m.y - 0.3 {
                let (fx, fz) = (ax * along, az * along);
                if shape.half_x.min(shape.half_z) < 0.16 {
                    m.yaw =
                        wrap_angle(m.yaw + wrap_angle(atan2(fx, fz) - m.yaw) * ease(14.0, TICK));
                }
                return (fx, fz);
            }
        }
        m.speed *= 0.8;
        (0.0, 0.0)
    }

    fn leap(&mut self, m: &mut Motion) {
        let charge = std::mem::take(&mut m.charge);
        m.held = false;
        let steering = self.push.amount > 0.1;
        let (dx, dz) = if steering {
            (self.push.x, self.push.z)
        } else {
            heading(m.yaw)
        };
        let body = self.body;
        let up = (body.hop + (body.leap - body.hop) * (charge * 1.15).min(1.0)) * self.fitness.jump;
        let far = 1.7 + charge * 1.6 + m.speed * 0.12;
        if let Some(ledge) = find_ledge(self.world, m, (dx, dz), up, far) {
            // A throw that peaks just above the ledge and comes down on it.
            let rise = ledge.y - m.y;
            let apex = rise.max(0.0) + 0.13 + (0.12 - rise.abs()).max(0.0) * 0.8;
            m.vy = (2.0 * GRAVITY * apex).sqrt();
            let time = m.vy / GRAVITY + (2.0 * (apex - rise) / GRAVITY).sqrt();
            let (lx, lz) = (ledge.x - m.x, ledge.z - m.z);
            let far = hypot(lx, lz);
            m.vx = lx / far * (far / time);
            m.vz = lz / far * (far / time);
            m.yaw = atan2(lx, lz);
            m.hold = time;
        } else {
            m.vy = (3.1 + charge * 2.1) * self.fitness.jump.sqrt();
            let speed = m.speed.max(if steering { 1.4 + charge * 2.4 } else { 0.0 });
            m.vx = dx * speed;
            m.vz = dz * speed;
            m.hold = 0.0;
        }
        m.y += 0.02;
        m.take_off();
        m.roll = 0.0;
        m.stamina = (m.stamina - 0.03 - charge * 0.03).max(0.0);
        self.events.push(MoveEvent::Jump { speed: m.vy });
    }
}
