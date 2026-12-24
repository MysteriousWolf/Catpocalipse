//! Story objectives. Progress lives with the player, so the story can be played offline.

use serde::{Deserialize, Serialize};

/// What a player has done so far, as counts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stats {
    pub eaten: u32,
    /// Strays won over.
    pub friends: u32,
    /// Scent posts marked.
    pub posts: u32,
    /// 1 once the player has stood on a roof.
    pub roof: u32,
    /// Prey caught.
    pub caught: u32,
    pub takeovers: u32,
    pub defended: u32,
    /// Names of beaten clan leaders.
    pub leaders: Vec<String>,
    pub broken: u32,
}

/// What a mission counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goal {
    Eaten,
    Friends,
    Turf,
    Roof,
    Caught,
    ClanSize,
    Takeovers,
    Defended,
    Leader(&'static str),
}

#[derive(Clone, Copy, Debug)]
pub struct Mission {
    pub id: &'static str,
    pub title: &'static str,
    /// Words between two asterisks stand out.
    pub text: &'static str,
    pub goal: Goal,
    pub target: u32,
    /// Respect earned.
    pub reward: u32,
}

/// How far a player is, for the counts that do not live in [`Stats`].
#[derive(Clone, Copy, Debug)]
pub struct Progress<'a> {
    pub stats: &'a Stats,
    /// Cats in the clan, the player included.
    pub clan: u32,
    /// Blocks held.
    pub turf: u32,
}

impl Mission {
    pub fn value(&self, p: &Progress) -> u32 {
        match self.goal {
            Goal::Eaten => p.stats.eaten,
            Goal::Friends => p.stats.friends,
            Goal::Turf => p.turf,
            Goal::Roof => p.stats.roof,
            Goal::Caught => p.stats.caught,
            Goal::ClanSize => p.clan,
            Goal::Takeovers => p.stats.takeovers,
            Goal::Defended => p.stats.defended,
            Goal::Leader(name) => p.stats.leaders.iter().any(|l| l == name).into(),
        }
    }
    pub fn is_done(&self, p: &Progress) -> bool {
        self.value(p) >= self.target
    }
}

const fn mission(
    id: &'static str,
    title: &'static str,
    text: &'static str,
    goal: Goal,
    target: u32,
    reward: u32,
) -> Mission {
    Mission {
        id,
        title,
        text,
        goal,
        target,
        reward,
    }
}

pub const MISSIONS: [Mission; 12] = [
    mission(
        "scraps",
        "Scraps",
        "You have not eaten since yesterday. Knock over *a bin* or catch something, then eat.",
        Goal::Eaten,
        1,
        10,
    ),
    mission(
        "blink",
        "Slow blink",
        "Find *a stray*. Creep up, slow blink, bring food if they are nervous. Win one over.",
        Goal::Friends,
        1,
        20,
    ),
    mission(
        "corner",
        "A corner of your own",
        "Mark all three *scent posts* in *an unclaimed block* to make it yours.",
        Goal::Turf,
        1,
        25,
    ),
    mission(
        "roof",
        "High ground",
        "Get up onto *a roof*. Try drainpipes, ivy, or a shed and a good leap.",
        Goal::Roof,
        1,
        15,
    ),
    mission(
        "hunt",
        "Night hunting",
        "Catch three *mice* or *pigeons*. Crouch, wait, pounce.",
        Goal::Caught,
        3,
        20,
    ),
    mission(
        "numbers",
        "Strength in numbers",
        "Grow the clan to *four cats*, counting you.",
        Goal::ClanSize,
        4,
        30,
    ),
    mission(
        "war",
        "First blood",
        "Mark *a rival post* to start a turf war, then rout the defenders.",
        Goal::Takeovers,
        1,
        50,
    ),
    mission(
        "hold",
        "Hold the line",
        "They will want it back. Win a defence of *your own turf*.",
        Goal::Defended,
        1,
        50,
    ),
    mission(
        "rusty",
        "Rusty",
        "Break the Dockyard Toms: beat *Rusty* in *his yard*.",
        Goal::Leader("Rusty"),
        1,
        90,
    ),
    mission(
        "duchess",
        "The Duchess",
        "Beat *Duchess* at *Belvedere Court*.",
        Goal::Leader("Duchess"),
        1,
        90,
    ),
    mission(
        "soot",
        "Lights out",
        "Beat *Soot* in *Mallow Park*.",
        Goal::Leader("Soot"),
        1,
        90,
    ),
    mission(
        "all",
        "Catpocalypse",
        "Every *block*. Every *post*. Yours.",
        Goal::Turf,
        16,
        500,
    ),
];
