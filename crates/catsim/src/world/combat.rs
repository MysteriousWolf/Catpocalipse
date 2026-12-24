use super::{GameEvent, SoundKind, Tone, World, is_player_clan};
use crate::ability::AbilityKind;
use crate::cat::{Act, Food, Posture, Role, Scar};
use crate::deeds::DeedKind;
use crate::math::{Point, atan2, dist, dist2, heading, hypot, wrap_angle};
use crate::movement::{Mode, TICK};
use crate::scent::Message;
use crate::town::ItemType;

impl World {
    /// Takes health from a cat. Indices are positions in [`cats`](World::cats); `by` is who did it.
    pub fn hurt(&mut self, i: usize, damage: f64, by: Option<usize>) {
        let cat = &mut self.cats[i];
        if cat.health <= 0.0 || cat.lost {
            return;
        }
        let steady = self.uses(i, AbilityKind::Unshakable);
        let damage = damage * if steady { 0.5 } else { 1.0 };
        let cat = &mut self.cats[i];
        cat.health -= damage;
        let least = if steady { 1.0 } else { 0.0 };
        cat.health = cat.health.max(cat.floor.max(least));
        cat.morale -= damage / 110.0;
        cat.posture = Posture::Stand;
        cat.idle = 0.0;
        if damage > 9.0 && self.rng.chance(damage / 60.0) {
            let wound = &mut cat.wounds[self.rng.int(0, 3) as usize];
            *wound = (*wound + 0.35).min(1.0);
        }
        if damage > 13.0 && cat.scars.len() < Scar::MOST && self.rng.chance(0.18) {
            cat.scars.push(Scar::random(&mut self.rng));
        }
        if let Some(b) = by {
            self.react_to_blow(i, b, damage);
        }
        if self.cats[i].health <= 0.0 {
            self.knock_out(i, by);
        }
    }

    fn react_to_blow(&mut self, i: usize, by: usize, damage: f64) {
        let (attacker, from) = (self.cats[by].id, self.cats[by].motion_point());
        let cat = &mut self.cats[i];
        let at = [cat.motion.x, cat.motion.y + 0.18, cat.motion.z];
        self.events.push(GameEvent::Hit {
            id: cat.id,
            by: Some(attacker),
            at,
            v: damage,
        });
        if self.partner_was_hit(i, by) {
            return;
        }
        let cat = &mut self.cats[i];
        if cat.role == Role::Player || cat.mind.drives.alarm.is_some() {
            return;
        }
        cat.mind
            .memory
            .blame(attacker, from, self.tick, damage / 50.0);
        if cat.is_stray() {
            self.spook(i, (from.x, from.z), 1.0);
        } else if cat.is_dog() {
            self.dog_was_hit(i, by);
        } else if self.cats[by].is_dog() && self.cats[i].dread_of(&self.cats[by]) > -0.1 {
            self.bolt_from(i, by);
        } else {
            self.cats[i].mind.turn_on(attacker);
        }
        if self.cats[by].is_dog() {
            self.made_its_point(by);
        }
        if let Some(p) = self.player_of(attacker) {
            let player = self.players[p].id;
            let trust = self.cats[i].trust_in(player);
            if trust > 0.0 {
                self.cats[i].set_trust(player, (trust - 40.0).max(0.0));
            }
        }
    }

    pub(super) fn fall_damage(&mut self, i: usize, speed: f64, on_its_back: bool) {
        let (limit, free, per_speed) = if on_its_back {
            (4.0, 3.0, 5.0)
        } else {
            (10.4, 9.6, 6.5)
        };
        if speed <= limit {
            return;
        }
        let damage = (speed - free) * per_speed;
        self.hurt(i, damage, None);
        let steady = self.uses(i, AbilityKind::Unshakable);
        let cat = &mut self.cats[i];
        if self.rng.chance(0.4) {
            cat.wounds[self.rng.int(0, 3) as usize] = (damage / 40.0).clamp(0.15, 0.8);
        }
        if on_its_back && cat.health > 0.0 && !steady {
            cat.begin(Act::Hit, 0.6);
        }
    }

