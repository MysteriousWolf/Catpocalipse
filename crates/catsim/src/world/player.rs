use super::spawn::Newcomer;
use super::{Clan, GameEvent, Save, SoundKind, Tone, World};
use crate::ability::{Ability, AbilityKind};
use crate::cat::{Act, Posture, Role, Scar};
use crate::deeds::{DeedKind, DeedLog};
use crate::math::{Point, atan2, ease, heading, hypot, lerp, wrap_angle};
use crate::mind::{Behaviour, Interest};
use crate::missions::{MISSIONS, Progress, Stats};
use crate::movement::{Steer, TICK};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Order {
    #[default]
    Follow,
    Hold,
    Attack,
}

/// What a player presses. Everything after `interact` is a tap: the world clears it once it is used.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerInput {
    pub steer: Steer,
    /// Held.
    pub interact: bool,
    pub attack: bool,
    pub hiss: bool,
    pub blink: bool,
    pub meow: bool,
    /// Wash itself. Moving stops it.
    pub groom: bool,
    /// Use the signature ability.
    pub ability: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Player {
    pub id: u32,
    pub cat: u32,
    pub clan: u32,
    pub order: Order,
    pub respect: u32,
    /// Position in [`MISSIONS`]; their number once all are done.
    pub mission: usize,
    pub stats: Stats,
    pub deeds: DeedLog,
    pub input: PlayerInput,
    /// Progress on the scent post being marked, 0..1.
    pub mark: f64,
    /// What the interact button would do now. Empty when nothing.
    pub prompt: String,
    /// Names of clan cats lost for good.
    pub fallen: Vec<String>,
    pub deaths: u32,
    /// The cat this player came with. [`cat`](Self::cat) is the one played right now.
    pub own: u32,
    pub duo: Option<super::Duo>,
    pub(super) interact_was_down: bool,
}

impl World {
    /// Adds a player with a cat and a clan of their own, either new or as saved. Returns the player's id.
    pub fn add_player(&mut self, name: &str, clan: &str, color: u32, look: u32) -> u32 {
        let start = self.plan.start_block;
        let (player, i) = self.seat_player(name, clan, color, look);
        let block = &self.town.blocks[start];
        let (x, z) = (block.x, block.z - 2.0);
        self.place(i, x, 0.0, z);
        player
    }

    /// Adds a player and takes over the world state of their save.
    pub fn add_saved_player(&mut self, save: &Save) -> u32 {
        let (player, i) = self.seat_player(&save.name, &save.clan, save.color, save.look);
        self.restore(save, player, i);
        player
    }

    fn seat_player(&mut self, name: &str, clan_name: &str, color: u32, look: u32) -> (u32, usize) {
        let id = self.new_id();
        let clan = super::clans::PLAYER_CLANS + id;
        let home = self.plan.start_block;
        let i = self.spawn_cat(Newcomer {
            clan: Some(clan),
            role: Role::Player,
            home,
            seed: Some(look),
        });
        let cat = &mut self.cats[i];
        cat.name = name.to_owned();
        cat.scale = 1.0;
        cat.girth = 0.0015;
        cat.traits.strength = 1.15;
        cat.scars.clear();
        cat.hunger = 0.55;
        cat.ability = Some(Ability::new(AbilityKind::SlowTime));
        let cat = cat.id;
        let name = clan_name.to_owned();
        self.clans.push(Clan {
            id: clan,
            name,
            color,
            leader: Some(cat),
            rival: false,
            attack_in: 300.0,
        });
        self.players.push(Player {
            id,
            cat,
            clan,
            order: Order::Follow,
            respect: 0,
            mission: 0,
            stats: Stats::default(),
            deeds: DeedLog::default(),
            input: PlayerInput::default(),
            mark: 0.0,
            prompt: String::new(),
            fallen: Vec::new(),
            deaths: 0,
            own: cat,
            duo: None,
            interact_was_down: false,
        });
        (id, i)
    }

