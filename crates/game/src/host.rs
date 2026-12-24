//! Where the world runs. The rest of the client only sees [`Host`], so a server can take the place of the
//! world in this process: both speak [`ClientMsg`] and answer with [`Frame`]s.

use catsim::design::Design;
use catsim::protocol::{ClientMsg, clean_text};
use catsim::view::{Frame, frame_for};
use catsim::world::{GameEvent, PlayerInput, Save, StoryMission, World};
use catsim::TICK;

/// How far the player can see animals and food, in metres.
pub const VIEW: f64 = 85.0;
/// Most world steps in one drawn frame. A slower computer gets slower time, not a pile-up.
const MOST_STEPS: u32 = 6;

pub enum Update {
    Waiting,
    Frame(Box<Frame>),
    /// The world is gone, and why.
    Lost(String),
}

pub trait Host: Send + Sync + 'static {
    /// Orders, and nothing that needs an answer.
    fn send(&mut self, msg: ClientMsg);
    /// Lets `seconds` of the player's time pass.
    fn advance(&mut self, seconds: f64, input: &PlayerInput) -> Update;
    /// Whether the world can stand still for one player.
    fn can_pause(&self) -> bool;
    /// The game as text, if this host leaves that to the client.
    fn save(&self) -> Option<String> {
        None
    }
    /// Changes the look of the player's cat before the game starts.
    fn dress(&mut self, _join: &ClientMsg) {}
    /// Keeps the player's cat on its feet, to be looked at.
    fn stand(&mut self) {}
    /// Sets the hour and the rain, for pictures and checks.
    fn set_sky(&mut self, _hour: Option<f64>, _rain: Option<f64>) {}
}

/// The world in this process.
pub struct Home {
    world: World,
    player: u32,
    /// World seconds not yet stepped.
    owed: f64,
    news: Vec<GameEvent>,
}

impl Home {
    /// A new game. `join` is the message a server would get.
    pub fn new(seed: u32, join: &ClientMsg) -> Self {
        let mut world = World::new(seed);
        let ClientMsg::Join {
            name,
            clan,
            color,
            look,
            ..
        } = join
        else {
            unreachable!("a game starts with a join");
        };
        let (name, clan) = (clean_text(name, "Stray"), clean_text(clan, "Strays"));
        let player = world.add_player(&name, &clan, *color, *look);
        Self::of(world, player)
    }
    /// The main story from its first morning.
    pub fn story(seed: u32) -> Self {
        let mut world = World::new(seed);
        let player = world.add_story_player();
        Self::of(world, player)
    }
    /// A mission of the story, for pictures and checks.
    pub fn mission(seed: u32, mission: StoryMission) -> Self {
        let mut home = Self::story(seed);
        home.world.events.clear();
        home.world.start_story(home.player, mission);
        home
    }
    pub fn resume(save: &Save) -> Self {
        let mut world = World::new(save.seed);
        let player = world.add_saved_player(save);
        Self::of(world, player)
    }
    fn of(world: World, player: u32) -> Self {
        Self {
            world,
            player,
            owed: 0.0,
            news: Vec::new(),
        }
    }
}

impl Host for Home {
    fn send(&mut self, msg: ClientMsg) {
        match msg {
            ClientMsg::Order { o } => self.world.order(self.player, o),
            ClientMsg::Switch => {
                self.world.switch(self.player);
            }
            _ => {}
        }
    }

    fn advance(&mut self, seconds: f64, input: &PlayerInput) -> Update {
        if let Some(p) = self.world.player_mut(self.player) {
            let old = p.input;
            // Taps wait until the world has used them.
            p.input = PlayerInput {
                attack: old.attack || input.attack,
                hiss: old.hiss || input.hiss,
                blink: old.blink || input.blink,
                meow: old.meow || input.meow,
                groom: old.groom || input.groom,
                ability: old.ability || input.ability,
                ..*input
            };
        }
        self.owed += seconds * self.world.pace();
        let mut steps = 0;
        while self.owed >= TICK {
            self.owed -= TICK;
            steps += 1;
            self.world.step();
            self.news.append(&mut self.world.events);
            if steps == MOST_STEPS {
                self.owed = 0.0;
            }
        }
        let Some(mut frame) = frame_for(&self.world, self.player, self.owed / TICK, Some(VIEW))
        else {
            return Update::Lost("Your cat walked out of the story.".into());
        };
        let me = self.player;
        frame.events = std::mem::take(&mut self.news);
        frame
            .events
            .retain(|e| e.addressee().is_none_or(|to| to == me));
        Update::Frame(Box::new(frame))
    }

