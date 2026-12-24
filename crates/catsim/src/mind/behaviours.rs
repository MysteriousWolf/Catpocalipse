//! What each behaviour does, tick by tick, and the thinking in between.

use super::travel::{Gait, walk};
use super::{Behaviour, Signal, Signals};
use crate::cat::{Act, Posture};
use crate::math::{Point, atan2, heading, hypot, wrap_angle};
use crate::movement::{Mode, Steer, TICK};
use crate::world::{Order, World, is_player_clan};

/// Cats farther than this from every player only drift towards their goal.
const LIVELY: f64 = 62.0;

impl World {
    /// One tick in the life of a cat no player controls. False once it is gone for good.
    pub(crate) fn step_npc(&mut self, i: usize) -> bool {
        if self.cats[i].is_down() {
            return self.lie_down(i);
        }
        let leader = self.leader_to_follow(i);
        self.choose_behaviour(i, leader);
        let here = self.cats[i].motion_point();
        if !self.player_within(here.x, here.z, LIVELY) {
            self.drift(i, leader);
            return true;
        }
        self.step_action(i);
        self.settle(i);
        self.cats[i].mind.think_in -= TICK;
        if self.cats[i].mind.think_in < 0.0 {
            self.cats[i].mind.think_in = 0.25 + self.rng.unit() * 0.12;
            self.think(i, leader);
            self.choose_behaviour(i, leader);
        }
        self.cats[i].mind.rest -= TICK;

        let mut steer = Steer::default();
        match self.cats[i].mind.behaviour {
            Behaviour::Idle => self.rest(i),
            Behaviour::Guard => self.guard(i, &mut steer),
            Behaviour::Wander => self.wander(i, &mut steer),
            Behaviour::Errand => self.run_errand(i, &mut steer),
            Behaviour::Flee => self.flee(i, &mut steer),
            Behaviour::Follow => self.follow(i, leader, &mut steer),
            Behaviour::Curious => self.be_curious(i, &mut steer),
            Behaviour::Fight => self.fight(i, &mut steer),
            Behaviour::Shelter => self.take_shelter(i, &mut steer),
            Behaviour::Play => self.romp(i, &mut steer),
            Behaviour::Tend => self.tend(i, &mut steer),
            Behaviour::Chase => self.chase(i, &mut steer),
            Behaviour::Warn => self.warn(i, &mut steer),
        }

        let cat = &mut self.cats[i];
        let moving = steer.x != 0.0 || steer.z != 0.0;
        if (cat.acting(Act::Groom) || cat.acting(Act::Scratch))
            && (moving || cat.mind.behaviour == Behaviour::Fight)
        {
            cat.action = None;
        }
        if [Act::Blink, Act::Eat, Act::Rub, Act::Hiss]
            .into_iter()
            .any(|a| cat.acting(a))
        {
            steer.x = 0.0;
            steer.z = 0.0;
        }
        self.move_cat(i, &steer);
        self.land_pounce(i);
        true
    }

    fn choose_behaviour(&mut self, i: usize, leader: Option<usize>) {
        let signals = self.signals(i);
        let cat = &mut self.cats[i];
        let urges = cat.kind().urges;
        cat.mind.behaviour =
            cat.mind
                .drives
                .choose(urges, &cat.traits.responses, &signals, leader.is_some());
    }

    /// Everything that can weigh on this cat's decisions right now.
    pub fn signals(&self, i: usize) -> Signals {
        let cat = &self.cats[i];
        Signals::default()
            .with(Signal::Hunger, cat.hunger)
            .with(Signal::Fatigue, 1.0 - cat.motion.stamina)
            .with(Signal::Pain, 1.0 - cat.health / 100.0)
            .with(Signal::Fear, cat.feelings.fear)
            .with(Signal::Anger, cat.feelings.anger)
            .with(Signal::Joy, cat.feelings.joy)
            .with(Signal::Dread, 1.0 - cat.morale)
            .with(Signal::Whim, cat.mind.whim)
            .with(Signal::Night, if self.is_night() { 1.0 } else { 0.0 })
            .with(Signal::Rain, self.weather.rain)
            .with(Signal::Energy, cat.traits.energy)
            .with(Signal::Discomfort, cat.minds_rain() * self.weather.rain)
    }

