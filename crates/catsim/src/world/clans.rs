//! Clans, their turf, and the wars over it.

use super::spawn::Newcomer;
use super::{GameEvent, Tone, World};
use crate::cat::Role;
use crate::deeds::DeedKind;
use crate::math::{Point, dist2};
use crate::mind::Behaviour;
use crate::scent::{Message, Mood, PostId, Scent};
use serde::{Deserialize, Serialize};

/// Ids above this belong to players' clans, those up to it to rivals.
pub(super) const PLAYER_CLANS: u32 = 100;

pub fn is_player_clan(clan: u32) -> bool {
    clan > PLAYER_CLANS
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clan {
    pub id: u32,
    pub name: String,
    /// 0xRRGGBB.
    pub color: u32,
    pub leader: Option<u32>,
    /// Run by the game rather than a player.
    pub rival: bool,
    /// Seconds until a rival considers its next attack.
    pub(crate) attack_in: f64,
}

/// Who holds a block. Which posts are marked is in the [scent marks](crate::scent).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Turf {
    pub owner: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct War {
    pub block: usize,
    pub attacker: u32,
    pub defender: u32,
    /// Cats each side can still lose.
    pub attackers_left: i32,
    pub defenders_left: i32,
    /// Seconds since it began.
    pub time: f64,
    /// Seconds without any player of either side nearby.
    pub(crate) unattended: f64,
    /// Seconds until rivals are called to the block again.
    pub(crate) call_in: f64,
}

impl War {
    pub fn involves(&self, clan: u32) -> bool {
        self.attacker == clan || self.defender == clan
    }
}

/// Reach of a battle from the middle of its block.
const BATTLEFIELD: f64 = 45.0;

impl World {
    pub fn clan(&self, id: u32) -> Option<&Clan> {
        self.clans.iter().find(|c| c.id == id)
    }
    pub(crate) fn clan_name(&self, id: u32) -> String {
        self.clan(id)
            .map_or_else(|| "strays".into(), |c| c.name.clone())
    }
    /// Living cats of a clan, its leader included.
    pub fn clan_cats(&self, clan: u32) -> impl Iterator<Item = &crate::cat::Cat> {
        self.cats
            .iter()
            .filter(move |c| c.clan == Some(clan) && !c.lost)
    }
    pub fn clan_size(&self, clan: u32) -> u32 {
        self.clan_cats(clan).count() as u32
    }
    /// Number of blocks a clan holds.
    pub fn turf_of(&self, clan: u32) -> u32 {
        self.turf.iter().filter(|t| t.owner == Some(clan)).count() as u32
    }
    /// Whose scent is on each post of a block.
    pub fn marks_on(&self, block: usize) -> [Option<u32>; 3] {
        [0, 1, 2].map(|post| {
            self.scents
                .on_post(PostId { block, post })
                .and_then(|s| s.clan)
        })
    }
    pub(super) fn posts_marked_by(&self, block: usize, clan: u32) -> usize {
        self.marks_on(block)
            .iter()
            .filter(|m| **m == Some(clan))
            .count()
    }

    pub(super) fn take_block(&mut self, block: usize, clan: u32) {
        self.turf[block].owner = Some(clan);
        self.scent_block(block, clan);
        self.events.push(GameEvent::Turf { block, owner: clan });
    }

    /// Covers every post of a block with a clan's scent.
    pub(super) fn scent_block(&mut self, block: usize, clan: u32) {
        let author = self
            .clan(clan)
            .and_then(|c| c.leader)
            .and_then(|l| self.cat(l));
        let author = author.or_else(|| self.clan_cats(clan).next());
        let Some((author, name)) = author.map(|c| (c.id, c.name.clone())) else {
            return;
        };
        for (post, at) in self.town.blocks[block].posts.into_iter().enumerate() {
            self.scents.leave(Scent {
                author,
                name: name.clone(),
                clan: Some(clan),
                message: Message::Territory,
                mood: Mood::Calm,
                tick: self.tick,
                x: at.x,
                y: self.town.collision.terrain.height(at.x, at.z),
                z: at.z,
                post: Some(PostId { block, post }),
            });
        }
    }

    // ------------------------------------------------------------ war

    pub(super) fn start_war(&mut self, block: usize, attacker: u32, defender: u32) {
        if self.wars.iter().any(|w| w.block == block) {
            return;
        }
        let (a, d) = (
            self.clan_size(attacker) as i32,
            self.clan_size(defender) as i32,
        );
        let (attackers_left, defenders_left) = if is_player_clan(attacker) {
            (a + 3, (f64::from(d) * 0.6).ceil().clamp(3.0, 7.0) as i32)
        } else {
            (a.min(5), d + 2)
        };
        self.wars.push(War {
            block,
            attacker,
            defender,
            attackers_left,
            defenders_left,
            time: 0.0,
            unattended: 0.0,
            call_in: 0.0,
        });
        let name = self.town.blocks[block].name.clone();
        let (them, us) = (self.clan_name(defender), self.clan_name(attacker));
        self.tell_clan(
            attacker,
            &format!("Turf war for {name}. Rout the {them}."),
            Tone::Bad,
        );
        self.tell_clan(
            defender,
            &format!("The {us} are moving on {name}. Defend it."),
            Tone::Bad,
        );
    }

    /// A fighter is out of the war it stands in: beaten or running.
    pub(crate) fn count_out(&mut self, i: usize) {
        let cat = &self.cats[i];
        let Some(clan) = cat.clan else { return };
        for war in &mut self.wars {
            let block = &self.town.blocks[war.block];
            if cat.distance_to(block.x, block.z) >= BATTLEFIELD {
                continue;
            }
            if clan == war.attacker {
                war.attackers_left -= 1;
            } else if clan == war.defender {
                war.defenders_left -= 1;
            }
        }
    }

    /// Slow, large-scale events, run twice a second.
    pub(super) fn direct(&mut self, seconds: f64) {
        let mut wars = std::mem::take(&mut self.wars);
        for war in &mut wars {
            self.direct_war(war, seconds);
        }
        let (over, going_on) = wars
            .into_iter()
            .partition(|w| w.attackers_left <= 0 || w.defenders_left <= 0);
        self.wars = going_on;
        for war in &over as &Vec<War> {
            self.end_war(war);
        }
        for k in 0..self.clans.len() {
            if self.clans[k].rival {
                self.direct_rival(k, seconds);
            }
        }
        self.direct_strays(seconds);
        self.replenish_prey(seconds);
        self.repair(seconds);
    }

    fn direct_war(&mut self, war: &mut War, seconds: f64) {
        war.time += seconds;
        war.call_in -= seconds;
        if war.call_in <= 0.0 {
            war.call_in = 7.0;
            self.call_to_arms(war, war.attacker, war.attackers_left);
            self.call_to_arms(war, war.defender, war.defenders_left);
        }
        let (x, z) = (self.town.blocks[war.block].x, self.town.blocks[war.block].z);
        let sides = self.players.iter().filter(|p| war.involves(p.clan));
        let attended = sides
            .filter_map(|p| self.cat(p.cat))
            .any(|c| c.distance_to(x, z) < BATTLEFIELD + 1.0);
        war.unattended = if attended {
            0.0
        } else {
            war.unattended + seconds
        };
        if war.unattended > 25.0 {
            // Nobody there: settle it on numbers.
            let guards = self
                .cats
                .iter()
                .filter(|c| c.clan == Some(war.defender) && c.role == Role::Member);
            let guards = guards.filter(|c| c.distance_to(x, z) < 30.0).count();
            let holds = (0.35 + guards as f64 * 0.16).clamp(0.0, 0.9);
            if is_player_clan(war.attacker) || self.rng.chance(holds) {
                war.attackers_left = 0;
            } else {
                war.defenders_left = 0;
            }
        }
    }

    /// Sends a rival clan's nearest cats to the block, from just outside it if nobody is looking.
    fn call_to_arms(&mut self, war: &War, side: u32, left: i32) {
        if is_player_clan(side) {
            return;
        }
        let (x, z) = (self.town.blocks[war.block].x, self.town.blocks[war.block].z);
        let able = |c: &crate::cat::Cat| {
            c.clan == Some(side) && c.health > 0.0 && c.mind.behaviour != Behaviour::Flee
        };
        let mut crew: Vec<(f64, usize)> = (self.cats.iter().enumerate())
            .filter(|(_, c)| able(c))
            .map(|(i, c)| (dist2(c.motion.x, c.motion.z, x, z), i))
            .collect();
        crew.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (far2, i) in crew.into_iter().take(left.max(0) as usize) {
            let cat = &self.cats[i];
            if cat.role == Role::Leader && cat.home != war.block {
                continue;
            }
            if far2 > 32.0 * 32.0 && !self.player_within(cat.motion.x, cat.motion.z, 26.0) {
                let (gx, gz) = (x + self.rng.side() * 23.0, z + self.rng.range(-20.0, 20.0));
                if !self.player_within(gx, gz, 14.0) {
                    self.place(i, gx, 0.1, gz);
                }
            }
            if self.cats[i].mind.behaviour != Behaviour::Fight {
                let goal = Point {
                    x: x + self.rng.range(-9.0, 9.0),
                    z: z + self.rng.range(-9.0, 9.0),
                };
                self.send_to(i, goal, 9.0);
            }
        }
    }

    fn end_war(&mut self, war: &War) {
        let won = war.defenders_left <= 0;
        if won {
            self.take_block(war.block, war.attacker);
        }
        let loser = if won { war.defender } else { war.attacker };
        if !is_player_clan(loser) {
            for i in 0..self.cats.len() {
                if self.cats[i].clan == Some(loser) && self.cats[i].health > 0.0 {
                    let den = self.town.blocks[self.cats[i].home].den;
                    self.flee_to(i, den, 10.0);
                }
            }
        }
        let block = &self.town.blocks[war.block];
        let (name, at) = (
            block.name.clone(),
            Point {
                x: block.x,
                z: block.z,
            },
        );
        let (attacker, defender) = (self.clan_name(war.attacker), self.clan_name(war.defender));
        for p in 0..self.players.len() {
            let (text, tone, deed) = match (self.players[p].clan, won) {
                (c, true) if c == war.attacker => {
                    self.players[p].stats.takeovers += 1;
                    (
                        format!("{name} is yours. The {defender} scatter."),
                        Tone::Good,
                        Some(DeedKind::ConqueredBlock),
                    )
                }
                (c, false) if c == war.attacker => (
                    format!("The attack on {name} is over. They kept it."),
                    Tone::Bad,
                    None,
                ),
                (c, true) if c == war.defender => (
                    format!("{name} is lost to the {attacker}."),
                    Tone::Bad,
                    None,
                ),
                (c, false) if c == war.defender => {
                    self.players[p].stats.defended += 1;
                    (
                        format!("{name} holds. They will think twice."),
                        Tone::Good,
                        Some(DeedKind::DefendedBlock),
                    )
                }
                _ => continue,
            };
            if let Some(deed) = deed {
                self.players[p].respect += 25;
                self.log_deed(p, deed, at, &name);
            }
            self.toast(self.players[p].id, text, tone);
        }
    }

    // ------------------------------------------------------------ keeping the town alive

    /// Rivals recruit, and now and then attack a player's block.
    fn direct_rival(&mut self, k: usize, seconds: f64) {
        let id = self.clans[k].id;
        let own = self.turf_of(id) as usize;
        let crew = self.cats.iter().filter(|c| c.clan == Some(id)).count();
        if own > 0 && crew < (3 + own * 2).min(9) && self.rng.chance(seconds / 45.0) {
            let home = self
                .turf
                .iter()
                .position(|t| t.owner == Some(id))
                .unwrap_or(0);
            self.spawn_unseen(Newcomer {
                clan: Some(id),
                role: Role::Member,
                home,
                seed: None,
            });
        }
        self.clans[k].attack_in -= seconds;
        if self.clans[k].attack_in >= 0.0 {
            return;
        }
        self.clans[k].attack_in = self.rng.range(170.0, 300.0);
        if crew < 3 || self.wars.len() >= 2 {
            return;
        }
        let of_players = |(b, t): (usize, &Turf)| {
            let owner = t.owner.filter(|&o| is_player_clan(o))?;
            (!self.wars.iter().any(|w| w.block == b)).then_some((b, owner))
        };
        let targets: Vec<(usize, u32)> = self
            .turf
            .iter()
            .enumerate()
            .filter_map(of_players)
            .collect();
        if !targets.is_empty() && self.rng.chance(0.75) {
            let (block, owner) = self.rng.pick(&targets);
            self.start_war(block, id, owner);
        }
    }

    fn direct_strays(&mut self, seconds: f64) {
        let strays = self.cats.iter().filter(|c| c.role == Role::Stray).count();
        if strays < 9 && self.rng.chance(seconds / 40.0) {
            let home = self.rng.int(0, self.town.blocks.len() as i32 - 1) as usize;
            self.spawn_unseen(Newcomer {
                clan: None,
                role: Role::Stray,
                home,
                seed: None,
            });
        }
    }

    fn spawn_unseen(&mut self, who: Newcomer) {
        let block = &self.town.blocks[who.home];
        if !self.player_within(block.x, block.z, 40.0) {
            self.spawn_cat(who);
        }
    }
}
