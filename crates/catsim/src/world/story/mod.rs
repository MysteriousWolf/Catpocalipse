//! The main story: who is on stage, what they say, and what the player has to do.
//!
//! The story lives in the ordinary world and uses its rules: guards see and hear like any cat, and a fight is
//! a fight. All it adds is a cast, their lines, and a chain of [`Beat`]s. It is only played alone, never on a
//! server. Saves keep the mission; loading starts it from its beginning.

mod act_one;

use super::duo::{Duo, START};
use super::spawn::Newcomer;
use super::{Clan, GameEvent, Score, World};
use crate::ability::{Ability, AbilityKind};
use crate::cat::{Act, Cat, Gesture, Personality, Posture, Role, Scar};
use crate::math::{Point, atan2, dist, ease, heading, wrap_angle};
use crate::movement::{Mode, TICK};
use crate::view::StoryView;
use serde::{Deserialize, Serialize};

pub use act_one::Beat;

/// Everyone with lines or orders.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    Jinx,
    Thorn,
    Brick,
    /// Nobody in particular. Nobody gets his name right.
    GreyCat,
    Dribble,
    Knuckles,
    OtherKnuckles,
    Nan,
    Wobble,
    Mabel,
    Pip,
    Speck,
    Boo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mission {
    Lunch,
    WhoseBin,
    TheOrder,
    BrickByBrick,
    /// Everything there is so far has been played.
    Free,
}

/// How a mission was played. The game remembers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub mission: Mission,
    /// Noticed, or never tried not to be.
    pub loud: bool,
    /// Somebody was knocked out.
    pub rough: bool,
}

/// Something said, and what the body says along with it.
struct Line {
    who: Part,
    /// What the subtitle calls the speaker. `None` for its name.
    name: Option<&'static str>,
    text: &'static str,
    sign: Option<Gesture>,
}

/// Respect for a finished chapter.
const REWARD: u32 = 25;