    /// Members of a player's clan follow its leader.
    fn leader_to_follow(&self, i: usize) -> Option<usize> {
        let clan = self.cats[i].clan.filter(|&c| is_player_clan(c))?;
        let leader = self.index_of(self.clan(clan)?.leader?)?;
        (leader != i && !self.has_walked_out(i)).then_some(leader)
    }

    /// Lies knocked out, then gets up or is gone.
    fn lie_down(&mut self, i: usize) -> bool {
        self.move_cat(i, &Steer::default());
        let rival = self.cats[i].clan.is_some_and(|c| !is_player_clan(c));
        let cat = &mut self.cats[i];
        cat.down_left -= TICK;
        if cat.down_left > 0.0 {
            return true;
        }
        if cat.lost {
            return false;
        }
        if rival {
            return self.slinks_off(i);
        }
        cat.health = 40.0;
        cat.morale = 0.7;
        cat.wounds[self.rng.int(0, 3) as usize] = 0.6;
        cat.motion.mode = Mode::Ground;
        cat.mind.drop_everything();
        true
    }

    /// Out of sight: cheap motion, no collision.
    fn drift(&mut self, i: usize, leader: Option<usize>) {
        let to_leader = leader.map(|l| self.cats[l].motion_point());
        let cat = &mut self.cats[i];
        cat.mind.rest -= TICK;
        cat.health = (cat.health + TICK).min(100.0);
        cat.action = None;
        cat.tending = None;
        if cat.is_dog() {
            cat.mind.drives.foe = None;
        }
        let drives = &mut cat.mind.drives;
        let goal = match cat.mind.behaviour {
            Behaviour::Errand => drives.errand.map(|t| t.goal),
            Behaviour::Flee => drives.alarm.map(|t| t.goal),
            Behaviour::Follow => to_leader,
            _ => None,
        };
        let Some(goal) = goal else { return };
        let (dx, dz) = (goal.x - cat.motion.x, goal.z - cat.motion.z);
        let far = hypot(dx, dz);
        if far > 1.0 {
            let share = 4.0 * TICK / far;
            cat.motion.x += dx * share;
            cat.motion.z += dz * share;
            cat.motion.y = self
                .town
                .collision
                .terrain
                .floor(cat.motion.x, cat.motion.z);
            cat.motion.mode = Mode::Ground;
        } else if cat.mind.behaviour != Behaviour::Follow {
            drives.errand = None;
            drives.alarm = None;
        }
    }

    /// Feelings calm down, wounds close, a slow blink is returned.
    fn settle(&mut self, i: usize) {
        self.weather_and_wear(i);
        self.may_scratch(i);
        let cat = &mut self.cats[i];
        if cat.mind.patience < 0.0 {
            cat.mind.patience = (cat.mind.patience + TICK).min(0.0);
        }
        let feelings = &mut cat.feelings;
        feelings.fear = (feelings.fear - TICK * 0.22).max(0.0);
        feelings.joy = (feelings.joy - TICK * 0.12).max(0.0);
        if cat.look.is_none() {
            feelings.anger = (feelings.anger - TICK * 0.6).max(0.0);
        }
        if cat.mind.blink_back > 0.0 {
            cat.mind.blink_back -= TICK;
            if cat.mind.blink_back <= 0.0 && cat.action.is_none() {
                cat.begin(Act::Blink, 1.4);
            }
        }
        for wound in &mut cat.wounds {
            *wound = (*wound - TICK / 90.0).max(0.0);
        }
        if !matches!(cat.mind.behaviour, Behaviour::Fight | Behaviour::Chase) {
            cat.health = (cat.health + TICK * 1.2).min(100.0);
            cat.morale = (cat.morale + TICK * 0.05).min(1.0);
        }
    }

    // ------------------------------------------------------------ thinking

    /// Looks around and finds new reasons to act.
    fn think(&mut self, i: usize, leader: Option<usize>) {
        self.perceive(i);
        if self.cats[i].is_dog() {
            self.think_as_dog(i);
            return;
        }
        self.mind_the_dog(i);
        self.mind_the_rain(i, leader);
        self.follow_its_nature(i);
        let drives = &self.cats[i].mind.drives;
        if self.cats[i].clan.is_some() && drives.alarm.is_none() && drives.foe.is_none() {
            self.look_for_trouble(i, leader);
        }
        if self.cats[i].mind.drives.foe.is_some() && self.loses_nerve(i) {
            self.rout(i, leader);
        }
    }

