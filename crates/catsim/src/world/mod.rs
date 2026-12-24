//! The running game: everybody in the town and the rules between them.

mod care;
mod clans;
mod combat;
mod duo;
mod interact;
mod player;
mod prey;
mod save;
mod spawn;
mod story;
mod things;
mod traffic;

pub use clans::{Clan, Turf, War, is_player_clan};
pub use duo::{Duo, PartnerMood};
pub use player::{Order, Player, PlayerInput};
pub use prey::{Prey, PreyKind};
pub use save::{Holder, Save, SaveError, SavedCat};
pub use story::{Beat, Mission as StoryMission, Part, Record, Story};
pub use things::{Loot, Weather};
pub use traffic::{Axis, Car};

use crate::cat::{Cat, Pose};
use crate::math::{Rng, dist2};
use crate::mind::Percept;
use crate::movement::{MoveEvent, Steer, TICK, step};
use crate::scent::{Message, Mood, PostId, Scent, Scents};
use crate::town::{Town, TownPlan};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SoundKind {
    Jump,
    Land,
    Hiss,
    Meow,
    /// A dog. The value says how worked up it is, 0..1.
    Bark,
    /// A frightened dog.
    Whine,
    Scratch,
    /// An ability kicks in.
    Ability,
    Purr,
    Swipe,
    Grab,
    Honk,
    Eat,
    Squeak,
    Flap,
    Mark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    Info,
    Good,
    Bad,
}

/// How a chapter was played.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Score {
    pub loud: bool,
    pub rough: bool,
    /// Respect earned.
    pub respect: u32,
}

/// Things worth showing or hearing. They pile up in [`World::events`] until the host takes them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "k", rename_all = "lowercase")]
pub enum GameEvent {
    Sound {
        sound: SoundKind,
        id: u32,
        at: [f64; 3],
        v: f64,
    },
    /// `by` is `None` for traffic.
    Hit {
        id: u32,
        by: Option<u32>,
        at: [f64; 3],
        v: f64,
    },
    /// `tip` marks a bin that toppled rather than broke.
    Break {
        item: u32,
        dx: f64,
        dz: f64,
        v: f64,
        tip: bool,
    },
    Restore {
        item: u32,
    },
    Toast {
        to: u32,
        text: String,
        tone: Tone,
    },
    /// A cat says something in the story. `name` is what the subtitle calls it.
    Say {
        to: u32,
        id: u32,
        name: String,
        text: String,
        seconds: f64,
    },
    /// A chapter of the story begins.
    Title {
        to: u32,
        text: String,
    },
    /// A chapter ended, one way or the other. `word` is for big letters.
    Card {
        to: u32,
        word: String,
        line: String,
        /// `None` when it has to be tried again.
        score: Option<Score>,
    },
    /// The player reached mission `index`.
    Mission {
        to: u32,
        index: usize,
    },
    Turf {
        block: usize,
        owner: u32,
    },
}

impl GameEvent {
    /// The only player this is meant for, if there is one.
    pub fn addressee(&self) -> Option<u32> {
        match self {
            Self::Toast { to, .. }
            | Self::Mission { to, .. }
            | Self::Say { to, .. }
            | Self::Title { to, .. }
            | Self::Card { to, .. } => Some(*to),
            _ => None,
        }
    }
}

