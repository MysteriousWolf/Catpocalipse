//! Scent marks: the notes animals leave each other. Smell, turf and any "scent view" read this one record.

use crate::math::dist2;
use serde::{Deserialize, Serialize};

/// What a mark says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Message {
    /// "Ours." Left on scent posts; decides who owns a block.
    Territory,
    /// Cheeks rubbed on a friend.
    Friendship,
    /// Someone was knocked out here.
    Defeat,
    /// Somebody walked by.
    Passing,
}

impl Message {
    /// Seconds until a mark is half as strong.
    pub fn half_life(self) -> f64 {
        match self {
            Self::Territory => 1800.0,
            Self::Friendship => 300.0,
            Self::Defeat => 300.0,
            Self::Passing => 60.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mood {
    Calm,
    Happy,
    Angry,
    Afraid,
}

/// One of the three scent posts of a block.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PostId {
    pub block: usize,
    pub post: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scent {
    /// Who, by id and by name, for the author may be gone by the time it is read.
    pub author: u32,
    pub name: String,
    pub clan: Option<u32>,
    pub message: Message,
    pub mood: Mood,
    /// World tick at which it was left.
    pub tick: u64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// Set for a mark on a scent post.
    pub post: Option<PostId>,
}

impl Scent {
    /// Seconds since it was left.
    pub fn age(&self, now: u64) -> f64 {
        now.saturating_sub(self.tick) as f64 * crate::movement::TICK
    }
    /// 1 when fresh, halving every half-life.
    pub fn strength(&self, now: u64) -> f64 {
        libm::exp2(-self.age(now) / self.message.half_life())
    }
}

/// Every mark in the town that can still be smelled.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Scents {
    marks: Vec<Scent>,
}

/// Oldest passing marks go first beyond this many.
const MOST: usize = 600;
const TOO_FAINT: f64 = 0.05;

impl Scents {
    /// All marks, oldest first.
    pub fn all(&self) -> &[Scent] {
        &self.marks
    }
    /// Marks around a point that can still be read, newest first: the feed.
    pub fn feed(&self, x: f64, z: f64, r: f64) -> impl Iterator<Item = &Scent> {
        self.marks
            .iter()
            .rev()
            .filter(move |s| dist2(s.x, s.z, x, z) < r * r)
    }
    pub(crate) fn nearest(
        &self,
        x: f64,
        z: f64,
        r: f64,
        now: u64,
        wanted: impl Fn(&Scent) -> bool,
    ) -> Option<&Scent> {
        self.feed(x, z, r)
            .filter(|s| wanted(s) && s.strength(now) > 0.1)
            .min_by(|a, b| dist2(a.x, a.z, x, z).total_cmp(&dist2(b.x, b.z, x, z)))
    }
    /// The mark on a scent post.
    pub fn on_post(&self, at: PostId) -> Option<&Scent> {
        self.marks.iter().find(|s| s.post == Some(at))
    }

    /// Leaves a mark. On a post it covers the one before.
    pub(crate) fn leave(&mut self, scent: Scent) {
        if scent.post.is_some() {
            self.marks.retain(|s| s.post != scent.post);
        } else if self.marks.len() >= MOST
            && let Some(oldest) = self.marks.iter().position(|s| s.post.is_none())
        {
            self.marks.remove(oldest);
        }
        self.marks.push(scent);
    }
    pub(crate) fn wipe_block(&mut self, block: usize) {
        self.marks
            .retain(|s| s.post.is_none_or(|p| p.block != block));
    }
    pub(crate) fn wipe_clan(&mut self, clan: u32) {
        self.marks.retain(|s| s.clan != Some(clan));
    }
    /// Drops what can no longer be smelled. Marks on posts grow faint but count until covered.
    pub(crate) fn fade(&mut self, now: u64) {
        self.marks
            .retain(|s| s.post.is_some() || s.strength(now) > TOO_FAINT);
    }
}