    /// What this cat does with others and with its time when nothing presses.
    fn follow_its_nature(&mut self, i: usize) {
        let cat = &self.cats[i];
        let resting = matches!(
            cat.mind.behaviour,
            Behaviour::Idle | Behaviour::Follow | Behaviour::Guard
        );
        let strolling = cat.mind.behaviour == Behaviour::Wander;
        let engaged = cat.look.is_some() || cat.mind.drives.interest.is_some();
        if engaged || !(resting || strolling) {
            return;
        }
        if resting && cat.motion.speed < 0.1 {
            self.thinks_of_a_friend(i);
        }
        let cat = &self.cats[i];
        if !cat.is_stray() || cat.mind.drives.friend.is_some() {
            return;
        }
        // Bold and outgoing strays come and look at a newcomer.
        let nosy = cat.grit() * 0.5 + cat.traits.personality.outgoing * 0.5;
        let percepts = cat.mind.percepts.iter();
        let visitor = percepts
            .filter(|p| p.distance < 9.0)
            .find(|p| self.player_of(p.subject).is_some());
        let visitor = visitor.map(|p| p.subject);
        if let Some(visitor) = visitor.filter(|_| nosy > 0.55)
            && self.rng.chance(0.12 * nosy)
        {
            self.cats[i].mind.take_interest(visitor, 9.0);
        }
    }

    fn look_for_trouble(&mut self, i: usize, leader: Option<usize>) {
        let cat = &self.cats[i];
        let Some(clan) = cat.clan else { return };
        if self.sulks(i) {
            return;
        }
        let block = self.town.grid.block_at(cat.motion.x, cat.motion.z);
        let at_war = self
            .wars
            .iter()
            .any(|w| Some(w.block) == block && w.involves(clan));
        let range = if at_war {
            16.0
        } else if is_player_clan(clan) {
            6.0
        } else if block.is_some_and(|b| self.turf[b].owner == Some(clan)) {
            7.5
        } else {
            4.0
        };
        // In a war everybody knows where the enemy is. Otherwise it has to be noticed first.
        let foe = if at_war {
            self.nearest_foe(i, range)
        } else {
            self.nearest_noticed_foe(i, range)
        };
        let on_hold = leader
            .and_then(|l| self.player_of(self.cats[l].id))
            .is_some_and(|p| self.players[p].order == Order::Hold);
        let foe = foe.filter(|&f| !(on_hold && cat.distance(&self.cats[f]) > 12.0));
        let Some(f) = foe else {
            if cat.mind.drives.interest.is_none() {
                self.cats[i].look = None;
            }
            return;
        };
        let (foe, d) = (self.cats[f].id, cat.distance(&self.cats[f]));
        if at_war || is_player_clan(clan) || d <= 3.0 {
            self.cats[i].mind.turn_on(foe);
            return;
        }
        // Rivals warn before they strike.
        let cat = &mut self.cats[i];
        cat.look = Some(foe);
        cat.feelings.anger = (cat.feelings.anger + 0.25).min(1.0);
        cat.posture = Posture::Stand;
        let furious = cat.feelings.anger > 0.95;
        if self.rng.chance(0.12) {
            self.hiss(i);
        }
        if furious {
            self.cats[i].mind.turn_on(foe);
        }
    }

    // ------------------------------------------------------------ behaviours

    fn rest(&mut self, i: usize) {
        if self.cats[i].mind.rest >= 0.0 {
            return;
        }
        self.cats[i].mind.whim = self.rng.unit();
        self.cats[i].mind.rest = self.rng.range(5.0, 16.0) * self.laziness(i);
        if !self.cats[i].is_dog() && self.feels_like_playing(i) {
            return;
        }
        self.choose_behaviour(i, None);
        if self.cats[i].mind.behaviour != Behaviour::Wander {
            self.settle_down(i);
        }
    }

    /// Scales every rest: 1 for the average cat, 0.5 for a live wire, 1.5 for a sofa.
    fn laziness(&self, i: usize) -> f64 {
        1.5 - self.cats[i].traits.energy
    }