/// The whole game state. Serialising it yields everything that can influence the next step.
#[derive(Serialize)]
pub struct World {
    #[serde(skip)]
    pub town: Town,
    plan: TownPlan,
    pub(crate) rng: Rng,
    /// Sorted by id.
    pub cats: Vec<Cat>,
    pub clans: Vec<Clan>,
    /// One per block.
    pub turf: Vec<Turf>,
    pub wars: Vec<War>,
    pub prey: Vec<Prey>,
    pub loot: Vec<Loot>,
    pub traffic: Vec<Car>,
    pub players: Vec<Player>,
    /// The main story, when this world is played for it.
    pub story: Option<Story>,
    /// Other people may join, so nothing may bend time for everybody.
    pub shared: bool,
    pub scents: Scents,
    /// Names of clan leaders beaten for good.
    pub beaten: Vec<String>,
    pub weather: Weather,
    /// Hour of the day, 0..24.
    pub time: f64,
    pub day: u32,
    pub tick: u64,
    #[serde(skip)]
    pub events: Vec<GameEvent>,
    next_id: u32,
    /// Tick at which an emptied food spot has something again, by item.
    restock: BTreeMap<u32, u64>,
    broken: Vec<things::Broken>,
    prey_in: f64,
    director_in: f64,
    #[serde(skip)]
    moves: Vec<MoveEvent>,
    #[serde(skip)]
    pub(crate) scratch_percepts: Vec<Percept>,
}

/// Seconds per game hour: one day in about 25 minutes.
const HOUR: f64 = 62.0;

impl World {
    /// The first town with everyone in it.
    pub fn new(seed: u32) -> Self {
        Self::with_plan(TownPlan::first_town(), seed)
    }

    /// Any town. Panics if the plan is not sound, see [`TownPlan::layout`].
    pub fn with_plan(plan: TownPlan, seed: u32) -> Self {
        let town = Town::build(&plan, seed);
        let mut world = Self {
            rng: Rng::new(seed.wrapping_mul(31).wrapping_add(7)),
            cats: Vec::new(),
            clans: Vec::new(),
            turf: vec![Turf::default(); town.blocks.len()],
            wars: Vec::new(),
            prey: Vec::new(),
            loot: Vec::new(),
            traffic: Vec::new(),
            players: Vec::new(),
            story: None,
            shared: false,
            scents: Scents::default(),
            beaten: Vec::new(),
            weather: Weather::default(),
            time: 17.2,
            day: 0,
            tick: 0,
            events: Vec::new(),
            next_id: 1,
            restock: BTreeMap::new(),
            broken: Vec::new(),
            prey_in: 0.0,
            director_in: 0.0,
            moves: Vec::new(),
            scratch_percepts: Vec::new(),
            town,
            plan,
        };
        world.populate();
        world
    }

    pub fn seed(&self) -> u32 {
        self.town.seed
    }
    pub(crate) fn new_id(&mut self) -> u32 {
        self.next_id += 1;
        self.next_id - 1
    }

    // ------------------------------------------------------------ looking things up

    /// Position of a cat in [`cats`](Self::cats). Valid until cats come or go.
    pub fn index_of(&self, cat: u32) -> Option<usize> {
        self.cats.binary_search_by_key(&cat, |c| c.id).ok()
    }
    pub fn cat(&self, id: u32) -> Option<&Cat> {
        self.index_of(id).map(|i| &self.cats[i])
    }
    pub fn cat_mut(&mut self, id: u32) -> Option<&mut Cat> {
        self.index_of(id).map(|i| &mut self.cats[i])
    }
    pub fn player(&self, id: u32) -> Option<&Player> {
        self.players.iter().find(|p| p.id == id)
    }
    pub fn player_mut(&mut self, id: u32) -> Option<&mut Player> {
        self.players.iter_mut().find(|p| p.id == id)
    }
    /// Position in [`players`](Self::players) of whoever controls a cat.
    pub(crate) fn player_of(&self, cat: u32) -> Option<usize> {
        self.players.iter().position(|p| p.cat == cat)
    }
    /// True when some player's cat is within `r` of a point.
    pub(crate) fn player_within(&self, x: f64, z: f64, r: f64) -> bool {
        self.players
            .iter()
            .filter_map(|p| self.cat(p.cat))
            .any(|c| dist2(c.motion.x, c.motion.z, x, z) < r * r)
    }
    pub fn is_night(&self) -> bool {
        self.time > 20.0 || self.time < 6.0
    }
    /// Hours since the world began.
    pub fn hours(&self) -> f64 {
        f64::from(self.day) * 24.0 + self.time
    }

