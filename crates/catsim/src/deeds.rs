//! What a player did that others might talk about. Nothing depends on it yet.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeedKind {
    /// Gave food to a stray.
    FedStray,
    /// Won a stray over.
    Befriended,
    /// Took a block nobody held.
    ClaimedBlock,
    /// Took a block from another clan.
    ConqueredBlock,
    DefendedBlock,
    BeatLeader,
    /// Knocked out a stray.
    BeatStray,
    StoleFish,
    AteSomeonesDinner,
    /// Groomed ticks out of someone's fur.
    PickedTicks,
    /// Stood between a nursery and those sent to empty it.
    ProtectedKittens,
    DroveOutBoss,
    /// Hit the one cat that is on their side.
    HurtPartner,
}

impl DeedKind {
    /// Good above zero, bad below.
    pub fn weight(self) -> i32 {
        match self {
            Self::ProtectedKittens => 3,
            Self::Befriended | Self::DefendedBlock => 2,
            Self::FedStray | Self::PickedTicks | Self::DroveOutBoss => 1,
            Self::ClaimedBlock | Self::ConqueredBlock | Self::BeatLeader => 0,
            Self::StoleFish | Self::AteSomeonesDinner => -1,
            Self::BeatStray | Self::HurtPartner => -3,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Deed {
    pub kind: DeedKind,
    /// Kept with the deed, so that later changes to the scale do not rewrite history.
    pub weight: i32,
    /// Hours since the player's world began.
    pub hour: f64,
    pub block: Option<usize>,
    /// Who or what it was done to.
    pub about: String,
}

/// Oldest deeds are dropped beyond this many. The balance keeps counting them.
const MOST: usize = 200;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DeedLog {
    pub deeds: Vec<Deed>,
    /// Sum of all weights ever.
    pub balance: i32,
}

impl DeedLog {
    pub(crate) fn add(&mut self, kind: DeedKind, hour: f64, block: Option<usize>, about: &str) {
        let weight = kind.weight();
        self.balance += weight;
        if self.deeds.len() >= MOST {
            self.deeds.remove(0);
        }
        self.deeds.push(Deed {
            kind,
            weight,
            hour,
            block,
            about: about.into(),
        });
    }
}