    /// Picks a way to rest that suits its whim and nature.
    fn settle_down(&mut self, i: usize) {
        let night = self.is_night();
        let cat = &mut self.cats[i];
        // Lazy animals lie down sooner and sleep more.
        let sleepy = 0.5 - cat.traits.energy;
        let whim = cat.mind.whim;
        cat.posture = if whim < 0.62 - sleepy * 0.3 {
            Posture::Sit
        } else if whim < 0.82 - sleepy * 0.4 {
            Posture::Loaf
        } else if whim < 0.9 + sleepy * 0.2 && !night {
            Posture::Sleep
        } else {
            Posture::Stand
        };
        let itchy = cat.care.ticks > 0;
        let washes = !cat.is_dog() && cat.posture == Posture::Sit;
        if washes && self.rng.chance(if itchy { 0.9 } else { 0.6 }) {
            self.groom(i, 5.0);
        }
    }

    fn guard(&mut self, i: usize, steer: &mut Steer) {
        let cat = &self.cats[i];
        if let Some(post) = cat.mind.drives.post
            && cat.distance_to(post.x, post.z) > 2.5
        {
            self.travel(i, steer, post, walk(0.8));
        } else if cat.mind.rest < 0.0 {
            self.cats[i].mind.whim = self.rng.unit();
            self.cats[i].mind.rest = self.rng.range(5.0, 16.0);
            self.settle_down(i);
        }
    }

    fn wander(&mut self, i: usize, steer: &mut Steer) {
        let trip = match self.cats[i].mind.drives.stroll {
            Some(trip) => trip,
            None => {
                let block = &self.town.blocks[self.cats[i].home];
                let (home, far) = match self.cats[i].mind.drives.post {
                    Some(yard) => (yard, 4.0),
                    None => (
                        Point {
                            x: block.x,
                            z: block.z,
                        },
                        20.0,
                    ),
                };
                let (x, z) = (
                    home.x + self.rng.range(-far, far),
                    home.z + self.rng.range(-far, far),
                );
                let (x, z) = self.town.grid.clamp(x, z, 1.0);
                self.cats[i].posture = Posture::Stand;
                self.cats[i].mind.forget_route();
                super::Trip {
                    goal: Point { x, z },
                    left: 30.0,
                }
            }
        };
        let left = trip.left - TICK;
        let t = &self.cats[i].traits;
        let gait = walk(0.26 + t.boldness * 0.2 + t.energy * 0.2);
        let there = self.travel(i, steer, trip.goal, gait);
        let rest = self.laziness(i);
        let mind = &mut self.cats[i].mind;
        if there || left < 0.0 {
            mind.drives.stroll = None;
            mind.whim = 1.0;
            mind.rest = self.rng.range(2.0, 7.0) * rest;
        } else {
            mind.drives.stroll = Some(super::Trip { left, ..trip });
        }
    }

    fn run_errand(&mut self, i: usize, steer: &mut Steer) {
        let Some(trip) = self.cats[i].mind.drives.errand else {
            return;
        };
        let left = trip.left - TICK;
        // A dog on its way home is in no hurry.
        let run = !self.cats[i].is_dog();
        let gait = Gait { pace: 1.0, run };
        let there = self.travel(i, steer, trip.goal, gait);
        let mind = &mut self.cats[i].mind;
        if there || left < 0.0 {
            mind.drives.errand = None;
            mind.rest = 2.0;
        } else {
            mind.drives.errand = Some(super::Trip { left, ..trip });
        }
    }

    fn flee(&mut self, i: usize, steer: &mut Steer) {
        let Some(trip) = self.cats[i].mind.drives.alarm else {
            return;
        };
        let left = trip.left - TICK;
        steer.sprint = true;
        let there = self.travel(
            i,
            steer,
            trip.goal,
            Gait {
                pace: 1.0,
                run: true,
            },
        );
        if there && self.is_treed(i) {
            // Up here it is fine. Let the thing below tire itself out.
            steer.sprint = false;
            let left = left.max(1.0);
            self.cats[i].mind.drives.alarm = Some(super::Trip { left, ..trip });
            return;
        }
        let cat = &mut self.cats[i];
        if there || left < 0.0 {
            cat.mind.drives.alarm = None;
            cat.mind.rest = self.rng.range(3.0, 7.0);
            cat.morale = cat.morale.max(0.5);
        } else {
            cat.mind.drives.alarm = Some(super::Trip { left, ..trip });
        }
    }