    /// The nearest cat this one would fight, whether it knows of it or not. Height counts double.
    pub(crate) fn nearest_foe(&self, i: usize, r: f64) -> Option<usize> {
        self.nearest_foe_among(i, r, |_| true)
    }
    pub(crate) fn nearest_noticed_foe(&self, i: usize, r: f64) -> Option<usize> {
        let noticed = &self.cats[i].mind.percepts;
        self.nearest_foe_among(i, r, |o| {
            !o.is_dog() && noticed.iter().any(|p| p.subject == o.id)
        })
    }
    fn nearest_foe_among(&self, i: usize, r: f64, known: impl Fn(&Cat) -> bool) -> Option<usize> {
        let me = &self.cats[i];
        let mut best = None;
        let mut nearest = r * r;
        for (k, o) in self.cats.iter().enumerate() {
            if !me.is_hostile_to(o) || o.is_down() || !known(o) {
                continue;
            }
            let up = me.motion.y - o.motion.y;
            let d = dist2(me.motion.x, me.motion.z, o.motion.x, o.motion.z) + up * up * 2.0;
            if d < nearest {
                nearest = d;
                best = Some(k);
            }
        }
        best
    }

    // ------------------------------------------------------------ telling the host

    pub(crate) fn sound(&mut self, sound: SoundKind, i: usize, v: f64) {
        let cat = &mut self.cats[i];
        if matches!(
            sound,
            SoundKind::Hiss | SoundKind::Meow | SoundKind::Bark | SoundKind::Whine
        ) {
            cat.voiced_at = Some(self.tick);
        }
        let at = [cat.motion.x, cat.motion.y, cat.motion.z];
        self.events.push(GameEvent::Sound {
            sound,
            id: cat.id,
            at,
            v,
        });
    }
    fn toast(&mut self, to: u32, text: impl Into<String>, tone: Tone) {
        self.events.push(GameEvent::Toast {
            to,
            text: text.into(),
            tone,
        });
    }
    /// Tells every player of a clan.
    fn tell_clan(&mut self, clan: u32, text: &str, tone: Tone) {
        for k in 0..self.players.len() {
            if self.players[k].clan == clan {
                self.toast(self.players[k].id, text, tone);
            }
        }
    }

    // ------------------------------------------------------------ the step

    /// Advances the world by one tick ([`TICK`] seconds).
    pub fn step(&mut self) {
        self.tick += 1;
        self.time += TICK / HOUR;
        if self.time >= 24.0 {
            self.time -= 24.0;
            self.day += 1;
        }
        self.weather.step(&mut self.rng);
        for cat in &mut self.cats {
            cat.last_pose = Pose::of(&cat.motion);
        }
        for p in 0..self.players.len() {
            self.step_player(p);
        }
        let mut i = 0;
        while i < self.cats.len() {
            let is_npc = self.cats[i].role != crate::cat::Role::Player;
            if is_npc && !self.step_npc(i) {
                self.cats.remove(i);
            } else {
                i += 1;
            }
        }
        self.keep_apart();
        for p in 0..self.players.len() {
            self.step_duo(p);
        }
        self.step_story();
        self.step_prey();
        self.step_traffic();
        self.director_in -= TICK;
        if self.director_in < 0.0 {
            self.director_in = 0.5;
            self.leave_trails();
            self.direct(0.5);
        }
        for loot in &mut self.loot {
            loot.left -= TICK;
        }
        self.loot.retain(|l| l.left > 0.0);
    }

