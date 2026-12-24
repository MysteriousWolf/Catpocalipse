//! Signature abilities: one per animal, slightly supernatural, short, and slow to recharge.
//!
//! Slow time needs a world with nobody else in it: [`World::pace`](crate::World::pace) then tells the host
//! to run fewer steps per second. In shared worlds it only slows the animals around whoever uses it,
//! never another player or their clan.

use crate::cat::Role;
use crate::movement::TICK;
use crate::world::{GameEvent, SoundKind, World, is_player_clan};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AbilityKind {
    SlowTime,
    /// Shrugs off half of every blow and cannot be knocked down or out.
    Unshakable,
}

impl AbilityKind {
    /// How long it lasts, in seconds of whoever plays.
    pub fn duration(self) -> f64 {
        match self {
            Self::SlowTime => 6.0,
            Self::Unshakable => 5.0,
        }
    }
    /// Seconds from empty to ready.
    pub fn recharge(self) -> f64 {
        match self {
            Self::SlowTime => 60.0,
            Self::Unshakable => 75.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ability {
    pub kind: AbilityKind,
    /// 0..1. Only a full one can be used.
    pub charge: f64,
    pub active: bool,
}

impl Ability {
    pub fn new(kind: AbilityKind) -> Self {
        Self {
            kind,
            charge: 1.0,
            active: false,
        }
    }
    pub fn is_ready(&self) -> bool {
        !self.active && self.charge >= 1.0
    }
    fn step(&mut self, seconds: f64) {
        if self.active {
            self.charge -= seconds / self.kind.duration();
            if self.charge <= 0.0 {
                self.charge = 0.0;
                self.active = false;
            }
        } else {
            self.charge = (self.charge + seconds / self.kind.recharge()).min(1.0);
        }
    }
}

/// How fast a world with a single player runs in slow time.
const SLOW_PACE: f64 = 0.4;
/// Reach of slow time in a shared world.
const SLOW_REACH: f64 = 10.0;

impl World {
    /// World seconds per real second. The host multiplies the time that passed by this before it
    /// turns it into steps, so slow motion stays smooth and a step is always a step.
    pub fn pace(&self) -> f64 {
        let slow = !self.is_shared()
            && self.players.iter().any(|p| {
                self.index_of(p.cat)
                    .is_some_and(|i| self.uses(i, AbilityKind::SlowTime))
            });
        if slow { SLOW_PACE } else { 1.0 }
    }

    /// Whether other people play here too, or could.
    pub fn is_shared(&self) -> bool {
        self.shared || self.players.len() > 1
    }

    /// Gives a cat an ability, fully charged. It replaces the one it had.
    pub fn set_ability(&mut self, cat: u32, kind: AbilityKind) {
        if let Some(cat) = self.cat_mut(cat) {
            cat.ability = Some(Ability::new(kind));
        }
    }

    pub(crate) fn uses(&self, i: usize, kind: AbilityKind) -> bool {
        self.cats[i]
            .ability
            .is_some_and(|a| a.active && a.kind == kind)
    }

    /// Starts a cat's ability. False when it has none, or it is not ready.
    pub(crate) fn use_ability(&mut self, i: usize) -> bool {
        let cat = &mut self.cats[i];
        if cat.is_down() {
            return false;
        }
        let Some(ability) = cat.ability.as_mut().filter(|a| a.is_ready()) else {
            return false;
        };
        ability.active = true;
        let (id, at) = (cat.id, [cat.motion.x, cat.motion.y, cat.motion.z]);
        self.events.push(GameEvent::Sound {
            sound: SoundKind::Ability,
            id,
            at,
            v: 1.0,
        });
        true
    }

    pub(crate) fn step_ability(&mut self, i: usize) {
        let seconds = TICK / self.pace();
        if let Some(ability) = &mut self.cats[i].ability {
            ability.step(seconds);
        }
        if !self.is_shared() || !self.uses(i, AbilityKind::SlowTime) {
            return;
        }
        let me = &self.cats[i];
        let (clan, at) = (me.clan, me.motion_point());
        for o in &mut self.cats {
            let out_of_bounds = o.role == Role::Player || o.clan.is_some_and(is_player_clan);
            if !out_of_bounds && o.clan != clan && o.distance_to(at.x, at.z) < SLOW_REACH {
                o.slowed = 0.2;
            }
        }
    }
}
