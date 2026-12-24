use super::travel::{Gait, walk};
use crate::ability::AbilityKind;
use crate::cat::{Act, Posture};
use crate::math::{PI, Point, atan2, heading, wrap_angle};
use crate::movement::{Steer, TICK};
use crate::world::World;

impl World {
    pub(super) fn fight(&mut self, i: usize, steer: &mut Steer) {
        let Some(f) = self.current_foe(i) else {
            let next = self.nearest_foe(i, 14.0);
            let next = next.filter(|&n| !self.cats[n].is_dog());
            let next = next.map(|n| self.cats[n].id);
            let cat = &mut self.cats[i];
            cat.mind.drives.foe = next;
            if next.is_none() {
                cat.mind.rest = 2.0;
                cat.look = None;
            }
            return;
        };
        if self.cats[i].health < 60.0
            && self.cats[i]
                .ability
                .is_some_and(|a| a.kind == AbilityKind::Unshakable)
        {
            self.use_ability(i);
        }
        let foe = &self.cats[f];
        let (foe_id, to) = (foe.id, foe.motion.clone());
        let cat = &mut self.cats[i];
        cat.look = Some(foe_id);
        cat.feelings.anger = 1.0;
        cat.posture = Posture::Stand;
        let (dx, dz) = (to.x - cat.motion.x, to.z - cat.motion.z);
        let d = cat.distance_to(to.x, to.z);
        let up = to.y - cat.motion.y;
        let yaw = atan2(dx, dz);
        if d > 2.6 {
            let gait = Gait {
                pace: 1.0,
                run: d > 3.5,
            };
            self.travel(i, steer, Point { x: to.x, z: to.z }, gait);
        } else if up > 0.5 {
            // Leap up to it, or back off for a run-up.
            let can_leap = cat.motion.on_ground() && up < cat.kind().body.leap;
            if can_leap && self.rng.chance(TICK * 0.9) {
                cat.motion.yaw = yaw;
                cat.motion.held = true;
                cat.motion.charge = 1.0;
            } else {
                let back = Point {
                    x: cat.motion.x - dx * 0.4,
                    z: cat.motion.z - dz * 0.4,
                };
                self.travel(i, steer, back, walk(0.3));
            }
        } else if d < 0.58 {
            self.trade_blows(i, steer, yaw);
        } else {
            self.circle(i, steer, yaw, d, (to.x + to.vx * 0.2, to.z + to.vz * 0.2));
        }
    }

    /// The foe it is after, as long as that one is worth going after.
    fn current_foe(&self, i: usize) -> Option<usize> {
        let cat = &self.cats[i];
        let f = self.index_of(cat.mind.drives.foe?)?;
        let foe = &self.cats[f];
        (cat.is_hostile_to(foe) && !foe.is_down() && cat.distance(foe) <= 22.0).then_some(f)
    }

    fn trade_blows(&mut self, i: usize, steer: &mut Steer, yaw: f64) {
        let cat = &mut self.cats[i];
        let eager = 0.55 + cat.traits.boldness * 0.6;
        let (dx, dz) = heading(yaw);
        if wrap_angle(yaw - cat.motion.yaw).abs() > 0.5 {
            steer.x = dx * 0.15;
            steer.z = dz * 0.15;
        }
        if cat.cooldown < 0.0 && cat.action.is_none() && self.rng.chance(TICK * 2.6 * eager) {
            self.attack(i);
        } else if cat.health < 45.0 && self.rng.chance(TICK * 0.6) {
            cat.motion.yaw = yaw + PI;
            steer.x = -dx;
            steer.z = -dz;
        }
    }

    /// Circles, feints, closes in or pounces.
    fn circle(&mut self, i: usize, steer: &mut Steer, yaw: f64, d: f64, lead: (f64, f64)) {
        let cat = &mut self.cats[i];
        if self.rng.chance(TICK * 0.5) {
            cat.mind.side = -cat.mind.side;
        }
        let press = if cat.cooldown < 0.0 { 0.75 } else { 0.1 };
        let around = cat.mind.side * 0.42;
        let (s, c) = heading(yaw);
        steer.x = (s * press + c * around) * 0.8;
        steer.z = (c * press - s * around) * 0.8;
        let eager = 0.55 + cat.traits.boldness * 0.6;
        let facing = wrap_angle(yaw - cat.motion.yaw).abs() < 0.5;
        let ready = d > 1.0 && cat.cooldown < 0.0 && facing && cat.motion.on_ground();
        if ready && self.rng.chance(TICK * 0.8 * eager) {
            self.pounce(i, lead, d);
        } else if self.rng.chance(TICK * 0.22) {
            self.hiss(i);
        }
    }

    /// Whether a fighter has had enough.
    pub(super) fn loses_nerve(&mut self, i: usize) -> bool {
        let cat = &self.cats[i];
        // A friend at its side steadies it.
        let friends = self
            .cats
            .iter()
            .filter(|o| o.clan == cat.clan && !o.is_down() && cat.bond_with(o.id) > 0.3);
        let backed_up = friends.into_iter().any(|o| o.distance(cat) < 6.0);
        let shaky = (1.0 - cat.traits.boldness) * if backed_up { 0.25 } else { 0.5 };
        cat.morale < 0.12 || (cat.health < 26.0 && self.rng.chance(shaky))
    }

    /// Runs home, to the leader, or simply away from whoever hurt it most.
    pub(super) fn rout(&mut self, i: usize, leader: Option<usize>) {
        self.count_out(i);
        let cat = &self.cats[i];
        if cat.role == crate::cat::Role::Leader {
            return;
        }
        let here = cat.motion_point();
        let goal = if let Some(l) = leader {
            self.cats[l].motion_point()
        } else {
            let foe = cat.mind.drives.foe.and_then(|f| cat.mind.memory.of(f));
            let from = foe.or(cat.mind.memory.worst()).map(|r| r.place);
            let (dx, dz) = from.map_or((0.0, 1.0), |p| heading(atan2(here.x - p.x, here.z - p.z)));
            Point {
                x: here.x + dx * 18.0,
                z: here.z + dz * 18.0,
            }
        };
        self.flee_to(i, goal, 7.0);
        self.cats[i].feelings.fear = 1.0;
    }

    /// Sends a cat running to a point inside the town.
    pub(crate) fn flee_to(&mut self, i: usize, goal: Point, seconds: f64) {
        let (x, z) = self.town.grid.clamp(goal.x, goal.z, 1.0);
        self.cats[i].posture = Posture::Stand;
        self.cats[i].look = None;
        self.cats[i].mind.run_to(Point { x, z }, seconds);
    }
    /// Sends a cat to a point inside the town.
    pub(crate) fn send_to(&mut self, i: usize, goal: Point, seconds: f64) {
        let (x, z) = self.town.grid.clamp(goal.x, goal.z, 1.0);
        self.cats[i].posture = Posture::Stand;
        self.cats[i].mind.send_to(Point { x, z }, seconds);
    }

    /// Begins grooming.
    pub(super) fn groom(&mut self, i: usize, seconds: f64) {
        self.cats[i].begin(Act::Groom, seconds);
    }
}
