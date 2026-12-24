//! Dogs, from both ends of the lead.
//!
//! What a dog does about cats follows from its own [`grit`](crate::cat::Cat::grit): timid ones run from
//! cats, easygoing ones bark and love a race, fierce ones mean it. Whether a cat is scared depends on
//! both: it compares the dog's grit with its own.

use super::Interest;
use super::travel::Gait;
use crate::cat::{Act, Cat, Posture};
use crate::math::{Point, atan2, dist2, heading, wrap_angle};
use crate::movement::{Steer, TICK};
use crate::world::{SoundKind, World};

/// Dogs with less grit than this are afraid of cats.
pub const TIMID: f64 = 0.35;
/// Dogs with more than this chase cats off, and bite.
pub const FIERCE: f64 = 0.6;

/// How far a dog's idea of its yard reaches from the middle of it.
const YARD: f64 = 8.0;
/// No chase goes farther from the yard than this.
const LEASH: f64 = 38.0;
/// A cat this much higher up is out of a dog's reach.
const OUT_OF_REACH: f64 = 0.95;
/// Seconds before a dog that gave up can be bothered again.
const BORED: f64 = 14.0;
/// Speed at which a cat looks like fun to run after.
const RUNNER: f64 = 4.0;

impl Cat {
    pub fn is_timid_dog(&self) -> bool {
        self.is_dog() && self.grit() < TIMID
    }
    pub fn is_fierce_dog(&self) -> bool {
        self.is_dog() && self.grit() > FIERCE
    }
    /// How much a dog frightens this cat: above zero when it has less grit than the dog.
    pub fn dread_of(&self, dog: &Self) -> f64 {
        dog.grit() - self.grit()
    }
    fn above(&self, other: &Self) -> f64 {
        self.motion.y - other.motion.y
    }
}

impl World {
    // ------------------------------------------------------------ the dog

    pub(super) fn think_as_dog(&mut self, i: usize) {
        let dog = &self.cats[i];
        let drives = &dog.mind.drives;
        if drives.alarm.is_some() || drives.foe.is_some() {
            return;
        }
        let yard = drives.post.unwrap_or(dog.motion_point());
        let near_yard = |c: &Cat| c.distance_to(yard.x, yard.z) < YARD;
        let (timid, fierce) = (dog.is_timid_dog(), dog.is_fierce_dog());
        let noticed = dog.mind.percepts.iter().filter_map(|p| {
            let c = self.cat(p.subject)?;
            let matters = p.distance < 4.5 || (!timid && near_yard(c));
            (!c.is_dog() && !c.is_down() && !c.truce && matters).then_some((p.subject, p.distance))
        });
        let Some((cat, d)) = noticed.min_by(|a, b| a.1.total_cmp(&b.1)) else {
            if dog.distance_to(yard.x, yard.z) > YARD && drives.errand.is_none() {
                self.send_to(i, yard, 40.0);
            }
            return;
        };
        if timid {
            self.shy_from(i, cat);
            return;
        }
        let Some(c) = self.index_of(cat) else { return };
        let runs = self.cats[c].motion.speed > RUNNER;
        let trespasses = near_yard(&self.cats[c]);
        let dog = &mut self.cats[i];
        let grit = dog.grit();
        let keen = dog.mind.patience >= 0.0;
        dog.mind.take_interest(cat, 2.5);
        dog.look = Some(cat);
        dog.posture = Posture::Stand;
        let haste = if runs { 2.0 } else { 1.0 };
        dog.feelings.anger = (dog.feelings.anger + (0.03 + 0.1 * grit) * haste).min(1.0);
        let fed_up = fierce && trespasses && dog.feelings.anger > 0.95;
        let fancies_a_race = runs && d < 7.0 && dog.traits.personality.spontaneous > 0.4;
        if keen && (fed_up || fancies_a_race) {
            self.give_chase(i, cat);
        } else if self.rng.chance(0.12 + 0.2 * self.cats[i].feelings.anger) {
            self.bark(i);
        }
    }

    fn give_chase(&mut self, i: usize, cat: u32) {
        let dog = &mut self.cats[i];
        dog.mind.turn_on(cat);
        let t = &dog.traits;
        dog.mind.patience = 4.0 + 5.0 * dog.grit() + 4.0 * t.energy;
        self.bark(i);
    }

    /// Stops the chase and trots home.
    pub(super) fn lose_interest(&mut self, i: usize) {
        let dog = &mut self.cats[i];
        dog.mind.patience = -BORED;
        dog.mind.drives.foe = None;
        dog.look = None;
        dog.feelings.anger = 0.0;
        let yard = dog.mind.drives.post.unwrap_or(dog.motion_point());
        self.send_to(i, yard, 40.0);
    }