    fn knock_out(&mut self, i: usize, by: Option<usize>) {
        let cat = &mut self.cats[i];
        cat.health = 0.0;
        cat.motion.mode = Mode::Down;
        cat.down_left = if cat.role == Role::Player { 4.0 } else { 9.0 };
        cat.action = None;
        let (at, role, name, clan) = (cat.motion.clone(), cat.role, cat.name.clone(), cat.clan);
        if let Some(food) = cat.carry.take() {
            self.drop_food(food, at.x, at.y, at.z);
        }
        self.leave_scent(i, Message::Defeat, None);
        self.count_out(i);
        if let Some(p) = by.and_then(|b| self.player_of(self.cats[b].id)) {
            self.players[p].respect += if role == Role::Leader { 60 } else { 6 };
            if role == Role::Stray {
                self.log_deed(p, DeedKind::BeatStray, Point { x: at.x, z: at.z }, &name);
            }
            self.partner_saw_knockout(p, role == Role::Stray);
        }
        self.story_saw_knockout(i, by);
        match (role, clan) {
            (Role::Leader, Some(clan)) => self.leader_beaten(clan, &name, by),
            (Role::Member, Some(clan)) if is_player_clan(clan) => self.member_down(i, clan, &name),
            _ => {}
        }
    }

    fn leader_beaten(&mut self, clan: u32, name: &str, by: Option<usize>) {
        self.beaten.push(name.to_owned());
        let mut clan_name = String::new();
        if let Some(c) = self.clans.iter_mut().find(|c| c.id == clan) {
            c.leader = None;
            clan_name.clone_from(&c.name);
        }
        let Some(b) = by else { return };
        let (winner, at) = (self.cats[b].clan, self.cats[b].motion_point());
        for p in 0..self.players.len() {
            if Some(self.players[p].clan) == winner {
                self.players[p].stats.leaders.push(name.to_owned());
                self.log_deed(p, DeedKind::BeatLeader, at, name);
                let text = format!("{name} is beaten. The {clan_name} are leaderless.");
                self.toast(self.players[p].id, text, Tone::Good);
            }
        }
    }

    /// The clan can lose cats for good.
    fn member_down(&mut self, i: usize, clan: u32, name: &str) {
        let needed = self.players.iter().any(|p| p.own == self.cats[i].id)
            || self.is_partner(self.cats[i].id);
        if needed || !self.rng.chance(0.35) {
            self.tell_clan(
                clan,
                &format!("{name} is badly hurt and will limp home."),
                Tone::Bad,
            );
            return;
        }
        self.cats[i].lost = true;
        for p in 0..self.players.len() {
            if self.players[p].clan == clan {
                self.players[p].fallen.push(name.to_owned());
            }
        }
        self.tell_clan(
            clan,
            &format!("{name} did not get up. They are gone."),
            Tone::Bad,
        );
    }

    // ------------------------------------------------------------ moves

    /// Advances what a cat is doing, and deals a blow when its moment has come.
    pub(crate) fn step_action(&mut self, i: usize) {
        let cat = &mut self.cats[i];
        cat.cooldown -= TICK;
        cat.blink_cooldown -= TICK;
        let Some(action) = &mut cat.action else {
            return;
        };
        let speed = if cat.slowed > 0.0 { 0.45 } else { 1.0 };
        action.progress += TICK / action.duration * speed;
        let kind = action.kind;
        let is_blow = matches!(kind, Act::SwipeLeft | Act::SwipeRight | Act::Bite);
        if is_blow && !action.struck && action.progress > 0.32 {
            action.struck = true;
            let combat = &cat.kind().combat;
            if kind == Act::Bite {
                self.strike(i, combat.bite, combat.reach + 0.05);
            } else {
                self.strike(i, combat.swipe, combat.reach);
            }
        }
        if self.cats[i].action.is_some_and(|a| a.progress >= 1.0) {
            self.cats[i].action = None;
            match kind {
                Act::Groom => self.washed(i),
                Act::GroomOther => self.groomed(i),
                _ => {}
            }
        }
    }