    /// Removes a player with their whole clan. Their turf falls free.
    pub fn remove_player(&mut self, id: u32) {
        let Some(p) = self.players.iter().position(|p| p.id == id) else {
            return;
        };
        let clan = self.players.remove(p).clan;
        self.cats.retain(|c| c.clan != Some(clan));
        for turf in &mut self.turf {
            if turf.owner == Some(clan) {
                turf.owner = None;
            }
        }
        self.clans.retain(|c| c.id != clan);
        self.wars.retain(|w| !w.involves(clan));
        self.scents.wipe_clan(clan);
        if self.story.as_ref().is_some_and(|s| s.player == id) {
            self.end_story();
        }
    }

    /// Gives the player's clan an order.
    pub fn order(&mut self, player: u32, order: Order) {
        let Some(p) = self.players.iter().position(|p| p.id == player) else {
            return;
        };
        self.players[p].order = order;
        let Some(leader) = self.index_of(self.players[p].cat) else {
            return;
        };
        for i in 0..self.cats.len() {
            if self.cats[i].clan != Some(self.players[p].clan) || self.cats[i].role != Role::Member
            {
                continue;
            }
            let foe = match order {
                Order::Attack => self
                    .nearest_foe(leader, 24.0)
                    .or_else(|| self.nearest_foe(i, 24.0)),
                _ => None,
            };
            let foe = foe.map(|f| self.cats[f].id);
            let here = self.cats[i].motion_point();
            let mind = &mut self.cats[i].mind;
            match (order, foe) {
                (Order::Attack, Some(foe)) => {
                    mind.drives.post = None;
                    mind.turn_on(foe);
                }
                (Order::Attack, None) => mind.forget_route(),
                (Order::Hold, _) => {
                    mind.drop_everything();
                    mind.drives.post = Some(here);
                }
                (Order::Follow, _) => {
                    mind.drives.post = None;
                    mind.drop_everything();
                }
            }
        }
        if self.cats[leader].action.is_none() {
            self.cats[leader].begin(Act::Meow, 0.6);
            self.sound(SoundKind::Meow, leader, 1.2);
        }
    }

    pub(super) fn log_deed(&mut self, p: usize, kind: DeedKind, at: Point, about: &str) {
        let (hour, block) = (self.hours(), self.town.grid.block_at(at.x, at.z));
        self.players[p].deeds.add(kind, hour, block, about);
    }

    // ------------------------------------------------------------ the step

    pub(super) fn step_player(&mut self, p: usize) {
        self.players[p].prompt.clear();
        let Some(i) = self.index_of(self.players[p].cat) else {
            return;
        };
        if self.cats[i].is_down() {
            self.move_cat(i, &Steer::default());
            self.cats[i].down_left -= TICK;
            if self.cats[i].down_left <= 0.0 {
                self.wake_up(p, i);
            }
            return;
        }
        self.step_action(i);
        let input = self.players[p].input;
        if input.ability {
            self.use_ability(i);
        }
        let wants_to_move = hypot(input.steer.x, input.steer.z) > 0.1 || input.steer.jump;
        let cat = &mut self.cats[i];
        let washing = [Act::Groom, Act::GroomOther, Act::Scratch]
            .into_iter()
            .any(|a| cat.acting(a));
        if washing && (wants_to_move || input.attack || input.hiss) {
            cat.action = None;
            cat.tending = None;
        }
        let cat = &self.cats[i];
        let rooted = [Act::Blink, Act::Hiss, Act::Eat, Act::Mark, Act::Rub]
            .into_iter()
            .any(|a| cat.acting(a));
        let steer = if rooted {
            Steer {
                x: 0.0,
                z: 0.0,
                jump: false,
                ..input.steer
            }
        } else {
            input.steer
        };
        self.move_cat(i, &steer);
        self.land_pounce(i);
        if input.attack {
            self.attack(i);
        }
        if input.hiss {
            self.hiss(i);
        }
        if input.meow && self.cats[i].action.is_none() {
            self.cats[i].begin(Act::Meow, 0.7);
            self.sound(SoundKind::Meow, i, 1.0);
        }
        let cat = &mut self.cats[i];
        let still = cat.motion.on_ground() && cat.motion.speed < 0.3 && !wants_to_move;
        if input.groom && cat.action.is_none() && still {
            cat.begin(Act::Groom, 4.0);
        }
        if input.blink && cat.action.is_none() && cat.motion.on_ground() && cat.blink_cooldown < 0.0
        {
            cat.begin(Act::Blink, 1.3);
            cat.blink_cooldown = 2.2;
            self.blink_at_someone(p, i);
        }
        let held = PlayerInput {
            steer: input.steer,
            interact: input.interact,
            ..PlayerInput::default()
        };
        self.players[p].input = held;

        self.live(i);
        self.weather_and_wear(i);
        if self.cats[i].idle > 3.0 {
            self.may_scratch(i);
        }
        if self.cats[i].motion.y > 4.5 && self.cats[i].motion.on_ground() {
            self.players[p].stats.roof = 1;
        }
        self.interact(p, i, input.interact);
        self.approach_strays(p, i);
        self.check_mission(p);
    }

