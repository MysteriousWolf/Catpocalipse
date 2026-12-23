use super::{GameEvent, SoundKind, World};
use crate::cat::Food;
use crate::math::{Point, atan2, heading};
use crate::movement::TICK;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PreyKind {
    Mouse,
    Bird,
}

impl PreyKind {
    pub(super) fn caught(self) -> (SoundKind, Food) {
        match self {
            Self::Mouse => (SoundKind::Squeak, Food::Mouse),
            Self::Bird => (SoundKind::Flap, Food::Bird),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Prey {
    pub id: u32,
    pub kind: PreyKind,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    pub vx: f64,
    pub vy: f64,
    pub vz: f64,
    /// Bolting, or for a bird: in the air.
    pub fleeing: bool,
    /// Seconds until it does something else.
    pub(crate) left: f64,
    /// Caught.
    pub gone: bool,
    /// Where it lives.
    pub(crate) home: Point,
}

/// Prey farther than this from every player stands still.
const LIVELY: f64 = 45.0;

/// The cat that worries prey the most, and how near it feels.
struct Threat {
    from: Point,
    felt: f64,
}

impl World {
    pub(super) fn spawn_prey(&mut self) {
        let r = &mut self.rng;
        let (ex, ez) = (self.town.grid.edge_x() - 6.0, self.town.grid.edge_z() - 6.0);
        let mut spot = None;
        for _ in 0..20 {
            let (x, z) = (r.range(-ex, ex), r.range(-ez, ez));
            let free = self
                .town
                .collision
                .overlap(x, z, (0.02, 0.6), 0.3)
                .is_none();
            if free && !self.town.grid.on_road(x, z) {
                spot = Some((x, z));
                break;
            }
        }
        let Some((x, z)) = spot else { return };
        let kind = if r.chance(0.45) {
            PreyKind::Bird
        } else {
            PreyKind::Mouse
        };
        let flock = if kind == PreyKind::Bird {
            r.int(1, 3)
        } else {
            1
        };
        for k in 0..flock {
            let spread = f64::from(k);
            let px = x + self.rng.range(-0.8, 0.8) * spread;
            let pz = z + self.rng.range(-0.8, 0.8) * spread;
            let id = self.new_id();
            self.prey.push(Prey {
                id,
                kind,
                x: px,
                y: self.town.collision.terrain.height(px, pz),
                z: pz,
                yaw: self.rng.range(-3.0, 3.0),
                vx: 0.0,
                vy: 0.0,
                vz: 0.0,
                fleeing: false,
                left: self.rng.range(0.0, 3.0),
                gone: false,
                home: Point { x: px, z: pz },
            });
        }
    }

    pub(super) fn replenish_prey(&mut self, seconds: f64) {
        self.prey_in -= seconds;
        if self.prey_in < 0.0 {
            self.prey_in = 4.0;
            self.prey.retain(|p| !p.gone);
            if self.prey.len() < 30 {
                self.spawn_prey();
            }
        }
    }

    pub(super) fn step_prey(&mut self) {
        for k in 0..self.prey.len() {
            let mut p = self.prey[k];
            if p.gone || !self.player_within(p.x, p.z, LIVELY) {
                continue;
            }
            p.left -= TICK;
            let threat = self.threat_to(&p);
            match p.kind {
                PreyKind::Bird if p.fleeing => self.fly(&mut p),
                PreyKind::Bird => self.peck(&mut p, threat),
                PreyKind::Mouse => self.scurry(&mut p, threat),
            }
            self.prey[k] = p;
        }
    }

    /// A crouching or still cat seems farther away than it is, a running one nearer.
    fn threat_to(&self, p: &Prey) -> Option<Threat> {
        let mut worst: Option<Threat> = None;
        for c in &self.cats {
            let m = &c.motion;
            let caution = if m.crouch > 0.5 {
                2.6
            } else if m.speed < 0.3 {
                1.8
            } else if m.speed > 3.0 {
                0.55
            } else {
                0.9
            };
            let felt = c.distance_to(p.x, p.z) * caution;
            if (m.y - p.y).abs() < 3.0 && worst.as_ref().is_none_or(|w| felt < w.felt) {
                worst = Some(Threat {
                    from: c.motion_point(),
                    felt,
                });
            }
        }
        worst
    }

    fn prey_sound(&mut self, sound: SoundKind, p: &Prey) {
        self.events.push(GameEvent::Sound {
            sound,
            id: p.id,
            at: [p.x, p.y, p.z],
            v: 1.0,
        });
    }

    /// A bird on the ground.
    fn peck(&mut self, p: &mut Prey, threat: Option<Threat>) {
        if let Some(threat) = threat.filter(|t| t.felt < 2.7) {
            p.fleeing = true;
            p.left = self.rng.range(5.0, 9.0);
            p.yaw = atan2(p.x - threat.from.x, p.z - threat.from.z) + self.rng.range(-0.6, 0.6);
            let (dx, dz) = heading(p.yaw);
            p.vx = dx * 4.0;
            p.vz = dz * 4.0;
            p.vy = 4.2;
            self.prey_sound(SoundKind::Flap, p);
        } else if p.left < 0.0 {
            p.left = self.rng.range(0.5, 2.4);
            p.yaw += self.rng.range(-1.2, 1.2);
            p.vx = if self.rng.chance(0.6) { 0.35 } else { 0.0 };
        } else if p.vx > 0.0 {
            let (dx, dz) = heading(p.yaw);
            let (x, z) = (p.x + dx * p.vx * TICK, p.z + dz * p.vx * TICK);
            if self
                .town
                .collision
                .overlap(x, z, (p.y + 0.05, p.y + 0.2), 0.1)
                .is_none()
            {
                p.x = x;
                p.z = z;
                p.y = self.town.collision.terrain.height(x, z);
            }
        }
    }

    /// Circles over its home, then comes down.
    fn fly(&self, p: &mut Prey) {
        let circling = p.left > 1.6;
        let floor = self.town.collision.ground(p.x, p.z, p.y + 1.0).y;
        let climb = if circling { floor + 7.0 - p.y } else { -2.4 };
        p.vy += (climb - p.vy) * TICK * 1.4;
        if circling {
            let (dx, dz) = heading(atan2(p.home.x - p.x, p.home.z - p.z) + 1.2);
            p.vx += (dx * 6.0 - p.vx) * TICK;
            p.vz += (dz * 6.0 - p.vz) * TICK;
        } else {
            p.vx *= 1.0 - TICK;
            p.vz *= 1.0 - TICK;
        }
        p.x += p.vx * TICK;
        p.y += p.vy * TICK;
        p.z += p.vz * TICK;
        p.yaw = atan2(p.vx, p.vz);
        if !circling && p.y <= floor + 0.02 {
            p.y = floor;
            p.fleeing = false;
            p.vx = 0.0;
            p.vy = 0.0;
            p.vz = 0.0;
            p.left = 1.0;
        }
    }

    /// Mice potter about, and bolt.
    fn scurry(&mut self, p: &mut Prey, threat: Option<Threat>) {
        if let Some(threat) = threat.filter(|t| t.felt < 2.1 && !p.fleeing) {
            p.fleeing = true;
            p.left = self.rng.range(1.2, 2.4);
            p.yaw = atan2(p.x - threat.from.x, p.z - threat.from.z) + self.rng.range(-0.7, 0.7);
            if self.rng.chance(0.5) {
                self.prey_sound(SoundKind::Squeak, p);
            }
        }
        if p.left < 0.0 {
            p.fleeing = false;
            p.left = self.rng.range(0.6, 3.0);
            p.yaw += self.rng.range(-1.5, 1.5);
            p.vx = if self.rng.chance(0.55) { 0.5 } else { 0.0 };
        }
        let speed = if p.fleeing { 3.9 } else { p.vx };
        let (dx, dz) = heading(p.yaw);
        let (x, z) = (p.x + dx * speed * TICK, p.z + dz * speed * TICK);
        if self
            .town
            .collision
            .overlap(x, z, (p.y + 0.02, p.y + 0.06), 0.03)
            .is_some()
        {
            p.yaw += self.rng.range(0.8, 2.2) * self.rng.side();
        } else {
            (p.x, p.z) = self.town.grid.clamp(x, z, 0.0);
            p.y = self.town.collision.terrain.height(p.x, p.z);
        }
    }
}