    /// Attacks in the best way the moment allows: a pounce, or the next blow of a series.
    pub(crate) fn attack(&mut self, i: usize) {
        let cat = &self.cats[i];
        if cat.cooldown > 0.0 || !cat.motion.on_ground() {
            return;
        }
        let m = &cat.motion;
        if let Some(f) = self.nearest_foe(i, 2.7) {
            let to = self.cats[f].motion_point();
            let d = cat.distance_to(to.x, to.z);
            let ready = cat.kind().combat.pounce > 0.0 && (m.speed > 1.2 || m.crouch > 0.5);
            if d < 1.1 {
                let m = &mut self.cats[i].motion;
                let turn = wrap_angle(atan2(to.x - m.x, to.z - m.z) - m.yaw);
                m.yaw = wrap_angle(m.yaw + turn.clamp(-1.4, 1.4));
            }
            if d > 0.95 && ready {
                self.pounce(i, (to.x, to.z), d);
                return;
            }
        } else if m.crouch > 0.5 || m.speed > 4.0 {
            let (target, d) = self.prey_ahead(i).unwrap_or_else(|| {
                let (fx, fz) = heading(m.yaw);
                ((m.x + fx * 1.6, m.z + fz * 1.6), 1.6)
            });
            self.pounce(i, target, d);
            return;
        }
        let combat = &self.cats[i].kind().combat;
        let cat = &mut self.cats[i];
        if combat.swipe == 0.0 {
            cat.begin(Act::Bite, 0.42);
            cat.cooldown = combat.bite_pause;
            return;
        }
        cat.combo = if cat.cooldown > -0.5 {
            (cat.combo + 1) % 4
        } else {
            0
        };
        let (kind, duration, pause) = match cat.combo {
            3 => (Act::Bite, 0.42, combat.bite_pause),
            1 => (Act::SwipeRight, 0.34, 0.3),
            _ => (Act::SwipeLeft, 0.34, 0.3),
        };
        cat.begin(kind, duration);
        cat.cooldown = pause;
        self.sound(SoundKind::Swipe, i, 1.0);
    }

    /// Where to leap to catch the nearest prey in front, and how far away it is.
    fn prey_ahead(&self, i: usize) -> Option<((f64, f64), f64)> {
        let m = &self.cats[i].motion;
        let (fx, fz) = heading(m.yaw);
        let mut best = None;
        let mut nearest = 2.6;
        for p in self.prey.iter().filter(|p| !p.gone) {
            let (dx, dz) = (p.x - m.x, p.z - m.z);
            let d = hypot(dx, dz);
            if d < nearest && dx * fx + dz * fz > 0.3 * d {
                nearest = d;
                best = Some(((p.x + p.vx * 0.25, p.z + p.vz * 0.25), d));
            }
        }
        best
    }

    pub(crate) fn pounce(&mut self, i: usize, (x, z): (f64, f64), d: f64) {
        let cat = &mut self.cats[i];
        let m = &mut cat.motion;
        let far = if d > 0.0 { d } else { 1.0 };
        let (dx, dz) = ((x - m.x) / far, (z - m.z) / far);
        let time = (0.24 + d * 0.07).clamp(0.26, 0.45);
        let speed = (d - 0.18).max(0.4) / time;
        m.yaw = atan2(dx, dz);
        m.vx = dx * speed;
        m.vz = dz * speed;
        m.vy = 4.9 * time;
        m.y += 0.02;
        m.take_off();
        m.hold = 9.0;
        m.roll = 0.0;
        m.held = false;
        m.charge = 0.0;
        m.stamina = (m.stamina - 0.06).max(0.0);
        cat.pouncing = true;
        cat.cooldown = 0.75;
        self.sound(SoundKind::Jump, i, 3.0);
    }

