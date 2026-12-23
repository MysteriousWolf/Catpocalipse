#[path = "common/script.rs"]
mod script;

use catsim::World;
use catsim::cat::{Cat, LifeStage, Role};
use catsim::deeds::DeedKind;
use catsim::math::{PI, atan2};
use catsim::missions::MISSIONS;
use catsim::movement::Mode;
use catsim::scent::Message;
use catsim::town::ItemType;
use catsim::world::{GameEvent, Holder, Player, Save, SaveError};

struct Game {
    w: World,
    player: u32,
    cat: u32,
}

impl Game {
    fn new() -> Self {
        let mut w = World::new(9);
        let player = w.add_player("Tester", "Testers", 0xffaa00, 3);
        let cat = w.player(player).unwrap().cat;
        Self { w, player, cat }
    }
    fn p(&mut self) -> &mut Player {
        self.w.player_mut(self.player).unwrap()
    }
    fn me(&mut self) -> &mut Cat {
        self.w.cat_mut(self.cat).unwrap()
    }
    fn keep_only(&mut self, others: &[u32]) {
        let me = self.cat;
        self.w.cats.retain(|c| c.id == me || others.contains(&c.id));
    }
    fn first(&self, role: Role) -> u32 {
        self.w.cats.iter().find(|c| c.role == role).unwrap().id
    }
    /// Runs the world, calling `each` before every tick with its number.
    fn run(&mut self, seconds: f64, mut each: impl FnMut(&mut Self, u32)) {
        for k in 0..(seconds * 60.0).ceil() as u32 {
            each(self, k);
            self.w.step();
        }
    }
    fn mark(&mut self, block: usize, post: usize, seconds: f64) {
        let q = self.w.town.blocks[block].posts[post];
        put(self.me(), q.x + 0.35, q.z);
        self.run(seconds, |g, _| {
            g.me().health = 100.0;
            g.p().input.interact = true;
        });
        self.p().input.interact = false;
        self.run(0.1, |_, _| {});
    }
    fn deeds(&mut self) -> Vec<DeedKind> {
        self.p().deeds.deeds.iter().map(|d| d.kind).collect()
    }
}

fn put(c: &mut Cat, x: f64, z: f64) {
    let m = &mut c.motion;
    (m.x, m.y, m.z) = (x, 0.0, z);
    (m.vx, m.vy, m.vz, m.speed) = (0.0, 0.0, 0.0, 0.0);
    m.mode = Mode::Ground;
}

#[test]
fn a_stray_can_be_befriended_by_slow_blinking() {
    let mut g = Game::new();
    let stray = g.first(Role::Stray);
    g.keep_only(&[stray]);
    g.w.traffic.clear();
    put(g.me(), 0.8, -28.3);
    g.me().motion.yaw = 0.0;
    let s = g.w.cat_mut(stray).unwrap();
    put(s, 0.8, -26.5);
    s.motion.yaw = PI;
    g.run(40.0, |g, k| {
        let s = g.w.cat(stray).unwrap();
        if s.is_stray() {
            let (x, z) = (s.motion.x, s.motion.z);
            let m = &mut g.me().motion;
            m.yaw = atan2(x - m.x, z - m.z);
            g.p().input.blink = k % 150 == 0;
        }
    });
    let clan = g.p().clan;
    assert_eq!(g.w.cat(stray).unwrap().clan, Some(clan));
    assert_eq!(g.p().stats.friends, 1);
    assert_eq!(g.deeds(), [DeedKind::Befriended]);
}

#[test]
fn marking_three_posts_claims_an_empty_block() {
    let mut g = Game::new();
    g.keep_only(&[]);
    for post in 0..3 {
        g.mark(8, post, 2.6);
    }
    let clan = g.p().clan;
    assert_eq!(g.w.turf[8].owner, Some(clan));
    assert_eq!(g.w.marks_on(8), [Some(clan); 3]);
}