    /// Moods, hunger and healing of a player's cat.
    fn live(&mut self, i: usize) {
        let foe = self.nearest_foe(i, 7.0).map(|f| self.cats[f].id);
        let me = &self.cats[i];
        let friend_near = self
            .cats
            .iter()
            .any(|o| o.id != me.id && o.clan == me.clan && o.distance(me) < 2.0);
        // A dog with more nerve than this cat has it worried from afar.
        let scared = self.cats.iter().filter(|o| o.is_dog() && !o.is_down());
        let scared = scared
            .filter(|o| o.distance(me) < 9.0 && o.posture != Posture::Sleep)
            .map(|o| (me.dread_of(o) * 2.0).clamp(0.0, 0.9))
            .fold(0.0, f64::max);
        let cat = &mut self.cats[i];
        let speed = cat.motion.speed;
        let calm = foe.is_none();
        cat.look = foe;
        let feelings = &mut cat.feelings;
        feelings.anger = lerp(
            feelings.anger,
            if calm { 0.0 } else { 0.7 },
            ease(3.0, TICK),
        );
        feelings.fear = (feelings.fear - TICK * 0.5).max(scared);
        let content = friend_near && calm && speed < 3.0;
        feelings.joy = lerp(
            feelings.joy,
            if content { 0.8 } else { 0.0 },
            ease(2.0, TICK),
        );
        let resting = speed < 0.1 && cat.motion.on_ground() && calm && cat.action.is_none();
        cat.idle = if resting { cat.idle + TICK } else { 0.0 };
        cat.posture = if cat.idle > 40.0 {
            Posture::Loaf
        } else if cat.idle > 7.0 {
            Posture::Sit
        } else {
            Posture::Stand
        };

        cat.hunger = (cat.hunger + TICK / 900.0 * (1.0 + speed * 0.15)).clamp(0.0, 1.0);
        if cat.hunger < 0.85 && calm {
            let rate = if cat.idle > 7.0 { 3.2 } else { 0.7 };
            cat.health = (cat.health + TICK * rate * (1.2 - cat.hunger)).min(100.0);
        }
        if cat.hunger >= 1.0 {
            cat.health = (cat.health - TICK * 0.4).max(8.0);
        }
        if cat.hunger > 0.9 {
            cat.motion.stamina = cat.motion.stamina.min(0.5);
        }
        let healing = if cat.posture == Posture::Stand {
            160.0
        } else {
            45.0
        };
        for wound in &mut cat.wounds {
            *wound = (*wound - TICK / healing).max(0.0);
        }
        cat.morale = 1.0;
    }