    /// Whether this one may hit that one. Among cats, only players can hit strays.
    fn may_hit(&self, i: usize, o: usize) -> bool {
        let (a, b) = (&self.cats[i], &self.cats[o]);
        let allowed = match (a.is_dog(), b.is_dog()) {
            (true, true) => false,
            (false, false) => a.clan != b.clan && (!b.is_stray() || a.role == Role::Player),
            // A dog bites the cat it is after, not whoever stands next to it.
            (true, false) => a.is_after(b),
            (false, true) => a.role == Role::Player || b.is_after(a) || a.is_after(b),
        };
        let allowed = (allowed && !a.truce && !b.truce) || self.may_hit_partner(i, o);
        i != o && b.health > 0.0 && allowed
    }

    fn strike(&mut self, i: usize, damage: f64, reach: f64) {
        let me = self.cats[i].motion.clone();
        let (fx, fz) = heading(me.yaw);
        let in_reach = |o: &usize| {
            let m = &self.cats[*o].motion;
            let (dx, dz) = (m.x - me.x, m.z - me.z);
            let d = hypot(dx, dz);
            let ahead = d <= 0.15 || (dx * fx + dz * fz) / d >= 0.25;
            d <= reach + 0.1 && (m.y - me.y).abs() <= 0.45 && ahead && self.may_hit(i, *o)
        };
        if let Some(o) = (0..self.cats.len()).find(in_reach) {
            self.land_blow(i, o, damage);
        }
        let caught = self.prey.iter().position(|p| {
            !p.gone && dist(p.x, p.z, me.x, me.z) < reach * 0.8 && (p.y - me.y).abs() < 0.5
        });
        if let Some(p) = caught {
            self.catch_prey(i, p);
        }
        let is_player = self.cats[i].role == Role::Player;
        let near = self
            .town
            .collision
            .near(me.x + fx * 0.35, me.z + fz * 0.35, 0.16);
        let target = near
            .map(|s| &self.town.items[s.item as usize])
            .find_map(|it| {
                let small = it.kind.is_light() || it.kind == ItemType::Bowl;
                if small && (it.y - me.y).abs() < 0.6 {
                    Some((it.id, 2.2))
                } else {
                    (it.kind == ItemType::Bin && is_player).then_some((it.id, 2.0))
                }
            });
        if let Some((item, force)) = target {
            self.smash(item, (fx, fz), force);
        }
    }

    fn land_blow(&mut self, i: usize, o: usize, damage: f64) {
        let (me, strength) = (self.cats[i].motion.clone(), self.cats[i].might());
        let from_behind = crate::math::cos(wrap_angle(self.cats[o].motion.yaw - me.yaw)) > 0.6;
        let damage =
            damage * strength * if from_behind { 1.4 } else { 1.0 } * self.rng.range(0.8, 1.2);
        self.hurt(o, damage, Some(i));
        if self.uses(o, AbilityKind::Unshakable) {
            return;
        }
        let hit = &mut self.cats[o];
        if hit.health <= 0.0 {
            return;
        }
        if hit.action.is_none() || hit.acting(Act::Groom) {
            hit.begin(Act::Hit, 0.3);
        }
        if hit.motion.on_ground() {
            let (dx, dz) = (hit.motion.x - me.x, hit.motion.z - me.z);
            let d = hypot(dx, dz).max(1e-6);
            hit.motion.x += dx / d * 0.05;
            hit.motion.z += dz / d * 0.05;
        }
    }

    fn catch_prey(&mut self, i: usize, p: usize) {
        self.prey[p].gone = true;
        let food = self.prey_caught(p);
        let at = self.cats[i].motion.clone();
        if let Some(dropped) = self.cats[i].carry.replace(food) {
            self.drop_food(dropped, at.x, at.y, at.z);
        }
        if let Some(p) = self.player_of(self.cats[i].id) {
            self.players[p].stats.caught += 1;
            self.players[p].respect += 2;
        }
    }