#[test]
fn marking_a_rival_post_starts_a_war_and_routing_the_defenders_wins_it() {
    let mut g = Game::new();
    let me = g.cat;
    for c in g.w.cats.iter_mut().filter(|c| c.id != me) {
        put(c, -100.0, 100.0);
    }
    g.mark(5, 2, 2.4);
    assert_eq!(g.w.wars.len(), 1);
    g.run(40.0, |g, _| {
        g.me().health = 100.0;
        if g.me().is_down() {
            return;
        }
        let i = g.w.index_of(me).unwrap();
        for k in 0..g.w.cats.len() {
            let c = &g.w.cats[k];
            if c.clan == Some(3) && c.health > 0.0 && c.distance(&g.w.cats[i]) < 20.0 {
                g.w.hurt(k, 200.0, Some(i));
            }
        }
    });
    let clan = g.p().clan;
    assert_eq!(g.w.turf[5].owner, Some(clan));
    assert_eq!(g.w.marks_on(5), [Some(clan); 3]);
    assert_eq!(g.p().stats.takeovers, 1);
    let player = g.player;
    let told = |e: &GameEvent| matches!(e, GameEvent::Toast { to, text, .. } if *to == player && text.contains("yours"));
    assert!(g.w.events.iter().any(told));
    assert!(g.deeds().contains(&DeedKind::ConqueredBlock));
}

#[test]
fn a_toppled_bin_spills_food_that_can_be_eaten() {
    let mut g = Game::new();
    g.keep_only(&[]);
    let bin =
        g.w.town
            .items
            .iter()
            .find(|i| i.kind == ItemType::Bin && i.block == Some(9))
            .unwrap()
            .id;
    g.w.smash(bin, (1.0, 0.0), 3.0);
    let l = g.w.loot[0];
    put(g.me(), l.x, l.z);
    g.me().motion.y = l.y;
    g.p().input.interact = true;
    g.w.step();
    g.p().input.interact = false;
    g.w.step();
    assert!(g.me().carry.is_some());
    g.run(2.5, |g, _| g.p().input.interact = true);
    assert_eq!(g.p().stats.eaten, 1);
    assert!(g.p().mission >= 1);
}

#[test]
fn a_save_survives_the_round_trip() {
    let mut g = Game::new();
    let clan = g.p().clan;
    g.w.turf[8].owner = Some(clan);
    g.w.turf[5].owner = None;
    g.p().respect = 77;
    g.p().stats.eaten = 4;
    let stray = g.first(Role::Stray);
    let s = g.w.cat_mut(stray).unwrap();
    s.clan = Some(clan);
    s.role = Role::Member;
    s.name = "Rememberme".into();
    s.age = 0.5;
    g.w.beaten.push("Rusty".into());

    let text = g.w.save(g.player).unwrap().to_json();
    let save = Save::from_json(&text).unwrap();
    assert_eq!(save.to_json(), text);
    let mut w = World::new(save.seed);
    let p = w.add_saved_player(&save);
    let p = w.player(p).unwrap();
    assert_eq!(w.turf[8].owner, Some(p.clan));
    assert_eq!(w.turf[5].owner, None);
    assert_eq!(p.respect, 77);
    let friend = w
        .clan_cats(p.clan)
        .find(|c| c.name == "Rememberme")
        .unwrap();
    assert_eq!(friend.life_stage(), LifeStage::Kitten);
    assert!(
        !w.cats
            .iter()
            .any(|c| c.name == "Rusty" && c.role == Role::Leader)
    );
    assert_eq!(w.save(p.id).unwrap().turf[8], Holder::Me);
}