const fn line(who: Part, text: &'static str) -> Line {
    Line {
        who,
        name: None,
        text,
        sign: None,
    }
}
impl Line {
    const fn by(self, name: &'static str) -> Self {
        Self {
            name: Some(name),
            ..self
        }
    }
    const fn with(self, sign: Gesture) -> Self {
        Self {
            sign: Some(sign),
            ..self
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Story {
    pub player: u32,
    pub beat: Beat,
    /// Seconds in this beat.
    time: f64,
    /// Lines of this beat already spoken, and seconds until the next.
    said: usize,
    next_in: f64,
    cast: Vec<(Part, u32)>,
    /// Those on their way out, and for how long.
    leaving: Vec<(u32, f64)>,
    /// Where to go, for the player.
    goal: Option<Point>,
    /// Something to use at the goal, and whether it has been.
    use_text: Option<&'static str>,
    used: bool,
    /// Where the player wakes up after a knockout.
    refuge: Point,
    /// Seconds of whatever the beat counts.
    count: f64,
    /// Seconds a fight stands still.
    pause: f64,
    /// The player has read this line.
    skip: bool,
    loud: bool,
    rough: bool,
    pub record: Vec<Record>,
}

/// The clan id of Brick's gang.
pub(super) const GANG: u32 = 90;

struct Looks {
    name: &'static str,
    /// Coat, see the coat generator of the renderer. Picked by eye.
    seed: u32,
    scale: f64,
    girth: f64,
    age: f64,
}

impl Part {
    fn looks(self) -> Looks {
        let (name, seed, scale, girth, age) = match self {
            Self::Jinx => ("Jinx", 29, 1.0, 0.0, 2.5),
            Self::Thorn => ("Thorn", 125, 1.02, 0.0, 2.8),
            Self::Brick => ("Brick", 33, 1.2, 0.011, 8.0),
            Self::GreyCat => ("some grey cat", 13, 0.88, 0.0, 6.0),
            Self::Dribble => ("Dribble", 8, 1.0, 0.004, 4.0),
            Self::Knuckles => ("Knuckles", 758, 1.1, 0.006, 4.0),
            Self::OtherKnuckles => ("Other Knuckles", 758, 1.1, 0.006, 4.0),
            Self::Nan => ("Nan", 4, 0.95, 0.003, 14.0),
            Self::Wobble => ("Wobble", 140, 1.04, 0.012, 5.0),
            Self::Mabel => ("Mabel", 36, 0.97, 0.0, 4.0),
            Self::Pip => ("Pip", 9, 1.0, 0.0, 0.18),
            Self::Speck => ("Speck", 24, 1.0, 0.0, 0.17),
            Self::Boo => ("Boo", 12, 1.0, 0.0, 0.19),
        };
        Looks {
            name,
            seed,
            scale,
            girth,
            age,
        }
    }
    fn is_gang(self) -> bool {
        use Part::*;
        matches!(
            self,
            Thorn | Brick | GreyCat | Dribble | Knuckles | OtherKnuckles
        )
    }
}

impl Story {
    fn new(player: u32, record: Vec<Record>) -> Self {
        Self {
            player,
            beat: Beat::Over,
            time: 0.0,
            said: 0,
            next_in: 0.0,
            cast: Vec::new(),
            leaving: Vec::new(),
            goal: None,
            use_text: None,
            used: false,
            refuge: Point::default(),
            count: 0.0,
            pause: 0.0,
            skip: false,
            loud: false,
            rough: false,
            record,
        }
    }
    pub fn mission(&self) -> Mission {
        self.beat.mission()
    }
    pub fn cast(&self, part: Part) -> Option<u32> {
        self.cast.iter().find(|c| c.0 == part).map(|c| c.1)
    }
    pub(super) fn has(&self, cat: u32) -> bool {
        self.cast.iter().any(|c| c.1 == cat)
    }
    fn is_leaving(&self, cat: u32) -> bool {
        self.leaving.iter().any(|l| l.0 == cat)
    }
}

/// What a save keeps of the story.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedStory {
    pub mission: Mission,
    pub record: Vec<Record>,
    /// What the other half of the duo thinks, once there is one.
    #[serde(default)]
    pub regard: Option<f64>,
}

impl World {
    // ------------------------------------------------------------ for everybody else

    /// Adds a player as Jinx and starts the story. Only for worlds of one.
    pub fn add_story_player(&mut self) -> u32 {
        let jinx = Part::Jinx.looks();
        let player = self.add_player(jinx.name, "Late Lunch", 0xf2_a03d, jinx.seed);
        self.start_story(player, Mission::Lunch);
        player
    }

    /// Starts the story at the beginning of a mission. Also a way to try one out.
    pub fn start_story(&mut self, player: u32, mission: Mission) {
        self.resume_story(
            player,
            &SavedStory {
                mission,
                record: Vec::new(),
                regard: None,
            },
        );
    }
    pub(super) fn resume_story(&mut self, player: u32, saved: &SavedStory) {
        self.end_story();
        let Some(own) = self.player(player).map(|p| p.own) else {
            return;
        };
        let mut story = Story::new(player, saved.record.clone());
        story.cast.push((Part::Jinx, own));
        self.dress(own, Part::Jinx);
        if saved.mission == Mission::Free {
            self.settle_neighbours(&mut story, saved.regard.unwrap_or(START));
        } else {
            self.enter(&mut story, saved.mission.first_beat());
        }
        self.story = Some(story);
    }
    /// Sends the cast home, for good.
    pub(super) fn end_story(&mut self) {
        let Some(story) = self.story.take() else {
            return;
        };
        let cast = story.cast.iter().map(|c| c.1);
        let gone: Vec<u32> = cast.filter(|&id| self.player_of(id).is_none()).collect();
        self.cats.retain(|c| !gone.contains(&c.id));
        self.clans.retain(|c| c.id != GANG);
    }

    /// The story has the say over what to do, rather than the list of goals.
    pub fn story_is_on(&self) -> bool {
        self.story
            .as_ref()
            .is_some_and(|s| s.mission() != Mission::Free)
    }

    pub(crate) fn story_view(&self, player: u32) -> Option<StoryView> {
        let story = self.story.as_ref().filter(|s| s.player == player)?;
        let task = story.beat.task()?;
        let goal = story.goal.map(|g| {
            let y = self.town.collision.terrain.floor(g.x, g.z);
            [g.x, y, g.z]
        });
        Some(StoryView {
            title: story.mission().title().into(),
            task: task.into(),
            goal,
        })
    }

    pub(super) fn saved_story(&self, player: u32) -> Option<SavedStory> {
        let story = self.story.as_ref().filter(|s| s.player == player)?;
        let duo = self.player(player)?.duo.as_ref();
        Some(SavedStory {
            mission: story.mission(),
            record: story.record.clone(),
            regard: duo.map(|d| d.regard),
        })
    }

    /// In a scene the button only leads to the next line. False when there is no scene.
    pub(super) fn offer_next_line(&mut self, p: usize, tapped: bool) -> bool {
        let Some(story) = &mut self.story else {
            return false;
        };
        let talks = story.beat.is_talk() && story.time > 0.6;
        if story.player != self.players[p].id || !talks {
            return false;
        }
        story.skip |= tapped;
        self.prompt(p, "Next");
        true
    }

    /// Something to do at the goal of the story.
    pub(super) fn offer_story(&mut self, p: usize, i: usize, tapped: bool) -> bool {
        let Some(story) = self.story.as_mut().filter(|s| !s.used) else {
            return false;
        };
        let (Some(text), Some(at)) = (story.use_text, story.goal) else {
            return false;
        };
        if self.cats[i].distance_to(at.x, at.z) > 1.3 {
            return false;
        }
        story.used |= tapped;
        self.prompt(p, text);
        true
    }

    pub(super) fn story_saw_knockout(&mut self, i: usize, by: Option<usize>) {
        let by_player = by.is_some_and(|b| self.player_of(self.cats[b].id).is_some());
        if self.cats[i].clan == Some(GANG)
            && by_player
            && let Some(story) = &mut self.story
        {
            story.rough = true;
            story.loud = true;
        }
    }

    /// Brick's cats do not lie there for ever: they get up and have had enough. False when it is not one.
    pub(crate) fn slinks_off(&mut self, i: usize) -> bool {
        if self.cats[i].clan != Some(GANG) {
            return false;
        }
        let Some(mut story) = self.story.take() else {
            return false;
        };
        let cat = &mut self.cats[i];
        cat.health = 45.0;
        cat.motion.mode = Mode::Ground;
        let id = cat.id;
        self.send_away(&mut story, id);
        self.story = Some(story);
        true
    }

    /// A knocked-out player wakes up where the story wants them. False when it has no opinion.
    pub(super) fn story_wakes(&mut self, i: usize) -> bool {
        if !self.story_is_on() {
            return false;
        }
        let Some(mut story) = self.story.take() else {
            return false;
        };
        let cat = &mut self.cats[i];
        cat.health = 60.0;
        cat.wounds = [0.0; 4];
        cat.motion.mode = Mode::Ground;
        cat.feelings = Default::default();
        cat.action = None;
        if story.beat == Beat::BinDown {
            // Beaten as planned. Up again in the same spot.
            cat.wounds[1] = 0.3;
        } else {
            self.place(i, story.refuge.x, 0.3, story.refuge.z);
            self.events.push(GameEvent::Card {
                to: story.player,
                word: "Flattened".into(),
                line: "You wake up under a bush with a headache. Nobody saw. Much.".into(),
                score: None,
            });
            if let Some(p) = self.players.iter_mut().find(|p| p.id == story.player) {
                p.deaths += 1;
            }
            let beat = story.beat;
            self.enter(&mut story, beat);
            // They have heard it all before.
            story.said = beat.lines().len();
        }
        self.story = Some(story);
        true
    }

    // ------------------------------------------------------------ the stage

    pub(super) fn step_story(&mut self) {
        let Some(mut story) = self.story.take() else {
            return;
        };
        if let Some(p) = self.players.iter().position(|p| p.id == story.player) {
            story.time += TICK;
            self.keep_leaving(&mut story);
            let talking = self.speak(&mut story, p);
            if let Some(i) = self.index_of(self.players[p].cat) {
                // Nobody bites a cat in the middle of a sentence, and dogs find better things to do.
                self.cats[i].truce = story.beat.is_talk() || self.cats[i].clan == Some(GANG);
            }
            if let Some(next) = self.play(&mut story, p, talking) {
                self.enter(&mut story, next);
            }
        }
        self.story = Some(story);
    }

    /// Moves on to a beat, and to a new mission if it is the first of one.
    fn enter(&mut self, story: &mut Story, beat: Beat) {
        let (before, after) = (story.beat.mission(), beat.mission());
        if before != after && before != Mission::Free {
            self.finish(story, before);
        }
        story.beat = beat;
        story.time = 0.0;
        story.said = 0;
        story.next_in = 0.6;
        story.goal = None;
        story.use_text = None;
        story.used = false;
        story.count = 0.0;
        story.pause = 0.0;
        if before != after && after != Mission::Free {
            story.loud = false;
            story.rough = false;
            self.events.push(GameEvent::Title {
                to: story.player,
                text: after.title().into(),
            });
        }
        if let Some(p) = self.players.iter().position(|p| p.id == story.player) {
            self.begin(story, p);
        }
    }

    fn finish(&mut self, story: &mut Story, mission: Mission) {
        let (loud, rough) = (story.loud, story.rough);
        story.record.retain(|r| r.mission != mission);
        story.record.push(Record {
            mission,
            loud,
            rough,
        });
        if let Some(p) = self.players.iter_mut().find(|p| p.id == story.player) {
            p.respect += REWARD;
        }
        let how = match (loud, rough) {
            (false, false) => "Nobody noticed. Nobody got hurt. Nobody will believe you.",
            (false, true) => "Quiet, but somebody will wake up sore.",
            (true, false) => "Everybody heard. Nobody bled.",
            (true, true) => "Loud and rough. People will talk.",
        };
        self.events.push(GameEvent::Card {
            to: story.player,
            word: mission.triumph().into(),
            line: how.into(),
            score: Some(Score {
                loud,
                rough,
                respect: REWARD,
            }),
        });
    }

    /// Says the next line when it is time. True while there is more to say.
    fn speak(&mut self, story: &mut Story, p: usize) -> bool {
        story.next_in -= TICK;
        if std::mem::take(&mut story.skip) {
            story.next_in = 0.0;
        }
        let Some(line) = story.beat.lines().get(story.said) else {
            return story.next_in > 0.0;
        };
        if story.next_in > 0.0 {
            return true;
        }
        let Some(i) = story.cast(line.who).and_then(|id| self.index_of(id)) else {
            story.said += 1;
            return true;
        };
        let me = self.index_of(self.players[p].cat);
        // Wait a while for whoever is still on the way.
        let far = me.is_some_and(|m| self.cats[m].distance(&self.cats[i]) > 12.0);
        if far && story.time < 14.0 {
            return true;
        }
        story.said += 1;
        self.cats[i].gesture = line.sign.map(|g| (g, 2.6));
        if let Some(m) = me.filter(|&m| m != i) {
            self.cats[i].look = Some(self.cats[m].id);
        }
        story.next_in = self.say(p, i, line.name, line.text) + 0.15;
        true
    }

    /// Puts a cat of the cast on stage, new or known.
    fn bring(&mut self, story: &mut Story, part: Part, at: Point) -> usize {
        let at = self.clear_spot(at);
        let known = story.cast(part).filter(|&id| self.index_of(id).is_some());
        let id = known.unwrap_or_else(|| self.hire(story, part, at));
        story.leaving.retain(|l| l.0 != id);
        let i = self.index_of(id).expect("just brought");
        let cat = &mut self.cats[i];
        cat.truce = true;
        cat.health = 100.0;
        cat.morale = 1.0;
        cat.wounds = [0.0; 4];
        cat.feelings = Default::default();
        cat.action = None;
        cat.look = None;
        cat.gesture = None;
        cat.mind.drives = Default::default();
        cat.mind.drives.post = Some(at);
        self.place(i, at.x, 0.3, at.z);
        i
    }
    fn hire(&mut self, story: &mut Story, part: Part, at: Point) -> u32 {
        let gang = part.is_gang();
        if gang && self.clan(GANG).is_none() {
            self.clans.push(Clan {
                id: GANG,
                name: "Brick’s gang".into(),
                color: 0x9a_4a32,
                leader: None,
                rival: true,
                attack_in: 1e9,
            });
        }
        let start = self.plan.start_block;
        let i = self.spawn_cat(Newcomer {
            clan: gang.then_some(GANG),
            role: match part {
                Part::Brick => Role::Leader,
                _ if gang => Role::Member,
                _ => Role::Stray,
            },
            home: self.town.grid.block_at(at.x, at.z).unwrap_or(start),
            seed: Some(part.looks().seed),
        });
        let id = self.cats[i].id;
        story.cast.retain(|c| c.0 != part);
        story.cast.push((part, id));
        self.dress(id, part);
        if matches!(part, Part::Nan | Part::Wobble)
            && let Some(cat) = self.cat_mut(id)
        {
            // Old friends.
            cat.set_trust(story.player, 85.0);
        }
        id
    }

    /// Looks and nature of a part.
    fn dress(&mut self, id: u32, part: Part) {
        let Some(i) = self.index_of(id) else { return };
        let looks = part.looks();
        let cat = &mut self.cats[i];
        cat.name = looks.name.into();
        cat.seed = looks.seed;
        cat.scale = looks.scale;
        cat.girth = looks.girth;
        cat.age = looks.age;
        cat.care = Default::default();
        cat.scars.clear();
        cat.traits.personality = Personality {
            skittish: 0.05,
            friendly: 0.8,
            spontaneous: 0.2,
            ..Personality::default()
        };
        cat.traits.hates_rain = 0.3;
        cat.traits.boldness = 0.7;
        cat.traits.strength = 1.0;
        cat.floor = 30.0;
        match part {
            Part::Jinx => {
                cat.floor = 0.0;
                cat.traits.strength = 1.1;
                cat.traits.boldness = 0.45;
                cat.traits.energy = 0.8;
                cat.ability = Some(Ability::new(AbilityKind::SlowTime));
            }
            Part::Thorn => {
                cat.traits.strength = 1.4;
                cat.traits.boldness = 0.95;
                cat.traits.energy = 0.5;
                cat.traits.hates_rain = 0.75;
                cat.ability = Some(Ability::new(AbilityKind::Unshakable));
            }
            Part::Brick => {
                cat.traits.strength = 1.45;
                cat.traits.boldness = 0.6;
                cat.scars.push(Scar {
                    x: 0.03,
                    y: 0.262,
                    z: 0.215,
                    w: 0.008,
                });
            }
            Part::Knuckles | Part::OtherKnuckles | Part::Dribble => {
                cat.floor = 0.0;
                cat.traits.boldness = 0.55;
                cat.traits.strength = 0.8;
            }
            Part::Pip | Part::Speck | Part::Boo => {
                cat.floor = 100.0;
                cat.traits.energy = 1.0;
            }
            _ => {}
        }
    }

    /// Lets one go, off stage. It is taken away once nobody can see it.
    fn dismiss(&mut self, story: &mut Story, part: Part) {
        if let Some(id) = story.cast(part) {
            self.send_away(story, id);
        }
    }
    fn send_away(&mut self, story: &mut Story, id: u32) {
        let Some(i) = self.index_of(id).filter(|_| !story.is_leaving(id)) else {
            return;
        };
        let cat = &mut self.cats[i];
        cat.truce = true;
        cat.mind.drives = Default::default();
        cat.look = None;
        let here = cat.motion_point();
        let from = self.players.first().and_then(|p| self.cat(p.cat));
        let from = from.map_or(here, Cat::motion_point);
        let (dx, dz) = heading(atan2(here.x - from.x, here.z - from.z));
        let goal = self.clear_spot(Point {
            x: here.x + dx * 45.0,
            z: here.z + dz * 45.0,
        });
        self.send_to(i, goal, 40.0);
        story.leaving.push((id, 0.0));
    }
    fn keep_leaving(&mut self, story: &mut Story) {
        let mut gone = Vec::new();
        for (id, time) in &mut story.leaving {
            *time += TICK;
            let near = self
                .cat(*id)
                .is_some_and(|c| self.player_within(c.motion.x, c.motion.z, 26.0));
            if !near || *time > 45.0 {
                gone.push(*id);
            }
        }
        if !gone.is_empty() {
            story.leaving.retain(|l| !gone.contains(&l.0));
            story.cast.retain(|c| !gone.contains(&c.1));
            self.cats.retain(|c| !gone.contains(&c.id));
        }
    }

    /// The nearest spot to a point where a cat can stand, off the road.
    fn clear_spot(&self, near: Point) -> Point {
        let (x, z) = self.town.grid.clamp(near.x, near.z, 2.0);
        let mut best = (f64::INFINITY, Point { x, z });
        for i in -8i32..=8 {
            for j in -8i32..=8 {
                let (dx, dz) = (f64::from(i) * 0.9, f64::from(j) * 0.9);
                let (px, pz) = self.town.grid.clamp(x + dx, z + dz, 1.0);
                let d = dx * dx + dz * dz;
                let collision = &self.town.collision;
                if d < best.0
                    && self.town.nav.cost_at(px, pz) == 1
                    && collision.overlap(px, pz, (0.02, 1.2), 0.3).is_none()
                {
                    best = (d, Point { x: px, z: pz });
                }
            }
        }
        best.1
    }
    /// A clear spot in a block, some way from its middle.
    fn spot_in(&self, block: usize, dx: f64, dz: f64) -> Point {
        let b = &self.town.blocks[block];
        self.clear_spot(Point {
            x: b.x + dx,
            z: b.z + dz,
        })
    }

    /// How many of these are still on their paws and willing.
    fn standing(&self, story: &Story, parts: &[Part]) -> usize {
        let cats = parts
            .iter()
            .filter_map(|&p| self.cat(story.cast(p)?))
            .filter(|c| !c.is_down() && c.mind.drives.alarm.is_none() && !story.is_leaving(c.id));
        cats.count()
    }

    /// Turns a guard's head from side to side.
    fn watch_out(&mut self, i: usize, middle: f64, time: f64) {
        let cat = &mut self.cats[i];
        let busy = cat.mind.drives.foe.is_some() || cat.look.is_some();
        if !cat.motion.on_ground() || cat.motion.speed > 0.1 || busy {
            return;
        }
        cat.posture = Posture::Sit;
        cat.mind.rest = 5.0;
        if cat.acting(Act::Groom) {
            cat.action = None;
        }
        let side = if time % 13.0 < 6.5 { -1.15 } else { 1.15 };
        let turn = wrap_angle(middle + side - cat.motion.yaw);
        cat.motion.yaw = wrap_angle(cat.motion.yaw + turn * ease(1.6, TICK));
    }

    /// Whether any of them has noticed the player and minds.
    fn is_seen_by(&self, story: &Story, p: usize, parts: &[Part]) -> bool {
        let me = self.players[p].cat;
        let guards = parts.iter().filter_map(|&g| self.cat(story.cast(g)?));
        guards.filter(|c| !c.is_down() && !c.truce).any(|c| {
            c.mind.drives.foe == Some(me) || (c.look == Some(me) && c.feelings.anger > 0.6)
        })
    }

    fn near_goal(&self, story: &Story, p: usize, r: f64) -> bool {
        let Some((g, c)) = story.goal.zip(self.cat(self.players[p].cat)) else {
            return false;
        };
        dist(g.x, g.z, c.motion.x, c.motion.z) < r
    }

    /// Ends the truce of one of the cast and points it at somebody.
    fn unleash(&mut self, story: &Story, part: Part, foe: u32) {
        if let Some(i) = story.cast(part).and_then(|id| self.index_of(id)) {
            let cat = &mut self.cats[i];
            cat.truce = false;
            cat.mind.drives.post = None;
            cat.mind.turn_on(foe);
        }
    }

    /// Makes the player's cat and another one a pair.
    fn form_duo(&mut self, p: usize, other: u32, regard: f64) {
        let clan = self.players[p].clan;
        if let Some(cat) = self.cat_mut(other) {
            cat.clan = Some(clan);
            cat.role = Role::Member;
            cat.truce = false;
            cat.floor = 0.0;
            cat.mind.drives = Default::default();
        }
        self.players[p].duo = Some(Duo::new(other, regard));
    }

    /// The friends who stay around once the story leaves them alone.
    fn settle_neighbours(&mut self, story: &mut Story, regard: f64) {
        story.beat = Beat::Over;
        let (start, nursery) = (self.plan.start_block, act_one::NURSERY);
        for (part, block, x, z) in [
            (Part::Nan, start, 3.0, 2.0),
            (Part::Wobble, start, -2.0, 4.0),
            (Part::Mabel, nursery, 0.0, 2.0),
            (Part::Pip, nursery, 0.9, 2.9),
            (Part::Speck, nursery, -0.9, 2.7),
            (Part::Boo, nursery, 0.2, 1.1),
        ] {
            // Unless they have joined by now.
            let own = self.players.first().map(|p| p.clan);
            let known = |c: &Cat| c.clan.is_some() && c.clan == own && c.name == part.looks().name;
            if self.cats.iter().any(known) {
                continue;
            }
            let spot = self.spot_in(block, x, z);
            self.bring(story, part, spot);
        }
        self.free_neighbours(story);
        let Some(p) = self.players.iter().position(|p| p.id == story.player) else {
            return;
        };
        let Some(me) = self.cat(self.players[p].cat).map(Cat::motion_point) else {
            return;
        };
        let near = Point {
            x: me.x + 1.2,
            z: me.z + 0.6,
        };
        let i = self.bring(story, Part::Thorn, near);
        let id = self.cats[i].id;
        self.form_duo(p, id, regard);
        self.clans.retain(|c| c.id != GANG);
    }
}