    /// While pouncing: catches prey, or bowls over a foe.
    pub(crate) fn land_pounce(&mut self, i: usize) {
        let cat = &self.cats[i];
        if !cat.pouncing || cat.motion.mode != Mode::Air {
            return;
        }
        let me = &cat.motion;
        let caught = self
            .prey
            .iter()
            .position(|p| !p.gone && dist(p.x, p.z, me.x, me.z) < 0.38 && (p.y - me.y).abs() < 0.6);
        if let Some(p) = caught {
            self.catch_prey(i, p);
            return;
        }
        let struck = self.cats.iter().position(|o| {
            (cat.is_hostile_to(o) || (o.is_dog() && cat.role == Role::Player))
                && !o.is_down()
                && dist2(o.motion.x, o.motion.z, me.x, me.z) < 0.15
                && (o.motion.y - me.y).abs() < 0.45
        });
        let Some(o) = struck else { return };
        let speed = hypot(me.vx, me.vz).max(1e-6);
        let (ux, uz) = (me.vx / speed, me.vz / speed);
        let damage = cat.kind().combat.pounce * cat.might() * self.rng.range(0.85, 1.2);
        self.cats[i].pouncing = false;
        self.hurt(o, damage, Some(i));
        let steady = self.uses(o, AbilityKind::Unshakable);
        let foe = &mut self.cats[o];
        if !steady && foe.health > 0.0 && foe.motion.mode != Mode::Climb {
            let m = &mut foe.motion;
            m.take_off();
            m.vx = ux * 2.4;
            m.vy = 1.7;
            m.vz = uz * 2.4;
            m.roll = 2.7 * self.rng.side();
            m.y += 0.03;
            m.hold = 1.0;
        }
        let m = &mut self.cats[i].motion;
        m.vx *= 0.25;
        m.vz *= 0.25;
    }

    /// Frightens strays and shakes the nerve of foes within three metres.
    pub(crate) fn hiss(&mut self, i: usize) {
        let cat = &mut self.cats[i];
        if cat.action.is_some() || cat.cooldown > 0.0 {
            return;
        }
        cat.begin(Act::Hiss, 0.95);
        cat.cooldown = 1.1;
        let (at, strength) = (cat.motion_point(), cat.traits.strength);
        self.sound(SoundKind::Hiss, i, 1.0);
        self.partner_was_hissed_at(i);
        for o in 0..self.cats.len() {
            if o == i || self.cats[o].distance_to(at.x, at.z) > 3.0 {
                continue;
            }
            if self.cats[o].is_dog() {
                self.dog_was_hissed_at(o, i);
            } else if self.cats[o].is_stray() {
                self.spook(o, (at.x, at.z), 0.7);
            } else if self.cats[i].is_hostile_to(&self.cats[o]) {
                let other = &mut self.cats[o];
                other.morale -= 0.14 * strength * (1.2 - other.traits.boldness * 0.7);
            }
        }
    }

    /// Frightens a cat by `amount` (0..1). It trusts players less, and a stray may bolt.
    pub(super) fn spook(&mut self, i: usize, (x, z): (f64, f64), amount: f64) {
        let cat = &mut self.cats[i];
        cat.feelings.fear = cat.feelings.fear.max(amount);
        for (_, trust) in &mut cat.trust {
            *trust = (*trust - amount * 15.0).max(0.0);
        }
        if amount > 0.5 && cat.role == Role::Stray && !cat.truce {
            let m = &cat.motion;
            let (dx, dz) = heading(atan2(m.x - x, m.z - z));
            let goal = Point {
                x: m.x + dx * 12.0,
                z: m.z + dz * 12.0,
            };
            self.flee_to(i, goal, 4.0);
        }
    }

    /// The food a caught animal makes, with its last sound.
    fn prey_caught(&mut self, p: usize) -> Food {
        let prey = &self.prey[p];
        let (sound, food) = prey.kind.caught();
        self.events.push(GameEvent::Sound {
            sound,
            id: prey.id,
            at: [prey.x, prey.y, prey.z],
            v: 1.0,
        });
        food
    }
}
