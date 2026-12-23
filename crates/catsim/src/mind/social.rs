//! What cats do with time and friends: play, groom each other, and sit out the rain.

use super::travel::{Gait, walk};
use super::{Interest, Play};
use crate::cat::{Act, Cat, Posture, Role};
use crate::math::{Point, dist};
use crate::movement::{Steer, TICK};
use crate::world::World;

/// How far a cat goes for a dry spot.
const DRY_SPOT_WITHIN: f64 = 40.0;
/// As far as a follower strays from its leader for one.
const DRY_SPOT_WITHIN_CLAN: f64 = 12.0;
/// Rain worth running from, and rain light enough to go out again.
const POURING: f64 = 0.25;
const DRIZZLE: f64 = 0.12;

impl World {
    // ------------------------------------------------------------ rain

    /// Looks for shelter when it starts to pour, and forgets about it when it stops.
    pub(super) fn mind_the_rain(&mut self, i: usize, leader: Option<usize>) {
        let cat = &self.cats[i];
        let rain = self.weather.rain;
        if cat.mind.drives.shelter.is_some() {
            let deserted = leader.is_some_and(|l| cat.distance(&self.cats[l]) > 20.0);
            // A follower is back at its leader's side as soon as the rain lets up.
            let duty = leader.is_some() && self.weather.is_easing();
            if rain < DRIZZLE || deserted || duty {
                self.cats[i].mind.drives.shelter = None;
                self.cats[i].mind.rest = 1.0;
            }
            return;
        }
        let nearly_over = leader.is_some() && self.weather.is_easing();
        if rain < POURING || nearly_over || cat.minds_rain() <= 0.0 {
            return;
        }
        let here = cat.motion_point();
        if self.is_sheltered(i) {
            self.cats[i].mind.drives.shelter = Some(here);
            return;
        }
        let within = if leader.is_some() {
            DRY_SPOT_WITHIN_CLAN
        } else {
            DRY_SPOT_WITHIN
        };
        let away = |p: &Point| dist(p.x, p.z, here.x, here.z);
        let spots = self.town.shelters.iter().filter(|p| away(p) < within);
        self.cats[i].mind.drives.shelter =
            spots.min_by(|a, b| away(a).total_cmp(&away(b))).copied();
    }

    /// Runs for the dry spot and sulks there.
    pub(super) fn take_shelter(&mut self, i: usize, steer: &mut Steer) {
        let Some(spot) = self.cats[i].mind.drives.shelter else {
            return;
        };
        let cat = &self.cats[i];
        let d = cat.distance_to(spot.x, spot.z);
        let settled = matches!(cat.posture, Posture::Sit | Posture::Loaf);
        if d > if settled { 0.9 } else { 0.4 } {
            self.cats[i].posture = Posture::Stand;
            let hurry = Gait {
                pace: 1.0,
                run: self.cats[i].minds_rain() > 0.4,
            };
            if !self.travel(i, steer, spot, hurry) {
                return;
            }
        }
        if !settled {
            self.cats[i].posture = if self.cats[i].traits.energy < 0.5 {
                Posture::Loaf
            } else {
                Posture::Sit
            };
            if self.cats[i].wet > 0.3 && self.cats[i].action.is_none() {
                self.groom(i, 5.0);
            }
        }
    }

    // ------------------------------------------------------------ play

    /// Now and then a playful cat has a mad minute, with a friend if one is up for it.
    pub(super) fn feels_like_playing(&mut self, i: usize) -> bool {
        let t = &self.cats[i].traits;
        let playful = t.personality.spontaneous * (0.4 + 0.6 * t.energy);
        let miserable = self.weather.rain * self.cats[i].minds_rain() > 0.1;
        if miserable || !self.rng.chance((playful - 0.2).max(0.0) * 0.6) {
            return false;
        }
        let me = &self.cats[i];
        let mate = self.company(i, 9.0, |o| {
            o.role != Role::Player && o.traits.personality.spontaneous > 0.35
        });
        let mate = mate.map(|m| (m, self.cats[m].id));
        let (id, here) = (me.id, me.motion_point());
        let left = self.rng.range(5.0, 9.0);
        let play = |mate, it| Play {
            mate,
            it,
            goal: here,
            left,
        };
        self.cats[i].mind.drives.play = Some(play(mate.map(|m| m.1), true));
        self.cats[i].mind.forget_route();
        if let Some((m, _)) = mate {
            self.cats[m].mind.drives.play = Some(play(Some(id), false));
            self.cats[m].mind.forget_route();
        }
        true
    }