    fn can_pause(&self) -> bool {
        true
    }
    fn save(&self) -> Option<String> {
        Some(self.world.save(self.player)?.to_json())
    }
    fn set_sky(&mut self, hour: Option<f64>, rain: Option<f64>) {
        self.world.time = hour.unwrap_or(self.world.time);
        self.world.weather.rain = rain.unwrap_or(self.world.weather.rain);
    }
    fn stand(&mut self) {
        if let Some(cat) = self.world.player(self.player).map(|p| p.cat).and_then(|c| self.world.cat_mut(c)) {
            cat.idle = 0.0;
        }
    }
    fn dress(&mut self, join: &ClientMsg) {
        let ClientMsg::Join {
            name,
            clan,
            color,
            look,
            ..
        } = join
        else {
            return;
        };
        let Some((cat, clan_id)) = self.world.player(self.player).map(|p| (p.cat, p.clan)) else {
            return;
        };
        if let Some(cat) = self.world.cat_mut(cat) {
            cat.seed = *look;
            cat.age = Design::read(*look).map_or(cat.age, |d| d.years());
            name.clone_into(&mut cat.name);
        }
        if let Some(c) = self.world.clans.iter_mut().find(|c| c.id == clan_id) {
            c.color = *color;
            clan.clone_into(&mut c.name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use catsim::protocol::PROTOCOL;

    fn join() -> ClientMsg {
        ClientMsg::Join {
            v: PROTOCOL,
            name: "Test".into(),
            clan: "Testers".into(),
            color: 0xff_8800,
            look: 5,
        }
    }
    fn frame(update: Update) -> Box<Frame> {
        match update {
            Update::Frame(f) => f,
            _ => panic!("no frame"),
        }
    }

    #[test]
    fn a_tap_between_two_ticks_is_not_lost() {
        let mut host = Home::new(9, &join());
        let tap = PlayerInput {
            meow: true,
            ..PlayerInput::default()
        };
        let first = frame(host.advance(TICK * 0.4, &tap));
        assert!(first.events.is_empty(), "nothing has happened yet");
        let mut heard = false;
        for _ in 0..10 {
            let f = frame(host.advance(TICK, &PlayerInput::default()));
            heard |= f.cats.iter().any(|c| c.id == f.me.cat && c.action.is_some());
        }
        assert!(heard);
    }

    #[test]
    fn a_save_brings_the_same_cat_back() {
        let mut host = Home::new(9, &join());
        for _ in 0..30 {
            host.advance(TICK, &PlayerInput::default());
        }
        let text = host.save().expect("a save");
        let mut again = Home::resume(&Save::from_json(&text).expect("a good save"));
        let f = frame(again.advance(0.0, &PlayerInput::default()));
        let me = f.cats.iter().find(|c| c.id == f.me.cat).expect("me");
        assert_eq!((me.name.as_str(), me.seed), ("Test", 5));
    }

    #[test]
    fn the_swap_button_hands_over_the_other_cat() {
        let mut host = Home::mission(9, StoryMission::Free);
        let before = frame(host.advance(TICK, &PlayerInput::default()));
        let partner = before.me.partner.expect("Thorn is there");
        host.send(ClientMsg::Switch);
        let after = frame(host.advance(TICK, &PlayerInput::default()));
        assert_eq!(after.me.cat, partner.id);
        assert_eq!(after.me.partner.expect("Jinx is there").id, before.me.cat);
    }

    #[test]
    fn slow_time_slows_the_world_but_not_the_player_clock() {
        let mut host = Home::new(9, &join());
        let use_it = PlayerInput {
            ability: true,
            ..PlayerInput::default()
        };
        host.advance(TICK * 1.5, &use_it);
        let ticks = host.world.tick;
        for _ in 0..60 {
            host.advance(TICK, &PlayerInput::default());
        }
        let slow = host.world.tick - ticks;
        assert!(slow < 45, "{slow} ticks in one second");
    }
}
