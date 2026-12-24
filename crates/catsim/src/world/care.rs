//! Looking after a body: rain on the fur, ticks from the undergrowth, and grooming to put it right.

use super::{SoundKind, Tone, World};
use crate::cat::{Act, Care, Role};
use crate::deeds::DeedKind;
use crate::math::hypot;
use crate::movement::TICK;
use crate::town::Cover;

/// Chance of a tick per metre walked through each cover, for a cat in average shape.
fn ticks_per_metre(cover: Cover) -> f64 {
    match cover {
        Cover::Bush => 0.011,
        Cover::TallGrass => 0.008,
        _ => 0.0,
    }
}
/// Share of ticks that settle where only a friend can reach.
const ON_THE_NECK: f64 = 0.35;
/// Seconds to get soaked in a downpour, and to dry.
const SOAKS_IN: f64 = 20.0;
const DRIES_IN: f64 = 45.0;
/// A roof higher than this keeps nobody dry.
const ROOF: f64 = 5.0;
/// Ticks between looks at the sky.
const LOOKS_UP_EVERY: u64 = 15;
/// Seconds for a coat to show how its owner lives.
const COAT_FOLLOWS_IN: f64 = 240.0;

impl World {
    pub fn is_sheltered(&self, i: usize) -> bool {
        let m = &self.cats[i].motion;
        self.town.collision.ceiling(m.x, m.z, m.y + 0.2) < m.y + ROOF
    }

    /// Everything that happens to a body over time, whoever controls it.
    pub(crate) fn weather_and_wear(&mut self, i: usize) {
        self.step_ability(i);
        let rain = self.weather.rain;
        let cat = &mut self.cats[i];
        cat.slowed = (cat.slowed - TICK).max(0.0);
        cat.gesture = cat
            .gesture
            .map(|(g, left)| (g, left - TICK))
            .filter(|g| g.1 > 0.0);
        let m = &cat.motion;
        if m.y < 0.0 && m.on_ground() {
            let water = self.town.collision.terrain.wading(m.x, m.z);
            cat.wet = (cat.wet + water * TICK * 0.8).min(1.0);
        }
        let turn = (self.tick + u64::from(cat.id)).is_multiple_of(LOOKS_UP_EVERY);
        if turn && (rain > 0.0 || cat.wet > 0.0) {
            let seconds = TICK * LOOKS_UP_EVERY as f64;
            let change = if rain > 0.05 && !self.is_sheltered(i) {
                rain * seconds / SOAKS_IN
            } else {
                -seconds / DRIES_IN
            };
            let cat = &mut self.cats[i];
            cat.wet = (cat.wet + change).clamp(0.0, 1.0);
        }
        let cat = &mut self.cats[i];
        if cat.is_dog() {
            return;
        }
        let worn = f64::from(cat.care.all_ticks()) * 0.1 + (cat.hunger - 0.5).max(0.0) * 0.6;
        let fit = (1.0 - worn).clamp(0.0, 1.0);
        cat.care.coat += (fit - cat.care.coat) * TICK / COAT_FOLLOWS_IN;
        self.brush_past(i);
    }

    /// Pushing through growth can pick up a tick. Living well keeps them off.
    fn brush_past(&mut self, i: usize) {
        let cat = &self.cats[i];
        let m = &cat.motion;
        if !m.on_ground() || m.speed < 0.05 || cat.care.all_ticks() >= Care::MOST_TICKS {
            return;
        }
        let footing = self.town.footing(m.x, m.z);
        let rate = ticks_per_metre(footing.cover);
        if rate == 0.0 || footing.cat_path {
            return;
        }
        // On top of a hedge is not in it.
        if m.y > self.town.collision.terrain.floor(m.x, m.z) + 0.25 {
            return;
        }
        let metres = hypot(m.vx, m.vz) * TICK;
        let chance = rate * metres * self.tick_risk(i);
        if self.rng.chance(chance) {
            let care = &mut self.cats[i].care;
            if self.rng.chance(ON_THE_NECK) {
                care.neck_ticks += 1;
            } else {
                care.ticks += 1;
            }
            if let Some(p) = self.player_of(self.cats[i].id) {
                let text = "Something in the grass liked you. You have a tick.";
                self.toast(self.players[p].id, text, Tone::Bad);
            }
        }
    }