#[test]
fn saves_of_the_old_game_still_load_and_bad_ones_do_not() {
    let old = r#"{"v":1,"seed":9,"time":3.5,"name":"Mo","clan":"Mob","color":1,"look":7,
        "turf":[3,3,2,2,-1,3,-1,2,0,-1,2,1,-1,-1,1,1],"respect":12,"mission":2,
        "stats":{"eaten":1,"friends":1,"posts":3,"roof":0,"caught":0,"takeovers":0,"defended":0,"leaders":[],"broken":2},
        "fallen":[],"cats":[{"name":"Fig","seed":5,"scale":1,"girth":0,"str":1.1,"bold":0.4,"scars":[]}],
        "scars":[],"at":[-81,0,25],"hunger":0.3,"beaten":[]}"#;
    let save = Save::from_json(old).unwrap();
    assert_eq!(save.turf[8], Holder::Me);
    assert_eq!(save.cats[0].traits.boldness, 0.4);
    let mut w = World::new(save.seed);
    let p = w.add_saved_player(&save);
    assert_eq!(w.clan_size(w.player(p).unwrap().clan), 2);
    assert_eq!(Save::from_json(r#"{"v":99}"#), Err(SaveError::TooNew(99)));
    assert!(matches!(
        Save::from_json("{}"),
        Err(SaveError::Unreadable(_))
    ));
    assert!(matches!(
        Save::from_json("nope"),
        Err(SaveError::Unreadable(_))
    ));
}

#[test]
fn the_story_has_a_reachable_end() {
    let mut g = Game::new();
    let clan = g.p().clan;
    let stats = &mut g.p().stats;
    (
        stats.eaten,
        stats.friends,
        stats.roof,
        stats.caught,
        stats.takeovers,
        stats.defended,
    ) = (1, 1, 1, 3, 1, 1);
    stats.leaders = ["Rusty", "Duchess", "Soot"].map(String::from).to_vec();
    for turf in &mut g.w.turf {
        turf.owner = Some(clan);
    }
    for c in
        g.w.cats
            .iter_mut()
            .filter(|c| c.role == Role::Stray)
            .take(4)
    {
        c.clan = Some(clan);
        c.role = Role::Member;
    }
    g.run(1.0, |_, _| {});
    assert_eq!(g.p().mission, MISSIONS.len());
}

#[test]
fn a_rival_notices_a_cat_in_front_but_not_one_creeping_up_from_behind() {
    let noticed = |yaw: f64| {
        let mut g = Game::new();
        let rival = g.first(Role::Member);
        g.keep_only(&[rival]);
        g.w.traffic.clear();
        // Mid-road, with nothing in between.
        put(g.me(), 0.0, -40.0);
        g.run(1.5, |g, _| {
            put(g.me(), 0.0, -40.0);
            let r = g.w.cat_mut(rival).unwrap();
            put(r, 0.0, -36.5);
            r.motion.yaw = yaw;
        });
        g.w.cat(rival).unwrap().look == Some(g.cat)
    };
    assert!(noticed(PI));
    assert!(!noticed(0.0));
}

#[test]
fn passing_cats_leave_a_trail_that_fades() {
    let mut g = Game::new();
    g.keep_only(&[]);
    g.w.traffic.clear();
    put(g.me(), 0.0, -40.0);
    g.run(6.0, |g, _| g.p().input.steer.z = 1.0);
    g.p().input.steer.z = 0.0;
    let mine = |g: &Game| {
        g.w.scents
            .all()
            .iter()
            .filter(|s| s.author == g.cat && s.message == Message::Passing)
            .count()
    };
    assert!(mine(&g) >= 2);
    let freshest = g.w.scents.feed(0.0, -34.0, 20.0).next().unwrap();
    assert_eq!(freshest.name, "Tester");
    g.run(300.0, |_, _| {});
    assert_eq!(mine(&g), 0);
}

#[test]
fn the_same_seed_and_inputs_give_the_same_world() {
    let (a, b) = (script::play(9, 3600), script::play(9, 3600));
    assert_eq!(a.state_hash(), b.state_hash());
    assert_ne!(a.state_hash(), script::play(9, 3599).state_hash());
    assert_ne!(a.state_hash(), script::play(10, 3600).state_hash());
}

/// Ten minutes of play without a broken state, far faster than real time.
#[test]
fn ten_minute_soak() {
    const TICKS: u32 = 36_000;
    let mut w = World::new(9);
    let player = w.add_player("Tester", "Testers", 0xffaa00, 3);
    let (start, mut worst) = (std::time::Instant::now(), std::time::Duration::ZERO);
    for k in 1..=TICKS {
        script::press(&mut w, player, k);
        let tick = std::time::Instant::now();
        w.step();
        worst = worst.max(tick.elapsed());
        w.events.clear();
        for c in &w.cats {
            let m = &c.motion;
            assert!(
                [m.x, m.y, m.z, m.yaw, m.vx, m.vy, m.vz, c.health]
                    .iter()
                    .all(|v| v.is_finite()),
                "{c:?}"
            );
            assert!(m.y > -0.3, "{} fell through the ground at tick {k}", c.name);
        }
    }
    let ms = start.elapsed().as_secs_f64() * 1000.0;
    println!(
        "{ms:.0} ms for 600 s: {:.4} ms per tick, worst {worst:?}, {} cats",
        ms / f64::from(TICKS),
        w.cats.len()
    );
    assert!(ms / f64::from(TICKS) < 2.0);
}
