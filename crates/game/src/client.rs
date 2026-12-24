//! The game as the player has it open: which screen, which world, and what came out of it this frame.

use crate::camera::CameraRig;
use crate::host::{Home, Host, Update};
use crate::input::{Controls, Device};
use crate::store;
use crate::ui::{Pointers, Thumb};
use bevy::platform::collections::HashSet;
use bevy::prelude::*;
use catsim::design::{Design, Trait};
use catsim::names::CAT_NAMES;
use catsim::protocol::{ClientMsg, PROTOCOL};
use catsim::town::Town;
use catsim::view::{CatView, Frame, PartnerView};
use catsim::world::{GameEvent, PlayerInput, Save, StoryMission};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Stage {
    #[default]
    Title,
    /// Choosing a name and a coat. `true` when joining a server.
    Create(bool),
    /// Whose town, and at what address.
    Join,
    /// The story so far, to play again.
    Chapters,
    /// "Really throw the old game away?" `true` for the story.
    Sure(bool),
    Play,
    /// What there is to do, and the way out.
    Paused,
    Map,
    Clan,
    Stats,
    Settings,
    Controls,
    /// Waiting for a server.
    Knocking,
}
impl Stage {
    /// The player's game is open, even if a menu covers it.
    pub fn in_game(self) -> bool {
        matches!(self, Self::Play | Self::Paused | Self::Map | Self::Clan | Self::Stats)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Name,
    Clan,
    Address,
}

/// Who the player wants to be.
#[derive(Clone, Debug)]
pub struct Identity {
    pub name: String,
    pub clan: String,
    pub color: usize,
    /// Which of [`MARKS`](crate::icons::MARKS) the clan wears.
    pub mark: u8,
    pub look: u32,
    pub address: String,
}

pub const COLORS: [u32; 8] = [
    0xf2a03d, 0x4fb0c6, 0xd9556b, 0x8bbf5a, 0xa884d6, 0xe8d25b, 0xe78ac3, 0xdedede,
];
pub const CLANS: [&str; 10] = [
    "Sofa Pirates",
    "Late Lunch",
    "Bin Royalty",
    "Radiator Club",
    "The Zoomies",
    "Tuna Union",
    "Laser Hunters",
    "Third Breakfast",
    "Box Inspectors",
    "Loud Purrs",
];

impl Identity {
    pub fn random(n: u32) -> Self {
        let pick = |list: &[&str], k: u32| (list[(n.wrapping_mul(k) >> 7) as usize % list.len()]).to_owned();
        Self {
            name: pick(&CAT_NAMES, 2_654_435_761),
            clan: pick(&CLANS, 1_103_515_245),
            color: (n >> 3) as usize % COLORS.len(),
            mark: (n >> 6) as u8 % 8,
            look: Design::random(n).pack(),
            address: String::new(),
        }
    }
    pub fn design(&self) -> Design {
        Design::read(self.look).unwrap_or_default()
    }
    /// Changes one thing about the cat. False if it was like that already.
    pub fn wear(&mut self, which: Trait, value: u8) -> bool {
        let mut design = self.design();
        design.set(which, value);
        let changed = design.pack() != self.look;
        self.look = design.pack();
        changed
    }
    pub fn join(&self) -> ClientMsg {
        ClientMsg::Join {
            v: PROTOCOL,
            name: self.name.clone(),
            clan: self.clan.clone(),
            // The mark travels in the byte a colour leaves empty.
            color: COLORS[self.color % COLORS.len()] | u32::from(self.mark) << 24,
            look: self.look,
        }
    }
}

#[derive(Resource)]
pub struct Client {
    pub host: Box<dyn Host>,
    pub stage: Stage,
    /// Where Back leads from settings and controls.
    pub before: Stage,
    /// Real seconds on this screen.
    pub stage_age: f32,
    pub frame: Option<Box<Frame>>,
    /// Everything that happened since the last drawn frame.
    pub news: Vec<GameEvent>,
    /// The game with a cat of the player's own.
    pub saved: Option<Save>,
    /// The game with Jinx and Thorn.
    pub story: Option<Save>,
    /// Whether the open game is the story.
    pub in_story: bool,
    /// A chapter played again: nothing of it is kept.
    pub replay: bool,
    /// Seconds until a chapter played again is over and the list comes back.
    closing: Option<f32>,
    /// Looking up the keys of another device than the one in use.
    pub keys_of: Option<Device>,
    /// The cat on the turntable says something.
    pub speaks: bool,
    /// Where a new story starts, if not at its beginning. For checks.
    pub mission: Option<StoryMission>,
    pub who: Identity,
    pub typing: Option<Field>,
    /// One line of bad news for the title screen.
    pub sorry: String,
    pub thumbs_before: HashSet<Thumb>,
    /// Shows whom the player will be, until a game starts.
    pub is_real: bool,
    /// Somebody speaks and the player listens: the picture belongs to them alone.
    pub scene: bool,
    pub since_save: f32,
    /// World seconds since the start, for things that come and go.
    pub clock: f32,
}

/// The town behind the title: the player's own if there is one.
pub fn backdrop(save: Option<&Save>, seed: u32, who: &Identity) -> Box<dyn Host> {
    match save {
        Some(save) => Box::new(Home::resume(save)),
        None => Box::new(Home::new(seed, &who.join())),
    }
}

/// The client's own copy of the town, kept in step with what breaks. For the camera and paws.
#[derive(Resource)]
pub struct Streets(pub Town);

impl Client {
    pub fn new(seed: u32, luck: u32) -> Self {
        let mut sorry = String::new();
        let mut read = |name| {
            store::read(name).and_then(|text| match Save::from_json(&text) {
                Ok(save) => Some(save),
                Err(why) => {
                    warn!("{name} not readable: {why:?}");
                    sorry = "Your old save could not be read. It is still there, but the cat is not talking.".into();
                    None
                }
            })
        };
        let (saved, story) = (read(store::SAVE), read(store::STORY));
        let who = Identity::random(luck);
        let host = backdrop(story.as_ref().or(saved.as_ref()), seed, &who);
        Self {
            host,
            stage: Stage::Title,
            before: Stage::Title,
            stage_age: 0.0,
            frame: None,
            news: Vec::new(),
            saved,
            story,
            in_story: false,
            replay: false,
            closing: None,
            keys_of: None,
            speaks: false,
            mission: None,
            who,
            typing: None,
            sorry,
            thumbs_before: HashSet::default(),
            is_real: false,
            scene: false,
            since_save: 0.0,
            clock: 0.0,
        }
    }
    pub fn go(&mut self, stage: Stage) {
        self.stage = stage;
        self.stage_age = 0.0;
        self.typing = None;
    }
    pub fn me(&self) -> Option<&CatView> {
        let f = self.frame.as_ref()?;
        f.cats.iter().find(|c| c.id == f.me.cat)
    }
    /// The other half of the duo.
    pub fn partner(&self) -> Option<&PartnerView> {
        self.frame.as_ref()?.me.partner.as_ref()
    }
    pub fn cat(&self, id: u32) -> Option<&CatView> {
        self.frame.as_ref()?.cats.iter().find(|c| c.id == id)
    }
    /// How fast the world runs for the player: 1, less in slow time, 0 when it stands still.
    pub fn pace(&self) -> f32 {
        let still = self.host.can_pause() && self.is_real && self.stage != Stage::Play;
        if still { 0.0 } else { self.frame.as_ref().map_or(1.0, |f| f.pace as f32) }
    }
    /// Shuts the game that is open. The town goes on behind the menus.
    pub fn leave(&mut self, seed: u32) {
        self.is_real = false;
        self.closing = None;
        self.host = backdrop(self.story.as_ref().or(self.saved.as_ref()), seed, &self.who);
    }
    pub fn save(&mut self) {
        self.since_save = 0.0;
        if !self.is_real || self.replay {
            return;
        }
        let Some(text) = self.host.save() else { return };
        let (name, slot) = if self.in_story { (store::STORY, &mut self.story) } else { (store::SAVE, &mut self.saved) };
        if let Err(why) = store::write(name, &text) {
            warn!("not saved: {why}");
            self.sorry = format!("Could not save: {why}.");
        }
        *slot = Save::from_json(&text).ok();
    }
}

/// The end card has its six seconds first.
const ENDING: f32 = 6.8;
const SAVE_EVERY: f32 = 12.0;

pub fn advance(
    time: Res<Time>,
    controls: Res<Controls>,
    rig: Res<CameraRig>,
    mut client: ResMut<Client>,
    mut streets: ResMut<Streets>,
    pointers: Res<Pointers>,
) {
    let client = &mut *client;
    let dt = time.delta_secs();
    client.stage_age += dt;
    client.clock += dt * client.pace();
    client.news.clear();
    client.thumbs_before.clone_from(&pointers.held);
    let playing = client.stage == Stage::Play;
    let input = if playing { controls.world(rig.yaw) } else { PlayerInput { meow: std::mem::take(&mut client.speaks), ..PlayerInput::default() } };
    if matches!(client.stage, Stage::Create(_)) {
        client.host.stand();
    }
    let stands_still = client.is_real && !playing && client.host.can_pause();
    let seconds = if stands_still { 0.0 } else { f64::from(dt.min(0.1)) };
    match client.host.advance(seconds, &input) {
        Update::Waiting => {}
        Update::Frame(mut frame) => {
            client.news.append(&mut frame.events);
            client.frame = Some(frame);
            if client.stage == Stage::Knocking {
                client.is_real = true;
                client.go(Stage::Play);
            }
        }
        Update::Lost(why) => {
            client.sorry = why;
            client.is_real = false;
            client.host = Box::new(Home::new(streets.0.seed, &client.who.join()));
            client.go(Stage::Join);
        }
    }
    if client.replay && client.news.iter().any(|e| matches!(e, GameEvent::Card { score: Some(_), .. })) {
        client.closing = Some(ENDING);
    }
    for event in &client.news {
        match event {
            GameEvent::Break { item, .. } => streets.0.set_broken(*item, true),
            GameEvent::Restore { item } => streets.0.set_broken(*item, false),
            _ => {}
        }
    }
    if playing && let Some(left) = &mut client.closing {
        *left -= dt;
        if *left < 0.0 {
            client.leave(streets.0.seed);
            client.go(Stage::Chapters);
        }
    }
    if playing {
        client.since_save += dt;
        if client.since_save > SAVE_EVERY {
            client.save();
        }
    }
}
