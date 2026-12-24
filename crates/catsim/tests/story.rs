//! Act one, played by a few lines of code that walk, sneak, bite and hiss like a player would.
#[path = "common/game.rs"]
mod game;

use catsim::World;
use catsim::ability::AbilityKind;
use catsim::cat::{Food, Gesture, Role};
use catsim::deeds::DeedKind;
use catsim::math::{Point, dist};
use catsim::view::Frame;
use catsim::world::{
    Beat, GameEvent, Part, PartnerMood, PlayerInput, Record, Save, StoryMission as Mission,
};
use game::{Game, put};

fn story() -> Game {
    let mut w = World::new(9);
    let player = w.add_story_player();
    let cat = w.player(player).unwrap().cat;
    Game { w, player, cat }
}
fn from(mission: Mission) -> Game {
    let mut g = story();
    g.w.start_story(g.player, mission);
    g.cat = g.p().cat;
    g
}

/// Somebody at the controls.
#[derive(Default)]
struct Bot {
    route: Vec<Point>,
    to: Option<Point>,
    replan: u32,
    stuck: u32,
    said: Vec<(String, String)>,
    /// Never touches anybody.
    gentle: bool,
}

impl Bot {
    fn beat(g: &Game) -> Beat {
        g.w.story.as_ref().unwrap().beat
    }
    fn goal(g: &Game) -> Option<Point> {
        let frame = catsim::view::frame_for(&g.w, g.player, 1.0, None).unwrap();
        let goal = frame.me.story?.goal?;
        Some(Point {
            x: goal[0],
            z: goal[2],
        })
    }
    fn walk(&mut self, g: &mut Game, to: Point, input: &mut PlayerInput) {
        let me = g.me().motion.clone();
        self.replan = self.replan.saturating_sub(1);
        if self.replan == 0 || self.to.is_none_or(|t| dist(t.x, t.z, to.x, to.z) > 1.5) {
            self.replan = 120;
            self.to = Some(to);
            let here = Point { x: me.x, z: me.z };
            self.route = g.w.town.nav.path(here, to, 60_000).unwrap_or_default();
        }
        while self
            .route
            .first()
            .is_some_and(|p| dist(p.x, p.z, me.x, me.z) < 0.35)
        {
            self.route.remove(0);
        }
        let next = self.route.first().copied().unwrap_or(to);
        (input.steer.x, input.steer.z) = (next.x - me.x, next.z - me.z);
        // Over whatever is in the way.
        self.stuck = if me.speed < 0.3 { self.stuck + 1 } else { 0 };
        input.steer.jump = self.stuck % 60 > 20 && self.stuck % 60 < 45;
        if self.stuck > 200 {
            self.replan = 1;
            let side = if self.stuck % 160 < 80 { 1.0 } else { -1.0 };
            (input.steer.x, input.steer.z) = (input.steer.z * side, -input.steer.x * side);
        }
    }
    /// The nearest cat that would fight this one, or is told to be fought.
    fn foe(g: &Game) -> Option<(f64, Point)> {
        let me = g.w.cat(g.cat).unwrap();
        g.w.cats
            .iter()
            .filter(|c| c.clan == Some(90) && c.id != me.id && !c.truce && !c.is_down())
            .map(|c| {
                (
                    c.distance(me),
                    Point {
                        x: c.motion.x,
                        z: c.motion.z,
                    },
                )
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }
    fn fight(&mut self, g: &mut Game, k: u32, input: &mut PlayerInput) {
        let Some((d, at)) = Self::foe(g) else { return };
        self.walk(g, at, input);
        if d < 1.1 {
            let me = &g.me().motion;
            (input.steer.x, input.steer.z) = (at.x - me.x, at.z - me.z);
            input.attack = !self.gentle && k % 20 < 4;
        }
        input.hiss = d < 2.4 && k % 40 < 4;
    }
    fn act(&mut self, g: &mut Game, k: u32) {
        let mut input = PlayerInput::default();
        g.cat = g.p().cat;
        let goal = Self::goal(g);
        match Self::beat(g) {
            Beat::BinBrawl | Beat::BinThorn | Beat::OrderStop | Beat::NightBrick => {
                self.fight(g, k, &mut input);
                if Self::foe(g).is_none_or(|f| f.0 > 9.0)
                    && let Some(goal) = goal
                {
                    self.walk(g, goal, &mut input);
                }
            }
            beat => {
                let me = g.me().motion.clone();
                if let Some(goal) = goal
                    && dist(goal.x, goal.z, me.x, me.z)
                        > if beat == Beat::LunchShare { 0.8 } else { 0.4 }
                {
                    self.walk(g, goal, &mut input);
                    input.steer.sprint = beat == Beat::LunchHome;
                }
                let fits = match beat {
                    Beat::LunchFish => "Pick up the fish",
                    Beat::LunchShare => "Give the fish",
                    _ => "Sniff",
                };
                input.interact = g.p().prompt.starts_with(fits) && k % 30 < 3;
            }
        }
        g.p().input = input;
    }
    /// Plays until a beat comes up, or fails.
    fn until(&mut self, g: &mut Game, beat: Beat, seconds: f64) {
        for k in 0..(seconds * 60.0) as u32 {
            if Self::beat(g) == beat {
                g.p().input = PlayerInput::default();
                g.cat = g.p().cat;
                return;
            }
            self.act(g, k);
            g.w.step();
            self.listen(g);
        }
        let me = g.me().motion_point();
        panic!(
            "stuck in {:?} at {me:?}, wants {:?}",
            Self::beat(g),
            Self::goal(g)
        );
    }
    fn listen(&mut self, g: &mut Game) {
        for e in std::mem::take(&mut g.w.events) {
            if let GameEvent::Say { name, text, .. } = e {
                self.said.push((name, text));
            }
        }
    }
}

fn record(g: &Game, mission: Mission) -> Record {
    let story = g.w.story.as_ref().unwrap();
    *story.record.iter().find(|r| r.mission == mission).unwrap()
}

#[test]
fn act_one_can_be_played_from_lunch_to_the_end() {
    let mut g = story();
    let jinx = g.cat;
    let mut bot = Bot::default();
    bot.until(&mut g, Beat::LunchShare, 300.0);
    assert!(g.p().duo.is_none());
    bot.until(&mut g, Beat::BinVisit, 60.0);
    assert!(g.deeds().contains(&DeedKind::FedStray));
    bot.until(&mut g, Beat::BinThorn, 200.0);
    bot.until(&mut g, Beat::BinDoor, 120.0);
    assert!(!g.me().is_down());
    bot.until(&mut g, Beat::OrderCall, 120.0);
    let thorn = g.p().cat;
    assert_ne!(thorn, jinx);
    let ability = g.w.cat(thorn).unwrap().ability.unwrap();
    assert_eq!(ability.kind, AbilityKind::Unshakable);
    bot.until(&mut g, Beat::OrderRefuse, 400.0);
    assert!(g.deeds().contains(&DeedKind::ProtectedKittens));
    bot.until(&mut g, Beat::NightSneak, 120.0);
    assert_eq!(g.p().cat, jinx);
    bot.until(&mut g, Beat::NightBrick, 400.0);
    let start = g.w.tick;
    bot.until(&mut g, Beat::NightOver, 300.0);
    let seconds = (g.w.tick - start) / 60;
    assert!((8..200).contains(&seconds), "a boss fight of {seconds} s");
    bot.until(&mut g, Beat::Over, 120.0);
    assert_eq!(g.p().duo.as_ref().unwrap().other, thorn);
    assert_eq!(g.w.story.as_ref().unwrap().record.len(), 4);
    let brick = g.w.cats.iter().find(|c| c.name == "Brick").unwrap();
    assert!(!brick.is_down(), "driven out, not killed");
    g.run(60.0, |_, _| {});
    assert!(!g.w.cats.iter().any(|c| c.name == "Brick"));
    assert!(g.w.clan(90).is_none());
    assert!(g.w.cat(thorn).is_some());
    // Nothing of what is to come may slip out.
    let all: String = bot
        .said
        .iter()
        .map(|s| format!("{}: {}\n", s.0, s.1))
        .collect();
    for secret in ["Biscuit", "biscuit", "father", "daughter"] {
        assert!(!all.contains(secret), "{secret}");
    }
    assert!(
        bot.said
            .iter()
            .any(|s| s.0 == "Perry" && s.1 == "It’s Gary.")
    );
    assert!(
        !bot.said.iter().any(|s| s.0 == "Gary"),
        "nobody gets it right"
    );
}

#[test]
fn lunch_can_be_stolen_unseen_or_with_a_scene() {
    let mut quiet = story();
    let mut bot = Bot::default();
    bot.until(&mut quiet, Beat::LunchFish, 200.0);
    let guard = quiet.w.story.as_ref().unwrap().cast(Part::Dribble).unwrap();
    // Asleep on the job is as good as crept past.
    quiet.w.cat_mut(guard).unwrap().truce = true;
    bot.until(&mut quiet, Beat::BinVisit, 200.0);
    let r = record(&quiet, Mission::Lunch);
    assert!(!r.loud && !r.rough);

    let mut loud = story();
    let mut bot = Bot::default();
    bot.until(&mut loud, Beat::LunchFish, 200.0);
    let guard = loud.w.story.as_ref().unwrap().cast(Part::Dribble).unwrap();
    loud.run(60.0, |g, k| {
        let mut input = PlayerInput::default();
        if Bot::foe(g).is_some() {
            bot.fight(g, k, &mut input);
        }
        g.me().health = 100.0;
        g.p().input = input;
    });
    assert!(loud.w.cat(guard).is_none_or(|c| c.truce), "had enough");
    bot.until(&mut loud, Beat::BinVisit, 300.0);
    assert!(record(&loud, Mission::Lunch).loud);
}

#[test]
fn the_kittens_can_be_kept_safe_without_a_scratch() {
    let mut g = from(Mission::TheOrder);
    let mut bot = Bot {
        gentle: true,
        ..Bot::default()
    };
    bot.until(&mut g, Beat::NightPlan, 500.0);
    assert!(!record(&g, Mission::TheOrder).rough);
}

#[test]
fn a_knockout_starts_the_scene_again_and_never_ends_the_game() {
    let mut g = from(Mission::BrickByBrick);
    let mut bot = Bot::default();
    bot.until(&mut g, Beat::NightSneak, 100.0);
    g.me().health = 0.0;
    g.me().motion.mode = catsim::movement::Mode::Down;
    g.me().down_left = 1.0;
    g.run(2.0, |_, _| {});
    assert!(!g.me().is_down());
    assert_eq!(Bot::beat(&g), Beat::NightSneak);
    assert_eq!(g.p().deaths, 1);
}

/// After act one, with the pair somewhere quiet.
fn pair() -> (Game, u32) {
    let mut g = from(Mission::Free);
    let thorn = g.p().duo.as_ref().unwrap().other;
    let me = g.cat;
    g.w.cats.retain(|c| c.id == me || c.id == thorn);
    g.w.traffic.clear();
    put(g.me(), 0.8, -28.3);
    g.me().motion.yaw = 0.0;
    put(g.w.cat_mut(thorn).unwrap(), 0.8, -27.6);
    (g, thorn)
}
fn regard(g: &Game) -> f64 {
    g.w.player(g.player).unwrap().duo.as_ref().unwrap().regard
}
fn mood(g: &Game) -> PartnerMood {
    g.w.player(g.player).unwrap().duo.as_ref().unwrap().mood()
}

#[test]
fn the_two_can_be_swapped_and_the_other_one_follows() {
    let (mut g, thorn) = pair();
    let jinx = g.cat;
    assert!(g.w.switch(g.player));
    assert_eq!(g.p().cat, thorn);
    assert_eq!(g.w.cat(thorn).unwrap().role, Role::Player);
    assert_eq!(g.w.cat(jinx).unwrap().role, Role::Member);
    let clan = g.p().clan;
    assert_eq!(g.w.clan(clan).unwrap().leader, Some(thorn));
    put(g.w.cat_mut(thorn).unwrap(), 0.8, -18.0);
    g.run(15.0, |_, _| {});
    let (a, b) = (g.w.cat(thorn).unwrap(), g.w.cat(jinx).unwrap());
    assert!(
        a.distance(b) < 6.0,
        "Jinx stayed {} m behind",
        a.distance(b)
    );
    assert!(g.w.switch(g.player));
    assert_eq!(g.p().cat, jinx);
}

#[test]
fn being_a_jerk_costs_and_making_up_works_for_both() {
    for swapped in [false, true] {
        let (mut g, _) = pair();
        if swapped {
            assert!(g.w.switch(g.player));
            g.cat = g.p().cat;
        }
        let other = g.p().duo.as_ref().unwrap().other;
        // Doing nothing wrong is all it takes.
        let before = regard(&g);
        g.run(60.0, |_, _| {});
        assert!(regard(&g) >= before);
        g.run(60.0, |g, k| {
            if g.w
                .player(g.player)
                .unwrap()
                .duo
                .as_ref()
                .unwrap()
                .walked_out
            {
                g.p().input = PlayerInput::default();
                return;
            }
            let c = g.w.cat(other).unwrap().motion_point();
            put(g.me(), c.x, c.z - 0.6);
            g.me().motion.yaw = 0.0;
            g.p().input.attack = k % 40 < 4;
        });
        assert_eq!(mood(&g), PartnerMood::Gone, "at {}", regard(&g));
        assert!(!g.w.cat(other).unwrap().is_down());
        assert!(!g.w.switch(g.player));
        assert!(g.deeds().contains(&DeedKind::HurtPartner));
        // Fish helps.
        g.p().input = PlayerInput::default();
        g.run(1.0, |_, _| {});
        for _ in 0..3 {
            let c = g.w.cat(other).unwrap().motion_point();
            put(g.me(), c.x, c.z - 0.6);
            g.me().carry = Some(Food::Fish);
            g.run(0.2, |g, _| g.p().input.interact = true);
            g.p().input.interact = false;
            g.run(3.0, |_, _| {});
        }
        assert_ne!(mood(&g), PartnerMood::Gone);
        assert_ne!(mood(&g), PartnerMood::Sulking, "at {}", regard(&g));
        assert!(g.w.switch(g.player));
    }
}

#[test]
fn thorn_kneads_only_while_nobody_looks() {
    let (mut g, thorn) = pair();
    g.p().duo.as_mut().unwrap().regard = 80.0;
    let gesture = |g: &Game| g.w.cat(thorn).unwrap().gesture.map(|x| x.0);
    let sit = |g: &mut Game| {
        let c = g.w.cat_mut(thorn).unwrap();
        c.posture = catsim::cat::Posture::Sit;
        c.motion.speed = 0.0;
    };
    g.me().motion.yaw = catsim::math::PI;
    g.run(0.5, |g, _| sit(g));
    assert_eq!(gesture(&g), Some(Gesture::Knead));
    g.me().motion.yaw = 0.0;
    g.run(0.1, |g, _| sit(g));
    assert_eq!(gesture(&g), Some(Gesture::LookAway));
}

#[test]
fn a_saved_story_goes_on_where_its_mission_began() {
    let reload = |g: &Game| {
        let text = g.w.save(g.player).unwrap().to_json();
        let save = Save::from_json(&text).unwrap();
        assert_eq!(save.to_json(), text);
        let mut w = World::new(save.seed);
        let player = w.add_saved_player(&save);
        let cat = w.player(player).unwrap().cat;
        Game { w, player, cat }
    };
    let mut g = from(Mission::TheOrder);
    Bot::default().until(&mut g, Beat::OrderKittens, 300.0);
    let mut again = reload(&g);
    assert_eq!(Bot::beat(&again), Beat::OrderCall);
    assert_eq!(again.me().name, "Thorn");
    let own = again.p().own;
    assert_eq!(again.w.cat(own).unwrap().name, "Jinx");

    let mut g = from(Mission::Free);
    g.p().duo.as_mut().unwrap().regard = 72.0;
    assert!(g.w.switch(g.player));
    let mut again = reload(&g);
    assert_eq!(again.me().name, "Thorn");
    assert_eq!(regard(&again), 72.0);
    assert_eq!(again.w.cats.iter().filter(|c| c.name == "Thorn").count(), 1);
    assert_eq!(again.w.cats.iter().filter(|c| c.name == "Jinx").count(), 1);
    // And through the wire.
    let frame = catsim::view::frame_for(&again.w, again.player, 1.0, None).unwrap();
    let json = serde_json::to_string(&frame).unwrap();
    let back: Frame = serde_json::from_str(&json).unwrap();
    assert_eq!(back.me.partner.unwrap().name, "Jinx");
}

#[test]
fn a_save_of_version_two_is_a_game_without_story() {
    let g = Game::new();
    let mut v: serde_json::Value =
        serde_json::from_str(&g.w.save(g.player).unwrap().to_json()).unwrap();
    v["v"] = 2.into();
    for key in ["story", "partner", "as_partner"] {
        v.as_object_mut().unwrap().remove(key);
    }
    let save = Save::from_json(&v.to_string()).unwrap();
    assert!(save.to_json().contains("\"v\":3"));
    let mut w = World::new(save.seed);
    let p = w.add_saved_player(&save);
    assert!(w.story.is_none() && w.player(p).unwrap().duo.is_none());
}
