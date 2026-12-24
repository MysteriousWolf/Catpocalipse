use super::{GRAVITY, Mode, Motion, MoveEvent, Step, TICK};
use crate::collision::{Shape, ShapeKind};
use crate::math::{atan2, heading, sign};

impl Step<'_> {
    pub(super) fn on_wall(&mut self, m: &mut Motion) {
        let held = m.shape.and_then(|id| self.world.shapes.get(id as usize));
        let Some(shape) = held.filter(|s| !s.gone) else {
            m.take_off();
            return;
        };
        let grip = shape.material.grip() * self.body.claws;
        let push = &self.push;
        let up = -(push.x * m.nx + push.z * m.nz) * push.amount;
        // Sideways along the wall.
        let (tx, tz) = (-m.nz, m.nx);
        let along = (push.x * tx + push.z * tz) * push.amount;

        let effort = if grip <= 0.8 {
            0.9 * (1.1 - grip)
        } else if up.abs() > 0.1 {
            0.055
        } else {
            0.02
        };
        m.stamina = (m.stamina - effort * TICK).max(0.0);
        let haste = if self.steer.sprint && up > 0.0 {
            1.5
        } else {
            1.0
        };
        let climb = up * self.body.climb * (0.45 + grip * 0.55) * self.fitness.speed * haste;
        m.vy = (m.vy - GRAVITY * TICK * 1.2).max(climb);
        if grip < 0.8 && m.vy < 0.4 {
            m.vy = (m.vy - 2.0 * TICK).max(-1.4);
        }
        if m.stamina <= 0.0 {
            self.events.push(MoveEvent::Slip);
            self.let_go(m, 1.0);
            m.roll = 2.4;
            return;
        }
        if self.steer.jump {
            m.held = true;
            m.charge = (m.charge + TICK / 0.35).min(1.0);
        } else if m.held {
            self.kick_off(m, up, (tx * along, tz * along));
            return;
        }

        m.y += m.vy * TICK;
        let shuffle = along * 0.7;
        if shape.kind == ShapeKind::Cylinder {
            (m.nx, m.nz) = heading(atan2(m.nx, m.nz) - shuffle * TICK / shape.half_x);
            m.vx = 0.0;
            m.vz = 0.0;
        } else {
            m.vx = tx * shuffle;
            m.vz = tz * shuffle;
            m.x += m.vx * TICK;
            m.z += m.vz * TICK;
        }
        if !m.hug(shape) {
            self.let_go(m, 0.6);
            return;
        }
        m.yaw = atan2(-m.nx, -m.nz);
        m.speed = 0.0;

        let (cx, cz) = (m.x + m.nx * 0.08, m.z + m.nz * 0.08);
        m.y = m.y.min(self.world.ceiling(cx, cz, m.y) - 0.2);
        if m.y + 0.13 > shape.top {
            self.haul_over(m, shape.top);
            return;
        }
        let floor = self.world.ground(cx + m.nx * 0.05, cz + m.nz * 0.05, m.y).y;
        if m.y - 0.13 < floor && m.vy <= 0.0 {
            m.x += m.nx * 0.18;
            m.z += m.nz * 0.18;
            m.y = floor;
            m.vy = 0.0;
            m.mode = Mode::Ground;
        }
    }

    /// Jumps away from the wall, or up along it when climbing up.
    fn kick_off(&mut self, m: &mut Motion, up: f64, along: (f64, f64)) {
        let charge = std::mem::take(&mut m.charge);
        m.held = false;
        let climbing = up > 0.3;
        let away = if climbing { 0.4 } else { 2.4 + charge * 1.6 };
        m.vx = m.nx * away + along.0 * 1.5;
        m.vz = m.nz * away + along.1 * 1.5;
        m.vy = if climbing { 3.4 } else { 2.6 + charge };
        m.x += m.nx * (self.body.radius + 0.03);
        m.z += m.nz * (self.body.radius + 0.03);
        m.take_off();
        m.hold = 0.15;
        if !climbing {
            m.yaw = atan2(m.nx, m.nz);
        }
        self.events.push(MoveEvent::Jump { speed: m.vy });
    }

    fn haul_over(&mut self, m: &mut Motion, top: f64) {
        m.take_off();
        m.hold = 0.3;
        m.y = top - 0.14;
        m.vy = 2.55;
        m.vx = -m.nx * 0.55;
        m.vz = -m.nz * 0.55;
        m.x += m.nx * 0.1;
        m.z += m.nz * 0.1;
        self.events.push(MoveEvent::Mantle);
    }

    fn let_go(&self, m: &mut Motion, push: f64) {
        m.take_off();
        m.hold = 0.0;
        m.x += m.nx * (self.body.radius + 0.02);
        m.z += m.nz * (self.body.radius + 0.02);
        m.vx = m.nx * push;
        m.vz = m.nz * push;
        m.vy = m.vy.min(0.0);
        m.y -= 0.1;
    }
}

impl Motion {
    /// Puts a climbing cat onto the face it is holding. False once it has left that face.
    pub(super) fn hug(&mut self, shape: &Shape) -> bool {
        if shape.kind == ShapeKind::Cylinder {
            self.x = shape.x + self.nx * shape.half_x;
            self.z = shape.z + self.nz * shape.half_x;
            return true;
        }
        let (mut lx, mut lz) = shape.local(self.x, self.z);
        let (nx, nz) = shape.turn_in(self.nx, self.nz);
        let on_face = |v: f64, half: f64| v.abs() <= half + 0.05;
        // Keeps the paws clear of the corner. A thin edge has no room for that, so its middle will do.
        let keep_on = |v: f64, half: f64| {
            let room = (half - 0.03).max(0.0);
            v.clamp(-room, room)
        };
        let still_on;
        if nx.abs() > nz.abs() {
            still_on = on_face(lz, shape.half_z);
            lx = sign(nx) * shape.half_x;
            lz = keep_on(lz, shape.half_z);
            (self.nx, self.nz) = shape.turn_out(sign(nx), 0.0);
        } else {
            still_on = on_face(lx, shape.half_x);
            lz = sign(nz) * shape.half_z;
            lx = keep_on(lx, shape.half_x);
            (self.nx, self.nz) = shape.turn_out(0.0, sign(nz));
        }
        let (dx, dz) = shape.turn_out(lx, lz);
        self.x = shape.x + dx;
        self.z = shape.z + dz;
        still_on
    }
}