    /// Comes round at home, a little worse for wear.
    fn wake_up(&mut self, p: usize, i: usize) {
        if self.story_wakes(i) {
            return;
        }
        let (player, clan) = (self.players[p].id, self.players[p].clan);
        self.players[p].deaths += 1;
        self.players[p].respect = self.players[p].respect.saturating_sub(10);
        let own = self.turf.iter().position(|t| t.owner == Some(clan));
        let block = &self.town.blocks[own.unwrap_or(self.plan.start_block)];
        let (den, name) = (block.den, block.name.clone());
        let cat = &mut self.cats[i];
        cat.health = 55.0;
        cat.wounds = [0.0; 4];
        cat.wounds[self.rng.int(0, 3) as usize] = 0.35;
        if cat.scars.len() < Scar::MOST {
            cat.scars.push(Scar::random(&mut self.rng));
        }
        cat.feelings.anger = 0.0;
        self.place(i, den.x, 0.3, den.z);
        let (given_up, left): (Vec<_>, Vec<_>) = std::mem::take(&mut self.wars)
            .into_iter()
            .partition(|w| w.attacker == clan);
        self.wars = left;
        for war in given_up {
            let text = format!("Driven out of {}.", self.town.blocks[war.block].name);
            self.toast(player, text, Tone::Bad);
        }
        self.toast(
            player,
            format!("You drag yourself back to {name}. One more scar."),
            Tone::Bad,
        );
        for m in 0..self.cats.len() {
            let c = &self.cats[m];
            if m != i && c.clan == Some(clan) && !c.lost && c.health > 0.0 {
                let (dx, dz) = (self.rng.range(-1.5, 1.5), self.rng.range(-1.5, 1.5));
                self.place(m, den.x + dx, 0.3, den.z + dz);
            }
        }
    }

    // ------------------------------------------------------------ making friends

    /// Slow blinking at a cat that can see you builds trust (Humphrey et al. 2020).
    fn blink_at_someone(&mut self, p: usize, i: usize) {
        if self.blink_at_partner(p, i) {
            return;
        }
        let me = &self.cats[i];
        let (fx, fz) = heading(me.motion.yaw);
        let sees_it = |o: &crate::cat::Cat| {
            let (dx, dz) = (o.motion.x - me.motion.x, o.motion.z - me.motion.z);
            let d = o.distance(me);
            o.is_stray()
                && (0.1..=5.0).contains(&d)
                && (dx * fx + dz * fz) / d >= 0.2
                && wrap_angle(atan2(-dx, -dz) - o.motion.yaw).abs() <= 1.9
        };
        let Some(o) = self.cats.iter().position(sees_it) else {
            return;
        };
        let me = me.id;
        let stray = &mut self.cats[o];
        stray.mind.take_interest(me, 5.0);
        stray.look = Some(me);
        stray.mind.blink_back = 0.9;
        let gain = 15.0 * (1.25 - stray.traits.boldness * 0.3);
        self.gain_trust(p, o, gain);
    }

    /// Strays warm to a calm cat nearby and bolt from one that charges at them.
    fn approach_strays(&mut self, p: usize, i: usize) {
        let me = self.cats[i].presence();
        for o in 0..self.cats.len() {
            let d = self.cats[o].distance_to(me.at.x, me.at.z);
            if !self.cats[o].is_stray() || self.cats[o].truce || d > 6.0 {
                continue;
            }
            let stray = &mut self.cats[o];
            let shy = stray.traits.personality.skittish - 0.6;
            if shy > 0.0 && !me.low && me.speed > 1.2 && d < 2.0 + 5.0 * shy {
                // The shy ones slip away from anyone who just walks up. Creep, or sit and blink.
                let trusts = stray.trust_in(self.players[p].id) > 40.0;
                if !trusts && stray.mind.drives.alarm.is_none() {
                    self.slip_away(o, me.at);
                }
            } else if me.speed > 3.2 && d < 4.0 {
                let trust = stray.trust_in(self.players[p].id);
                let fear = &mut stray.feelings.fear;
                *fear = (*fear + TICK * 1.6 * (1.3 - stray.traits.boldness)).min(1.0);
                if *fear > 0.85 && trust < 70.0 {
                    self.spook(o, (me.at.x, me.at.z), 0.9);
                }
            } else if d < 3.4 && me.speed < 0.9 && stray.mind.drives.alarm.is_none() {
                stray.look = Some(me.id);
                if matches!(stray.mind.behaviour, Behaviour::Wander | Behaviour::Idle)
                    && stray.mind.drives.interest.is_none()
                {
                    stray.mind.drives.stroll = None;
                    stray.mind.drives.interest = Some(Interest {
                        subject: me.id,
                        left: 3.0,
                    });
                }
                self.gain_trust(p, o, TICK * if me.low { 2.6 } else { 1.1 });
            }
        }
    }