    /// The nearest friendly cat with nothing better to do.
    fn company(&self, i: usize, within: f64, suits: impl Fn(&Cat) -> bool) -> Option<usize> {
        let me = &self.cats[i];
        let free = |o: &Cat| {
            let drives = &o.mind.drives;
            let busy = drives.foe.is_some()
                || drives.alarm.is_some()
                || drives.errand.is_some()
                || drives.play.is_some()
                || drives.friend.is_some();
            let level = (o.motion.y - me.motion.y).abs() < 0.6 && o.motion.on_ground();
            !o.is_dog() && o.clan == me.clan && !busy && level && o.motion.speed < 1.0
        };
        let near = me.mind.percepts.iter().filter(|p| p.distance < within);
        let near = near.filter_map(|p| self.index_of(p.subject).map(|k| (k, p.distance)));
        near.filter(|&(k, _)| free(&self.cats[k]) && suits(&self.cats[k]))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(k, _)| k)
    }

    pub(super) fn romp(&mut self, i: usize, steer: &mut Steer) {
        let Some(mut play) = self.cats[i].mind.drives.play else {
            return;
        };
        play.left -= TICK;
        let id = self.cats[i].id;
        let mate = play.mate.and_then(|m| self.index_of(m)).filter(|&m| {
            let game = self.cats[m].mind.drives.play;
            game.is_some_and(|g| g.mate == Some(id))
        });
        if play.left < 0.0 {
            let mind = &mut self.cats[i].mind;
            mind.drives.play = None;
            mind.whim = 1.0;
            mind.rest = self.rng.range(3.0, 8.0);
            return;
        }
        self.cats[i].posture = Posture::Stand;
        self.cats[i].feelings.joy = 1.0;
        if let Some(m) = mate.filter(|_| play.it) {
            let there = self.cats[m].motion_point();
            play.goal = there;
            if self.cats[i].distance_to(there.x, there.z) < 0.6 {
                // Tag. A soft paw: cats of one clan cannot hurt each other.
                if self.cats[i].action.is_none() {
                    self.cats[i].begin(Act::SwipeLeft, 0.34);
                }
                play.it = false;
                if let Some(theirs) = &mut self.cats[m].mind.drives.play {
                    theirs.it = true;
                }
                let other = self.cats[m].id;
                self.cats[i].grow_bond(other, 0.02);
                self.cats[m].grow_bond(id, 0.02);
                play.goal = self.somewhere_to_dash(i);
            }
        }
        let dash = Gait {
            pace: 1.0,
            run: true,
        };
        if self.travel(i, steer, play.goal, dash) && !(play.it && mate.is_some()) {
            play.goal = self.somewhere_to_dash(i);
            self.cats[i].mind.forget_route();
        }
        self.cats[i].mind.drives.play = Some(play);
    }

    /// A free spot a few metres away, off the road.
    fn somewhere_to_dash(&mut self, i: usize) -> Point {
        let here = self.cats[i].motion_point();
        for _ in 0..5 {
            let x = here.x + self.rng.range(-6.0, 6.0);
            let z = here.z + self.rng.range(-6.0, 6.0);
            let (x, z) = self.town.grid.clamp(x, z, 1.0);
            if self.town.nav.cost_at(x, z) == 1 {
                return Point { x, z };
            }
        }
        here
    }

    // ------------------------------------------------------------ grooming friends

    /// Friendly cats look after those they like, and sooner when a friend has ticks.
    pub(super) fn thinks_of_a_friend(&mut self, i: usize) {
        let cat = &self.cats[i];
        let friendly = cat.traits.personality.friendly;
        if !self.rng.chance(0.08 * friendly) {
            return;
        }
        let me = &self.cats[i];
        let friend = self.company(i, 10.0, |o| {
            let needs_it = o.care.neck_ticks > 0 || o.care.coat < 0.75;
            let at_rest = o.motion.speed < 0.1 && o.action.is_none();
            let close = me.clan.is_some() || me.bond_with(o.id) > 0.2 || friendly > 0.6;
            at_rest && close && (needs_it || me.bond_with(o.id) > 0.1 || friendly > 0.5)
        });
        if let Some(f) = friend {
            self.offer_grooming(i, self.cats[f].id);
        }
    }

    pub(crate) fn offer_grooming(&mut self, i: usize, friend: u32) {
        self.cats[i].mind.drives.friend = Some(Interest {
            subject: friend,
            left: 14.0,
        });
        self.cats[i].mind.forget_route();
    }

    pub(super) fn tend(&mut self, i: usize, steer: &mut Steer) {
        let Some(friend) = &mut self.cats[i].mind.drives.friend else {
            return;
        };
        friend.left -= TICK;
        let (subject, left) = (friend.subject, friend.left);
        let busy = self.cats[i].acting(Act::GroomOther);
        let willing = self.index_of(subject).filter(|&f| {
            let f = &self.cats[f];
            !f.is_down() && f.motion.speed < 1.0 && f.distance(&self.cats[i]) < 12.0
        });
        let Some(f) = willing.filter(|_| left > 0.0 || busy) else {
            self.stop_tending(i);
            return;
        };
        let to = self.cats[f].motion_point();
        if self.cats[i].distance_to(to.x, to.z) > 0.55 {
            if busy {
                self.stop_tending(i);
            } else {
                self.cats[i].posture = Posture::Stand;
                self.travel(i, steer, to, walk(0.5));
            }
            return;
        }
        self.face(i, steer, to);
        if self.cats[i].action.is_none() {
            self.cats[i].posture = Posture::Sit;
            self.begin_grooming(i, f);
        }
    }

    fn stop_tending(&mut self, i: usize) {
        let cat = &mut self.cats[i];
        cat.mind.drives.friend = None;
        cat.mind.rest = 2.0;
        cat.tending = None;
        if cat.acting(Act::GroomOther) {
            cat.action = None;
        }
    }
}