    /// Yelps and runs from a cat: home if that is away from it, else anywhere else.
    fn shy_from(&mut self, i: usize, cat: u32) {
        let Some(c) = self.index_of(cat) else { return };
        let from = self.cats[c].motion_point();
        let dog = &mut self.cats[i];
        let here = dog.motion_point();
        dog.feelings.fear = 1.0;
        let away = heading(atan2(here.x - from.x, here.z - from.z));
        let far = |p: Point| dist2(p.x, p.z, from.x, from.z);
        let yard = dog.mind.drives.post.filter(|&y| far(y) > 36.0);
        let goal = yard.unwrap_or(Point {
            x: here.x + away.0 * 9.0,
            z: here.z + away.1 * 9.0,
        });
        self.flee_to(i, goal, 3.5);
        self.sound(SoundKind::Whine, i, 1.0);
    }

    /// Barks, unless busy. Cats with less nerve take fright.
    pub(super) fn bark(&mut self, i: usize) {
        if self.cats[i].action.is_some() {
            return;
        }
        self.cats[i].begin(Act::Bark, 0.45);
        self.sound(SoundKind::Bark, i, self.cats[i].feelings.anger);
        for o in 0..self.cats.len() {
            let (dog, cat) = (&self.cats[i], &self.cats[o]);
            let dread = cat.dread_of(dog);
            if cat.is_dog() || cat.is_down() || dread < 0.0 || cat.distance(dog) > 9.0 {
                continue;
            }
            let cat = &mut self.cats[o];
            if cat.posture == Posture::Sleep {
                cat.posture = Posture::Stand;
            }
            cat.feelings.fear = cat.feelings.fear.max((0.2 + dread).min(0.8));
        }
    }

    /// Stands its ground and barks at whoever it noticed.
    pub(super) fn warn(&mut self, i: usize, steer: &mut Steer) {
        let Some(Interest { subject, left }) = self.cats[i].mind.drives.interest else {
            return;
        };
        let target = self.index_of(subject).filter(|_| left > 0.0);
        let Some(o) = target else {
            let dog = &mut self.cats[i];
            dog.mind.drives.interest = None;
            dog.look = None;
            return;
        };
        let to = self.cats[o].motion_point();
        self.cats[i].mind.drives.interest = Some(Interest {
            subject,
            left: left - TICK,
        });
        self.face(i, steer, to);
    }

    pub(super) fn chase(&mut self, i: usize, steer: &mut Steer) {
        let dog = &self.cats[i];
        let target = dog.mind.drives.foe.and_then(|f| self.index_of(f));
        let yard = dog.mind.drives.post.unwrap_or(dog.motion_point());
        let target = target.filter(|&f| {
            let c = &self.cats[f];
            !c.is_down() && dog.distance(c) < 25.0 && c.distance_to(yard.x, yard.z) < LEASH
        });
        let Some(f) = target else {
            self.lose_interest(i);
            return;
        };
        let cat = &self.cats[f];
        let (id, to) = (cat.id, cat.motion.clone());
        let d = dog.distance(cat);
        let too_high = cat.above(dog) > OUT_OF_REACH;
        let senses_it = dog.mind.percepts.iter().any(|p| p.subject == id);
        let gives_up = 1.0 + if too_high { 1.2 } else { 0.0 } + if senses_it { 0.0 } else { 2.0 };
        let fierce = dog.is_fierce_dog();
        let shaken = dog.morale < 0.75 - 0.6 * dog.grit();
        let dog = &mut self.cats[i];
        dog.look = Some(id);
        dog.feelings.anger = 1.0;
        dog.posture = Posture::Stand;
        dog.mind.patience -= TICK * gives_up;
        if shaken {
            // Someone smaller hit back. That was not the plan.
            self.shy_from(i, id);
            self.cats[i].mind.patience = -BORED * 2.0;
            return;
        }
        if dog.mind.patience < 0.0 {
            self.lose_interest(i);
            return;
        }
        let at = Point { x: to.x, z: to.z };
        if too_high && d < 2.2 {
            self.face(i, steer, at);
            if self.rng.chance(TICK * 1.6) {
                self.bark(i);
            }
        } else if d < 0.85 {
            self.face(i, steer, at);
            if !fierce {
                // Caught it. Best day ever.
                self.cats[i].feelings.joy = 1.0;
                self.lose_interest(i);
            } else {
                self.attack(i);
            }
        } else {
            let lead = Point {
                x: to.x + to.vx * 0.15,
                z: to.z + to.vz * 0.15,
            };
            let run = Gait {
                pace: 1.0,
                run: true,
            };
            self.travel(i, steer, lead, run);
            if self.rng.chance(TICK * 0.5) {
                self.bark(i);
            }
        }
    }

    /// A bite makes a point. Two or three are enough for any dog.
    pub(crate) fn made_its_point(&mut self, i: usize) {
        self.cats[i].mind.patience -= 5.0;
    }

    /// A timid dog runs when hit. Any other remembers who did it.
    pub(crate) fn dog_was_hit(&mut self, i: usize, by: usize) {
        let attacker = self.cats[by].id;
        // Claws on the nose impress more than they hurt.
        self.cats[i].morale -= 0.12;
        if self.cats[i].is_timid_dog() {
            self.shy_from(i, attacker);
        } else if self.cats[i].mind.drives.foe != Some(attacker) {
            self.give_chase(i, attacker);
        }
    }