    /// Keeps a loose formation behind the leader.
    fn follow(&mut self, i: usize, leader: Option<usize>, steer: &mut Steer) {
        let Some(leader) = leader.map(|l| self.cats[l].motion.clone()) else {
            return;
        };
        let sulking = self.sulks(i);
        let place = self.cats[i].id % 6;
        let row = f64::from(place % 3);
        // A partner walks beside its friend, not behind, where it would only see a tail.
        let beside = self.is_partner(self.cats[i].id);
        let (back, aside) = if beside {
            (0.2, 0.85)
        } else {
            (0.8 + row * 0.55, 0.45 + row * 0.25)
        };
        let back = back + if sulking { 4.5 } else { 0.0 };
        let aside = aside * if place % 2 == 1 { 1.0 } else { -1.0 };
        // It does not run round every time the other one turns on the spot.
        let loose = if beside { 1.8 } else { 1.1 };
        let (s, c) = heading(leader.yaw);
        let goal = Point {
            x: leader.x - s * back + c * aside,
            z: leader.z - c * back - s * aside,
        };
        let d = self.cats[i].distance_to(goal.x, goal.z);
        if d > 48.0 {
            let (x, z) = (leader.x - s * 14.0, leader.z - c * 14.0);
            if self
                .town
                .collision
                .overlap(x, z, (0.05, 1.0), 0.3)
                .is_none()
            {
                self.place(i, x, 0.2, z);
            }
        }
        if d > loose || (d > 0.45 && leader.speed > 0.6) {
            let gait = Gait {
                pace: (d * 0.45).clamp(0.3, 1.0),
                run: d > 3.2,
            };
            self.travel(i, steer, goal, gait);
            if leader.crouch > 0.5 && d < 4.0 {
                steer.crouch = true;
                steer.sprint = d > 1.5;
            }
            self.cats[i].posture = Posture::Stand;
            self.cats[i].mind.rest = self.rng.range(4.0, 9.0);
        } else if self.cats[i].mind.rest < 0.0 && leader.speed < 0.2 {
            self.cats[i].mind.rest = self.rng.range(5.0, 14.0);
            self.cats[i].posture =
                self.rng
                    .pick(&[Posture::Sit, Posture::Sit, Posture::Loaf, Posture::Stand]);
            if self.feels_like_playing(i) {
                return;
            }
            if self.rng.chance(if self.cats[i].care.ticks > 0 {
                0.7
            } else {
                0.3
            }) {
                self.groom(i, 4.0);
            }
        }
        if d < 3.0 && leader.speed < 3.0 {
            let joy = &mut self.cats[i].feelings.joy;
            *joy = joy.max(0.75);
        }
    }

    /// Watches someone, and comes closer once it trusts them.
    fn be_curious(&mut self, i: usize, steer: &mut Steer) {
        let Some(interest) = &mut self.cats[i].mind.drives.interest else {
            return;
        };
        interest.left -= TICK;
        let left = interest.left;
        let subject = interest.subject;
        let Some(o) = self.index_of(subject).filter(|_| left >= 0.0) else {
            let cat = &mut self.cats[i];
            cat.mind.drives.interest = None;
            cat.mind.rest = 4.0;
            cat.posture = Posture::Stand;
            cat.look = None;
            return;
        };
        let to = self.cats[o].motion.clone();
        let trust = self
            .player_of(subject)
            .map_or(0.0, |p| self.cats[i].trust_in(self.players[p].id));
        let cat = &mut self.cats[i];
        cat.look = Some(subject);
        let d = cat.distance_to(to.x, to.z);
        // Trust brings it close. Without that, nerve decides: the bold come to look, the shy stay put.
        let keeps_off = if trust > 55.0 {
            0.75
        } else {
            4.6 - 4.5 * cat.grit()
        };
        cat.posture = if d < 2.4 {
            Posture::Sit
        } else {
            Posture::Stand
        };
        let yaw = atan2(to.x - cat.motion.x, to.z - cat.motion.z);
        if d > keeps_off && to.speed < 1.0 {
            self.cats[i].posture = Posture::Stand;
            self.travel(i, steer, Point { x: to.x, z: to.z }, walk(0.3));
            if trust > 55.0 {
                self.cats[i].feelings.joy = 1.0;
            }
        } else if wrap_angle(yaw - cat.motion.yaw).abs() > 0.7 {
            let (s, c) = heading(yaw);
            steer.x = s * 0.12;
            steer.z = c * 0.12;
        }
    }
}
