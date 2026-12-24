//! Saved games: versioned JSON, read with suspicion.

use super::spawn::Newcomer;
use super::story::SavedStory;
use super::{World, is_player_clan};
use crate::ability::AbilityKind;
use crate::cat::{Care, Cat, Personality, Role, Scar, Traits};
use crate::deeds::DeedLog;
use crate::math::Point;
use crate::missions::{MISSIONS, Stats};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Who holds a block, from the player's point of view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Holder {
    Nobody,
    Me,
    Rival(u32),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedCat {
    pub name: String,
    pub seed: u32,
    pub scale: f64,
    pub girth: f64,
    pub age: f64,
    pub traits: Traits,
    pub scars: Vec<Scar>,
    #[serde(default)]
    pub care: Care,
    /// Friendship with the player's cat.
    #[serde(default)]
    pub bond: f64,
}

/// One player's game. Version 1 was written by the TypeScript game and is still read.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Save {
    /// Format version.
    v: u32,
    /// Seed of the town. Make the [`World`] from this before adding the player.
    pub seed: u32,
    pub time: f64,
    pub day: u32,
    pub name: String,
    pub clan: String,
    pub color: u32,
    pub look: u32,
    pub turf: Vec<Holder>,
    pub respect: u32,
    pub mission: usize,
    pub stats: Stats,
    #[serde(default)]
    pub deeds: DeedLog,
    pub fallen: Vec<String>,
    pub beaten: Vec<String>,
    pub cats: Vec<SavedCat>,
    pub scars: Vec<Scar>,
    pub at: [f64; 3],
    pub hunger: f64,
    /// The player's own cat. Saves from before cats had a character lack this: the looks then decide.
    #[serde(default)]
    pub traits: Option<Traits>,
    #[serde(default)]
    pub care: Care,
    #[serde(default)]
    pub ability: Option<AbilityKind>,
    /// Where the story stands. `None` for a cat of the player's own making, and in saves up to version 2.
    #[serde(default)]
    pub story: Option<SavedStory>,
    /// The other half of the duo, and whether the player was playing that one.
    #[serde(default)]
    pub partner: Option<SavedCat>,
    #[serde(default)]
    pub as_partner: bool,
}

#[derive(Debug, PartialEq)]
pub enum SaveError {
    /// Not a save, or damaged.
    Unreadable(String),
    /// Written by a later version of the game.
    TooNew(u64),
}

impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreadable(why) => write!(f, "this save cannot be read: {why}"),
            Self::TooNew(v) => write!(
                f,
                "this save is from a newer version of the game (format {v})"
            ),
        }
    }
}
impl std::error::Error for SaveError {}
impl From<serde_json::Error> for SaveError {
    fn from(e: serde_json::Error) -> Self {
        Self::Unreadable(e.to_string())
    }
}

/// Most cats a clan can ever have besides its leader.
const MOST_CATS: usize = 13;

impl Save {
    pub const VERSION: u32 = 3;

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("a save is plain data")
    }

    /// Reads any version up to the current one.
    pub fn from_json(text: &str) -> Result<Self, SaveError> {
        let value: Value = serde_json::from_str(text)?;
        let version = value.get("v").and_then(Value::as_u64);
        match version {
            Some(1) => Ok(serde_json::from_value::<SaveV1>(value)?.into()),
            // Version 2 knew no story and no duo. Without them it is a game of one cat, which it was.
            Some(2 | 3) => Ok(Self {
                v: Self::VERSION,
                ..serde_json::from_value(value)?
            }),
            Some(v) => Err(SaveError::TooNew(v)),
            None => Err(SaveError::Unreadable("it has no version".into())),
        }
    }
}

/// The format of the TypeScript game. In `turf`, -1 is nobody and 0 is the player.
#[derive(Deserialize)]
struct SaveV1 {
    seed: u32,
    time: f64,
    name: String,
    clan: String,
    color: u32,
    look: u32,
    turf: Vec<i64>,
    respect: u32,
    mission: usize,
    stats: Stats,
    fallen: Vec<String>,
    #[serde(default)]
    beaten: Vec<String>,
    cats: Vec<CatV1>,
    scars: Vec<Scar>,
    at: [f64; 3],
    hunger: f64,
}