    /// Hissing eats at a dog's nerve. Strong cats are more convincing.
    pub(crate) fn dog_was_hissed_at(&mut self, i: usize, by: usize) {
        let (cat, strength) = (self.cats[by].id, self.cats[by].might());
        if self.cats[i].is_down() {
            return;
        }
        if self.cats[i].is_timid_dog() {
            self.shy_from(i, cat);
        } else {
            let dog = &mut self.cats[i];
            dog.morale -= 0.25 * strength * (1.2 - 0.7 * dog.grit());
        }
    }

    pub(super) fn face(&self, i: usize, steer: &mut Steer, to: Point) {
        let m = &self.cats[i].motion;
        let yaw = atan2(to.x - m.x, to.z - m.z);
        if wrap_angle(yaw - m.yaw).abs() > 0.4 {
            let (s, c) = heading(yaw);
            steer.x = s * 0.15;
            steer.z = c * 0.15;
        }
    }

    // ------------------------------------------------------------ the cat

    /// Gets away from dogs that scare it, and tells those off that do not.
    pub(super) fn mind_the_dog(&mut self, i: usize) {
        let me = &self.cats[i];
        if me.mind.drives.alarm.is_some() {
            return;
        }
        let dogs = me.mind.percepts.iter().filter_map(|p| {
            let k = self.index_of(p.subject)?;
            let dog = &self.cats[k];
            (dog.is_dog() && !dog.is_down()).then_some((k, p.distance))
        });
        let Some((k, d)) = dogs.min_by(|a, b| a.1.total_cmp(&b.1)) else {
            return;
        };
        let dog = &self.cats[k];
        let (dread, chased) = (me.dread_of(dog), dog.is_after(me));
        let safe = me.above(dog) > OUT_OF_REACH;
        let dog_id = dog.id;
        if safe {
            if d < 6.0 {
                let me = &mut self.cats[i];
                me.look = Some(dog_id);
                me.mind.whim = 1.0;
                me.mind.rest = me.mind.rest.max(2.0);
            }
        } else if (chased && dread > -0.1) || (dread > 0.05 && d < 2.0 + 6.0 * dread) {
            self.bolt_from(i, k);
        } else if chased {
            self.cats[i].mind.turn_on(dog_id);
        } else if d < 2.5 && self.rng.chance(0.15) {
            self.cats[i].look = Some(dog_id);
            self.hiss(i);
        }
    }

    /// Runs from a dog: up something if there is anything to climb nearby.
    pub(crate) fn bolt_from(&mut self, i: usize, dog: usize) {
        let from = self.cats[dog].motion_point();
        let here = self.cats[i].motion_point();
        let (dx, dz) = heading(atan2(here.x - from.x, here.z - from.z));
        let goal = self.perch_near(i, from).unwrap_or(Point {
            x: here.x + dx * 14.0,
            z: here.z + dz * 14.0,
        });
        self.flee_to(i, goal, 7.0);
        self.cats[i].feelings.fear = 1.0;
        self.cats[i].look = Some(self.cats[dog].id);
    }

    /// The best thing around that a cat can leap onto and a dog cannot.
    fn perch_near(&self, i: usize, away_from: Point) -> Option<Point> {
        const REACH: f64 = 8.0;
        let me = &self.cats[i];
        let highest = me.kind().body.leap * me.fitness().jump * 0.92;
        let world = &self.town.collision;
        let mut best = None;
        let mut nearest = f64::INFINITY;
        for s in world.near(me.motion.x, me.motion.z, REACH) {
            let floor = world.terrain.height(s.x, s.z);
            let wide = s.half_x.min(s.half_z.max(0.01));
            let height = s.top - floor;
            if wide < 0.2 || s.bottom > floor + 0.15 || !(1.1..highest).contains(&height) {
                continue;
            }
            let free = world
                .overlap(s.x, s.z, (s.top + 0.02, s.top + 0.3), 0.1)
                .is_none();
            let d = me.distance_to(s.x, s.z);
            // Rather a little farther than past the dog.
            let past = (6.0 - crate::math::dist(s.x, s.z, away_from.x, away_from.z)).max(0.0);
            let cost = d + past * 1.5;
            if free && d < REACH && cost < nearest {
                nearest = cost;
                best = Some(Point { x: s.x, z: s.z });
            }
        }
        best
    }

    /// Whether some dog is waiting below.
    pub(super) fn is_treed(&self, i: usize) -> bool {
        let me = &self.cats[i];
        let below = |d: &Cat| d.is_dog() && !d.is_down() && me.above(d) > OUT_OF_REACH;
        me.mind
            .percepts
            .iter()
            .filter(|p| p.distance < 7.0)
            .filter_map(|p| self.cat(p.subject))
            .any(below)
    }
}