    /// Scales the chance of a tick: about 0.5 for a well-fed, glossy, respected cat, up to 2 for a wreck.
    pub fn tick_risk(&self, i: usize) -> f64 {
        let cat = &self.cats[i];
        let standing = match (cat.role, self.player_of(cat.id)) {
            (_, Some(p)) => f64::from(self.players[p].respect.min(400)) / 400.0,
            (Role::Leader, _) => 1.0,
            _ => 0.3,
        };
        (0.6 + 0.8 * cat.hunger + 0.6 * (1.0 - cat.care.coat)) * (1.0 - 0.35 * standing)
    }

    /// Now and then something itches. Only a cat at rest gives in to it.
    pub(crate) fn may_scratch(&mut self, i: usize) {
        let cat = &self.cats[i];
        let ticks = f64::from(cat.care.all_ticks());
        let at_rest = cat.motion.on_ground() && cat.motion.speed < 0.1 && cat.action.is_none();
        if ticks > 0.0 && at_rest && self.rng.chance(TICK * 0.03 * ticks) {
            self.cats[i].begin(Act::Scratch, 1.6);
            self.sound(SoundKind::Scratch, i, 1.0);
        }
    }

    /// Finished washing itself: a tick may come off, except where it cannot reach.
    pub(super) fn washed(&mut self, i: usize) {
        let lucky = self.cats[i].care.ticks > 0 && self.rng.chance(0.75);
        let cat = &mut self.cats[i];
        cat.care.coat = (cat.care.coat + 0.1).min(1.0);
        cat.wet = (cat.wet - 0.3).max(0.0);
        if lucky {
            cat.care.ticks -= 1;
            if let Some(p) = self.player_of(self.cats[i].id) {
                let left = self.cats[i].care;
                let text = match (left.ticks, left.neck_ticks) {
                    (0, 0) => "Got it. Clean as a whistle.",
                    (0, _) => "The last one is on your neck. You need a friend for that.",
                    _ => "One tick less.",
                };
                self.toast(self.players[p].id, text, Tone::Good);
            }
        }
    }

    pub(crate) fn begin_grooming(&mut self, i: usize, friend: usize) {
        self.cats[i].tending = Some(self.cats[friend].id);
        self.cats[i].begin(Act::GroomOther, 3.5);
        // It holds still for this.
        let mind = &mut self.cats[friend].mind;
        mind.drives.stroll = None;
        mind.whim = 1.0;
        mind.rest = mind.rest.max(4.5);
        self.sound(SoundKind::Purr, friend, 0.6);
    }

    /// Finished grooming a friend: the neck gets clean, and both like each other better.
    pub(super) fn groomed(&mut self, i: usize) {
        self.cats[i].mind.drives.friend = None;
        self.cats[i].mind.rest = 3.0;
        let friend = self.cats[i].tending.take();
        let Some(o) = friend.and_then(|f| self.index_of(f)) else {
            return;
        };
        if self.cats[i].distance(&self.cats[o]) > 1.6 {
            return;
        }
        let care = &mut self.cats[o].care;
        let before = care.all_ticks();
        // The neck first, then whatever else is in reach.
        for _ in 0..2 {
            if care.neck_ticks > 0 {
                care.neck_ticks -= 1;
            } else {
                care.ticks = care.ticks.saturating_sub(1);
            }
        }
        care.coat = (care.coat + 0.15).min(1.0);
        let picked = before - care.all_ticks();
        let (me, other) = (self.cats[i].id, self.cats[o].id);
        self.cats[i].grow_bond(other, 0.12);
        self.cats[o].grow_bond(me, 0.12);
        self.cats[i].feelings.joy = 1.0;
        self.cats[o].feelings.joy = 1.0;
        if let Some(p) = self.player_of(me) {
            self.partner_was_groomed(p, other);
            self.thank_groomer(p, o, picked);
        } else if let Some(p) = self.player_of(other)
            && picked > 0
        {
            let text = format!("{} got a tick off your neck.", self.cats[i].name);
            self.toast(self.players[p].id, text, Tone::Good);
        }
    }

    /// What a player gets for grooming someone: trust, and the favour returned.
    fn thank_groomer(&mut self, p: usize, o: usize, picked: u8) {
        let (name, at) = (self.cats[o].name.clone(), self.cats[o].motion_point());
        if picked > 0 {
            self.log_deed(p, DeedKind::PickedTicks, at, &name);
            let text = format!("You pulled a tick off {name}. Gross, but {name} is grateful.");
            self.toast(self.players[p].id, text, Tone::Good);
        }
        if self.cats[o].is_stray() {
            self.gain_trust(p, o, if picked > 0 { 35.0 } else { 15.0 });
        }
        if self.cats[o].role != Role::Player {
            self.offer_grooming(o, self.players[p].cat);
        }
    }
}