#[derive(Deserialize)]
struct CatV1 {
    name: String,
    seed: u32,
    scale: f64,
    girth: f64,
    str: f64,
    bold: f64,
    scars: Vec<Scar>,
}

impl From<SaveV1> for Save {
    fn from(old: SaveV1) -> Self {
        let holder = |o: i64| match u32::try_from(o) {
            Err(_) => Holder::Nobody,
            Ok(0) => Holder::Me,
            Ok(clan) => Holder::Rival(clan),
        };
        let cat = |c: CatV1| SavedCat {
            name: c.name,
            seed: c.seed,
            scale: c.scale,
            girth: c.girth,
            age: 3.0,
            traits: Traits {
                strength: c.str,
                boldness: c.bold,
                personality: Personality::default(),
                energy: 0.5,
                hates_rain: 0.5,
                responses: Vec::new(),
            },
            scars: c.scars,
            care: Care::default(),
            bond: 0.0,
        };
        Self {
            v: Self::VERSION,
            seed: old.seed,
            time: old.time,
            day: 0,
            name: old.name,
            clan: old.clan,
            color: old.color,
            look: old.look,
            turf: old.turf.into_iter().map(holder).collect(),
            respect: old.respect,
            mission: old.mission,
            stats: old.stats,
            deeds: DeedLog::default(),
            fallen: old.fallen,
            beaten: old.beaten,
            cats: old.cats.into_iter().map(cat).collect(),
            scars: old.scars,
            at: old.at,
            hunger: old.hunger,
            traits: None,
            care: Care::default(),
            ability: None,
            story: None,
            partner: None,
            as_partner: false,
        }
    }
}

impl World {
    /// A player's game as it stands, or `None` if there is no such player.
    pub fn save(&self, player: u32) -> Option<Save> {
        let p = self.player(player)?;
        let (cat, clan) = (self.cat(p.own)?, self.clan(p.clan)?);
        // Wherever the player is, as whichever cat.
        let at = &self.cat(p.cat)?.motion;
        let holder = |owner: Option<u32>| match owner {
            Some(o) if o == p.clan => Holder::Me,
            Some(o) if !is_player_clan(o) => Holder::Rival(o),
            _ => Holder::Nobody,
        };
        let partner = (p.duo.as_ref()).map(|d| if d.other == p.own { p.cat } else { d.other });
        let in_story = |id: u32| {
            let story = self.story.as_ref().filter(|_| self.story_is_on());
            story.is_some_and(|s| s.has(id))
        };
        let members = self.clan_cats(p.clan).filter(|c| {
            c.role == Role::Member && c.id != p.own && Some(c.id) != partner && !in_story(c.id)
        });
        let saved = |c: &Cat| SavedCat {
            name: c.name.clone(),
            seed: c.seed,
            scale: c.scale,
            girth: c.girth,
            age: c.age,
            traits: c.traits.clone(),
            scars: c.scars.clone(),
            care: c.care,
            bond: c.bond_with(p.own),
        };
        Some(Save {
            v: Save::VERSION,
            seed: self.town.seed,
            time: self.time,
            day: self.day,
            name: cat.name.clone(),
            clan: clan.name.clone(),
            color: clan.color,
            look: cat.seed,
            turf: self.turf.iter().map(|t| holder(t.owner)).collect(),
            respect: p.respect,
            mission: p.mission,
            stats: p.stats.clone(),
            deeds: p.deeds.clone(),
            fallen: p.fallen.clone(),
            beaten: self.beaten.clone(),
            cats: members.map(saved).collect(),
            scars: cat.scars.clone(),
            at: [at.x, at.y, at.z],
            hunger: cat.hunger,
            traits: Some(cat.traits.clone()),
            care: cat.care,
            ability: cat.ability.map(|a| a.kind),
            story: self.saved_story(player),
            partner: partner.and_then(|id| self.cat(id)).map(saved),
            as_partner: partner == Some(p.cat),
        })
    }