    /// Moves a cat and deals with what it ran into, landed on or fell from.
    pub(crate) fn move_cat(&mut self, i: usize, steer: &Steer) {
        let mut moves = std::mem::take(&mut self.moves);
        moves.clear();
        let cat = &mut self.cats[i];
        let (body, fitness) = (&cat.kind().body, cat.fitness());
        step(
            &mut cat.motion,
            steer,
            &self.town.collision,
            body,
            fitness,
            &mut moves,
        );
        let (x, z) = self.town.grid.clamp(cat.motion.x, cat.motion.z, 0.0);
        cat.motion.x = x;
        cat.motion.z = z;
        for event in &moves {
            match *event {
                MoveEvent::Jump { speed } => {
                    self.sound(SoundKind::Jump, i, speed);
                    self.kick_over(i);
                }
                MoveEvent::Grab => self.sound(SoundKind::Grab, i, 1.0),
                MoveEvent::Bump { shape, speed } => self.bump(i, shape, speed),
                MoveEvent::Land { speed, roll, shape } => self.land(i, speed, roll, shape),
                MoveEvent::Mantle | MoveEvent::Slip => {}
            }
        }
        self.moves = moves;
    }

    /// Cats give each other room.
    fn keep_apart(&mut self) {
        for a in 0..self.cats.len() {
            for b in a + 1..self.cats.len() {
                let (ma, mb) = (&self.cats[a].motion, &self.cats[b].motion);
                let room =
                    (self.cats[a].kind().body.radius + self.cats[b].kind().body.radius) * 1.37;
                let (dx, dz) = (mb.x - ma.x, mb.z - ma.z);
                let d2 = dx * dx + dz * dz;
                let apart = !(1e-8..=room * room).contains(&d2) || (ma.y - mb.y).abs() > 0.25;
                if apart || !ma.on_ground() || !mb.on_ground() {
                    continue;
                }
                let d = d2.sqrt();
                let share = (room - d) / d * 0.25;
                for (k, sign) in [(a, -1.0), (b, 1.0)] {
                    let m = &mut self.cats[k].motion;
                    let (x, z) = (m.x + sign * dx * share, m.z + sign * dz * share);
                    if self
                        .town
                        .collision
                        .overlap(x, z, (m.y + 0.17, m.y + 0.24), 0.09)
                        .is_none()
                    {
                        m.x = x;
                        m.z = z;
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------ scent

    /// Leaves a mark where a cat stands.
    pub(crate) fn leave_scent(&mut self, i: usize, message: Message, post: Option<PostId>) {
        let cat = &self.cats[i];
        let feelings = &cat.feelings;
        let mood = if feelings.anger > 0.5 {
            Mood::Angry
        } else if feelings.fear > 0.4 {
            Mood::Afraid
        } else if feelings.joy > 0.5 {
            Mood::Happy
        } else {
            Mood::Calm
        };
        let at = post
            .map(|p| self.town.blocks[p.block].posts[p.post])
            .unwrap_or(cat.motion_point());
        self.scents.leave(Scent {
            author: cat.id,
            name: cat.name.clone(),
            clan: cat.clan,
            message,
            mood,
            tick: self.tick,
            x: at.x,
            y: cat.motion.y,
            z: at.z,
            post,
        });
    }

    /// Cats leave their scent every few metres, wherever someone may come to read it.
    fn leave_trails(&mut self) {
        for i in 0..self.cats.len() {
            let here = self.cats[i].motion_point();
            let trail = self.cats[i].trail;
            let moved = dist2(here.x, here.z, trail.x, trail.z) > 25.0;
            if moved && !self.cats[i].is_down() && self.player_within(here.x, here.z, 62.0) {
                self.cats[i].trail = here;
                self.leave_scent(i, Message::Passing, None);
            }
        }
        self.scents.fade(self.tick);
    }

    // ------------------------------------------------------------ checking

    /// Fingerprint of the complete state. Two worlds with equal hashes go on identically.
    pub fn state_hash(&self) -> u64 {
        struct Fnv(u64);
        impl std::io::Write for Fnv {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                for &b in bytes {
                    self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
                }
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let mut hash = Fnv(0xcbf2_9ce4_8422_2325);
        serde_json::to_writer(&mut hash, self).expect("the state is plain data");
        hash.0
    }
}