    /// Moves off to a comfortable distance, without holding it against anyone.
    fn slip_away(&mut self, o: usize, from: Point) {
        let stray = &mut self.cats[o];
        let here = stray.motion_point();
        stray.feelings.fear = stray.feelings.fear.max(0.4);
        let (dx, dz) = heading(atan2(here.x - from.x, here.z - from.z));
        let goal = Point {
            x: here.x + dx * 6.0,
            z: here.z + dz * 6.0,
        };
        self.flee_to(o, goal, 1.6);
    }

    pub(super) fn gain_trust(&mut self, p: usize, o: usize, amount: f64) {
        let player = self.players[p].id;
        let cat = &mut self.cats[o];
        // Friendly cats come round sooner.
        let warmth = 0.75 + 0.5 * cat.traits.personality.friendly;
        let trust = (cat.trust_in(player) + amount * warmth).clamp(0.0, 100.0);
        cat.set_trust(player, trust);
        if amount > 5.0 {
            cat.feelings.fear = 0.0;
            cat.feelings.joy = 1.0;
        }
        if trust >= 100.0 && !cat.truce {
            self.recruit(p, o);
        }
    }

    fn recruit(&mut self, p: usize, o: usize) {
        let (player, clan) = (self.players[p].id, self.players[p].clan);
        if self.clan_size(clan) >= self.clan_cap(&self.players[p]) {
            self.cats[o].set_trust(player, 90.0);
            self.toast(
                player,
                "Your clan is full. Hold more turf to feed more cats.",
                Tone::Info,
            );
            return;
        }
        let cat = &mut self.cats[o];
        cat.clan = Some(clan);
        cat.role = Role::Member;
        cat.feelings.joy = 1.0;
        cat.mind.drop_everything();
        let (name, at) = (cat.name.clone(), cat.motion_point());
        self.players[p].stats.friends += 1;
        self.players[p].respect += 12;
        self.sound(SoundKind::Purr, o, 1.0);
        self.log_deed(p, DeedKind::Befriended, at, &name);
        let text = format!("{name} joins the {}.", self.clan_name(clan));
        self.toast(player, text, Tone::Good);
    }

    // ------------------------------------------------------------ the story

    /// Cats a clan can feed: more turf and more respect allow more.
    pub fn clan_cap(&self, player: &Player) -> u32 {
        (4 + self.turf_of(player.clan) * 2 + player.respect / 80).min(14)
    }

    /// How a player's current mission stands: done so far and needed. `None` once all are done.
    pub fn mission_progress(&self, player: &Player) -> Option<(u32, u32)> {
        let mission = MISSIONS.get(player.mission)?;
        Some((mission.value(&self.progress_of(player)), mission.target))
    }
    fn progress_of<'a>(&self, player: &'a Player) -> Progress<'a> {
        Progress {
            stats: &player.stats,
            clan: self.clan_size(player.clan),
            turf: self.turf_of(player.clan),
        }
    }

    fn check_mission(&mut self, p: usize) {
        if self.story_is_on() {
            return;
        }
        let player = &self.players[p];
        let Some(mission) = MISSIONS.get(player.mission) else {
            return;
        };
        if mission.is_done(&self.progress_of(player)) {
            let player = &mut self.players[p];
            player.respect += mission.reward;
            player.mission += 1;
            self.events.push(GameEvent::Mission {
                to: player.id,
                index: player.mission,
            });
        }
    }
}

/// What a stray sees of a cat coming near.
struct Presence {
    id: u32,
    at: Point,
    speed: f64,
    /// Crouching or resting, which looks harmless.
    low: bool,
}

impl crate::cat::Cat {
    fn presence(&self) -> Presence {
        Presence {
            id: self.id,
            at: self.motion_point(),
            speed: self.motion.speed,
            low: self.motion.crouch > 0.5 || self.posture != Posture::Stand,
        }
    }
}
