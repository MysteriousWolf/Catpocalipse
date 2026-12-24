#[path = "common/game.rs"]
mod game;
#[path = "common/script.rs"]
mod script;

use catsim::World;
use catsim::cat::{LifeStage, Role};
use catsim::deeds::DeedKind;
use catsim::math::{PI, Point, atan2, heading};
use catsim::mind::Trip;
use catsim::missions::MISSIONS;
use catsim::scent::Message;
use catsim::town::ItemType;
use catsim::world::{GameEvent, Holder, Save, SaveError};
use game::{Game, put};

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
    g.run(60.0, |g, _| {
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

#[test]
fn cats_on_an_errand_use_the_hole_in_the_hedge() {
    let (mut tried, mut through) = (0, 0);
    let g = Game::new();
    let hedges: Vec<_> =
        g.w.town
            .items
            .iter()
            .filter(|i| !i.holes.is_empty())
            .cloned()
            .collect();
    for hedge in hedges.iter().step_by(3) {
        let mut g = Game::new();
        let stray = g.first(Role::Stray);
        g.keep_only(&[stray]);
        g.w.traffic.clear();
        let (s, c) = heading(hedge.yaw);
        let at = |x: f64, z: f64| (hedge.x + x * c + z * s, hedge.z - x * s + z * c);
        let (from, to) = (at(hedge.holes[0].x, -2.0), at(hedge.holes[0].x, 2.6));
        let free = |p: (f64, f64)| {
            g.w.town
                .collision
                .overlap(p.0, p.1, (0.02, 1.0), 0.3)
                .is_none()
        };
        if !free(from) || !free(to) {
            continue;
        }
        tried += 1;
        let away = at(3.5, -6.0);
        put(g.me(), away.0, away.1);
        put(g.w.cat_mut(stray).unwrap(), from.0, from.1);
        let mut highest: f64 = 0.0;
        g.run(5.0, |g, _| {
            let cat = g.w.cat_mut(stray).unwrap();
            cat.traits.personality.skittish = 0.0;
            cat.mind.drives.errand = Some(Trip {
                goal: Point { x: to.0, z: to.1 },
                left: 9.0,
            });
            highest = highest.max(cat.motion.y);
        });
        let cat = g.w.cat(stray).unwrap();
        let over = (cat.motion.x - hedge.x) * s + (cat.motion.z - hedge.z) * c;
        through += u32::from(over > 0.5 && highest < 0.45);
    }
    assert!(tried > 5);
    assert!(
        through * 10 >= tried * 6,
        "{through} of {tried} went through"
    );
}