    /// Applies a save to a player just seated, whose cat is at `i`. Numbers out of range are pulled in.
    pub(super) fn restore(&mut self, save: &Save, player: u32, i: usize) {
        self.time = save.time.clamp(0.0, 23.999);
        self.day = save.day;
        self.beaten.clone_from(&save.beaten);
        for k in 0..self.clans.len() {
            let leader = self.clans[k]
                .leader
                .and_then(|l| self.cat(l))
                .filter(|_| self.clans[k].rival);
            if let Some(id) = leader
                .filter(|l| self.beaten.contains(&l.name))
                .map(|l| l.id)
            {
                self.clans[k].leader = None;
                self.cats.retain(|c| c.id != id);
            }
        }
        // Leaders may have gone, so look the cat up again.
        let Some(p) = self.players.iter().position(|p| p.id == player) else {
            return;
        };
        let (cat, clan) = (self.players[p].cat, self.players[p].clan);
        let i = self.index_of(cat).unwrap_or(i);
        for (block, holder) in save.turf.iter().enumerate().take(self.turf.len()) {
            let owner = match *holder {
                Holder::Me => Some(clan),
                Holder::Rival(id) if self.clan(id).is_some_and(|c| c.rival) => Some(id),
                _ => None,
            };
            if owner != self.turf[block].owner {
                self.turf[block].owner = owner;
                self.scents.wipe_block(block);
                if let Some(owner) = owner {
                    self.scent_block(block, owner);
                }
            }
        }
        let p = &mut self.players[p];
        p.respect = save.respect;
        p.mission = save.mission.min(MISSIONS.len());
        p.stats = save.stats.clone();
        p.deeds = save.deeds.clone();
        p.fallen.clone_from(&save.fallen);

        self.cats[i].hunger = save.hunger.clamp(0.0, 1.0);
        self.cats[i].scars = save.scars.iter().copied().take(Scar::MOST).collect();
        self.cats[i].care = save.care.sane();
        if let Some(traits) = &save.traits {
            self.cats[i].traits = traits.clone();
        }
        if let Some(kind) = save.ability {
            self.set_ability(cat, kind);
        }
        let [x, y, z] = save.at;
        let (x, z) = self.town.grid.clamp(x, z, 0.0);
        self.place(i, x, y, z);
        let (start, player_cat) = (self.plan.start_block, cat);
        for saved in save.cats.iter().take(MOST_CATS) {
            let m = self.spawn_cat(Newcomer {
                clan: Some(clan),
                role: Role::Member,
                home: start,
                seed: Some(saved.seed),
            });
            let cat = &mut self.cats[m];
            cat.name.clone_from(&saved.name);
            cat.scale = saved.scale.clamp(0.4, 1.5);
            cat.girth = saved.girth.clamp(0.0, 0.03);
            cat.age = saved.age.clamp(0.0, 30.0);
            cat.traits = saved.traits.clone();
            cat.scars = saved.scars.iter().copied().take(Scar::MOST).collect();
            cat.care = saved.care.sane();
            if saved.bond > 0.0 {
                let friend = cat.id;
                cat.grow_bond(player_cat, saved.bond);
                self.cats[i].grow_bond(friend, saved.bond);
            }
            let near = Point {
                x: x + self.rng.range(-1.5, 1.5),
                z: z + self.rng.range(-1.5, 1.5),
            };
            self.place(m, near.x, y, near.z);
        }
        if let Some(story) = &save.story {
            self.resume_story(player, story);
            self.restore_partner(save, player);
        }
    }

    /// The other half of the duo as it was, once the story has brought it back.
    fn restore_partner(&mut self, save: &Save, player: u32) {
        let Some(p) = self.players.iter().position(|p| p.id == player) else {
            return;
        };
        let Some(other) = self.players[p].duo.as_ref().map(|d| d.other) else {
            return;
        };
        if let (Some(saved), Some(cat)) = (&save.partner, self.cat_mut(other)) {
            cat.scars = saved.scars.iter().copied().take(Scar::MOST).collect();
            cat.care = saved.care.sane();
            cat.traits = saved.traits.clone();
        }
        if save.as_partner {
            self.swap(p);
        }
    }
}
