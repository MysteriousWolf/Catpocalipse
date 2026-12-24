//! What makes one animal different from the next: dogs, tempers, self-care and abilities.

#[path = "common/game.rs"]
mod game;

use catsim::World;
use catsim::ability::AbilityKind;
use catsim::cat::{Act, Care, Cat, Role};
use catsim::deeds::DeedKind;
use catsim::math::{PI, dist};
use catsim::mind::Behaviour;
use catsim::mind::dogs::{FIERCE, TIMID};
use catsim::movement::Mode;
use catsim::town::Cover;
use catsim::world::{GameEvent, Save, SoundKind};
use game::{Game, put};

/// Everything about a temper at once: 0 is a wreck, 1 fears nothing.
fn set_grit(c: &mut Cat, grit: f64) {
    c.scale = 1.0;
    c.traits.boldness = grit;
    c.traits.personality.skittish = 1.0 - grit;
    c.traits.personality.dominant = grit;
}

/// The player and one dog on an empty street, the dog facing the player from `z` metres north.
fn meet_dog(grit: f64, z: f64) -> (Game, u32) {
    let mut g = Game::new();
    let dog = g.first(Role::Dog);
    g.keep_only(&[dog]);
    g.w.traffic.clear();
    put(g.me(), 0.0, -40.0);
    set_grit(g.me(), 0.4);
    let d = g.w.cat_mut(dog).unwrap();
    set_grit(d, grit);
    put(d, 0.0, -40.0 + z);
    d.motion.yaw = PI;
    d.mind.drives.post = Some(d.motion_point());
    (g, dog)
}

fn chases(g: &Game, dog: u32) -> bool {
    g.w.cat(dog).unwrap().mind.behaviour == Behaviour::Chase
}
fn heard(g: &Game, kind: SoundKind) -> bool {
    let is = |e: &GameEvent| matches!(e, GameEvent::Sound { sound, .. } if *sound == kind);
    g.w.events.iter().any(is)
}

// ---------------------------------------------------------------- dogs

#[test]
fn every_town_has_dogs_to_fear_and_dogs_that_fear_cats() {
    for seed in [1, 9, 77] {
        let w = World::new(seed);
        let grits: Vec<f64> = w
            .cats
            .iter()
            .filter(|c| c.is_dog())
            .map(Cat::grit)
            .collect();
        println!("seed {seed}: {grits:.2?}");
        assert!(grits.iter().any(|&g| g < TIMID), "{grits:?}");
        assert!(grits.iter().any(|&g| g > FIERCE), "{grits:?}");
    }
}

#[test]
fn a_fierce_dog_warns_then_chases_and_bites() {
    let (mut g, dog) = meet_dog(0.9, 5.0);
    g.run(1.0, |_, _| {});
    assert!(heard(&g, SoundKind::Bark) || !chases(&g, dog));
    assert_eq!(g.me().health, 100.0);
    assert!(g.me().feelings.fear > 0.3);
    let mut chased = false;
    g.run(16.0, |g, _| chased |= chases(g, dog));
    assert!(chased && heard(&g, SoundKind::Bark));
    let health = g.me().health;
    assert!(health < 95.0 && health > 25.0, "{health}");
    // It made its point, and goes home rather than on and on.
    assert!(!chases(&g, dog));
}

#[test]
fn a_timid_dog_runs_from_a_cat() {
    let (mut g, dog) = meet_dog(0.1, 4.0);
    let mut farthest = 0.0f64;
    g.run(4.0, |g, _| {
        let me = g.w.cat(g.cat).unwrap();
        farthest = farthest.max(me.distance(g.w.cat(dog).unwrap()));
    });
    assert!(farthest > 6.0, "{farthest}");
    assert!(heard(&g, SoundKind::Whine));
    assert_eq!(g.me().health, 100.0);
}

#[test]
fn a_dog_cannot_reach_a_cat_that_climbed_and_loses_interest() {
    let mut g = Game::new();
    let dog = g.first(Role::Dog);
    g.keep_only(&[dog]);
    g.w.traffic.clear();
    // Any box a cat can stand on, higher than a dog can leap.
    let floor = |x, z| g.w.town.collision.terrain.height(x, z);
    let perch = *(g.w.town.collision.shapes.iter())
        .find(|s| {
            let h = s.top - floor(s.x, s.z);
            s.half_x > 0.4 && s.half_z > 0.4 && s.bottom < 0.05 && (1.2..2.2).contains(&h)
        })
        .unwrap();
    let me = g.me();
    put(me, perch.x, perch.z);
    me.motion.y = perch.top;
    set_grit(me, 0.4);
    let d = g.w.cat_mut(dog).unwrap();
    set_grit(d, 0.9);
    put(d, perch.x + perch.half_x.max(perch.half_z) + 1.5, perch.z);
    d.mind.drives.post = Some(d.motion_point());
    let mut chased = 0;
    g.run(25.0, |g, _| chased += u32::from(chases(g, dog)));
    println!("at the foot of it for {chased} ticks");
    assert!(chased > 120 && !chases(&g, dog));
    assert_eq!(g.me().health, 100.0);
}

#[test]
fn standing_up_to_a_dog_sees_it_off() {
    let (mut g, dog) = meet_dog(0.7, 3.0);
    let mut fled = false;
    g.run(20.0, |g, k| {
        g.me().health = 100.0;
        g.p().input.hiss = k % 80 == 0;
        g.p().input.attack = k % 80 == 40;
        fled |= g.w.cat(dog).unwrap().mind.behaviour == Behaviour::Flee;
    });
    assert!(fled);
}

#[test]
fn a_shy_cat_runs_from_a_dog_that_a_bold_one_ignores() {
    let flees = |grit| {
        let (mut g, dog) = meet_dog(0.7, 3.5);
        let other = Game::new();
        let stray = other.first(Role::Stray);
        let mut cat = other.w.cat(stray).unwrap().clone();
        set_grit(&mut cat, grit);
        put(&mut cat, 0.0, -40.0);
        cat.id = 9999;
        g.w.cats.push(cat);
        put(g.me(), 20.0, -40.0);
        let mut fled = false;
        g.run(1.5, |g, _| {
            let c = g.w.cat(9999).unwrap();
            fled |= c.mind.behaviour == Behaviour::Flee;
        });
        assert!(g.w.cat(dog).is_some());
        fled
    };
    assert!(flees(0.2));
    assert!(!flees(0.95));
}

// ---------------------------------------------------------------- temper

#[test]
fn cats_come_in_all_sorts() {
    let w = World::new(9);
    let cats: Vec<&Cat> = w.cats.iter().filter(|c| !c.is_dog()).collect();
    let spread = |of: &dyn Fn(&Cat) -> f64| {
        let all = cats.iter().map(|c| of(c));
        let (low, high) = all.fold((1.0f64, 0.0f64), |(l, h), v| (l.min(v), h.max(v)));
        high - low
    };
    assert!(spread(&|c| c.traits.boldness) > 0.5);
    assert!(spread(&|c| c.traits.energy) > 0.6);
    assert!(spread(&|c| c.traits.hates_rain) > 0.7);
    assert!(spread(&|c| c.traits.personality.friendly) > 0.7);
    let haters = cats.iter().filter(|c| c.minds_rain() > 0.3).count();
    assert!(haters > 3 && haters < cats.len() - 3);
}

/// A stray alone with a far-off player, changed by `with`, watched for a while. Shares of its time.
fn watch(seconds: f64, with: impl Fn(&mut Cat), mut each: impl FnMut(&Cat)) {
    let mut g = Game::new();
    let stray = g.first(Role::Stray);
    g.keep_only(&[stray]);
    g.w.traffic.clear();
    let home = g.w.town.blocks[g.w.cat(stray).unwrap().home].clone();
    with(g.w.cat_mut(stray).unwrap());
    g.run(seconds, |g, _| {
        // Near enough to matter, too far to meet.
        put(g.me(), home.x + 45.0, home.z);
        each(g.w.cat(stray).unwrap());
    });
}

#[test]
fn lively_cats_move_more_than_lazy_ones_and_playful_ones_play() {
    let moving = |energy: f64| {
        let mut n = 0;
        let set = |c: &mut Cat| {
            c.traits.energy = energy;
            c.traits.personality.spontaneous = 0.0;
        };
        watch(240.0, set, |c| n += u32::from(c.motion.speed > 0.2));
        n
    };
    let (lazy, lively) = (moving(0.05), moving(0.95));
    println!("ticks on the move: lazy {lazy}, lively {lively}");
    assert!(lively > lazy * 2);

    let playing = |spontaneous: f64| {
        let mut n = 0;
        let set = |c: &mut Cat| {
            c.traits.energy = 0.7;
            c.traits.personality.spontaneous = spontaneous;
        };
        watch(240.0, set, |c| {
            n += u32::from(c.mind.behaviour == Behaviour::Play)
        });
        n
    };
    assert_eq!(playing(0.0), 0);
    assert!(playing(1.0) > 200);
}

#[test]
fn a_shy_stray_slips_away_from_a_walker_and_a_bold_one_comes_to_look() {
    let gap = |grit: f64, outgoing: f64, walk: bool| {
        let mut g = Game::new();
        let stray = g.first(Role::Stray);
        g.keep_only(&[stray]);
        g.w.traffic.clear();
        put(g.me(), 0.0, -40.0);
        let s = g.w.cat_mut(stray).unwrap();
        set_grit(s, grit);
        s.traits.personality.outgoing = outgoing;
        s.traits.personality.spontaneous = 0.0;
        s.traits.energy = 0.5;
        put(s, 0.0, if walk { -34.5 } else { -33.5 });
        s.motion.yaw = PI;
        let mut nearest = f64::INFINITY;
        g.run(if walk { 3.0 } else { 40.0 }, |g, _| {
            g.p().input.steer.z = if walk { 0.8 } else { 0.0 };
            let me = g.w.cat(g.cat).unwrap();
            let s = g.w.cat(stray).unwrap();
            nearest = nearest.min(me.distance(s));
        });
        nearest
    };
    let (shy, bold) = (gap(0.05, 0.1, true), gap(0.9, 0.1, true));
    println!("walked up to within {shy:.1} m of the shy one, {bold:.1} m of the bold one");
    assert!(shy > bold + 0.5);
    let (shy, bold) = (gap(0.05, 0.1, false), gap(0.95, 1.0, false));
    println!("came within {shy:.1} m (shy) and {bold:.1} m (bold)");
    assert!(bold < 2.0 && shy > 4.0);
}

#[test]
fn rain_slows_and_weakens_only_those_who_hate_it() {
    let mut g = Game::new();
    g.keep_only(&[]);
    g.w.traffic.clear();
    put(g.me(), 0.0, -40.0);
    let mut soaked = |hates: f64| {
        g.me().traits.hates_rain = hates;
        g.me().wet = 0.0;
        let dry = (g.me().fitness(), g.me().might());
        g.run(25.0, |g, _| g.w.weather.rain = 1.0);
        assert!(g.me().wet > 0.95);
        let wet = (g.me().fitness(), g.me().might());
        (wet.0.speed / dry.0.speed, wet.1 / dry.1)
    };
    assert_eq!(soaked(0.2), (1.0, 1.0));
    let (speed, might) = soaked(1.0);
    assert!((0.75..0.9).contains(&speed) && (0.7..0.9).contains(&might));
}

#[test]
fn only_a_cat_that_hates_rain_runs_for_shelter() {
    let sheltered = |hates: f64| {
        let mut g = Game::new();
        let stray = g.first(Role::Stray);
        g.keep_only(&[stray]);
        g.w.traffic.clear();
        // In the open, with a dry spot some way off.
        let spot = g.w.town.shelters[0];
        put(g.me(), spot.x + 25.0, spot.z);
        let s = g.w.cat_mut(stray).unwrap();
        s.traits.hates_rain = hates;
        s.traits.personality.spontaneous = 0.0;
        s.traits.energy = 0.0;
        put(s, spot.x + 5.0, spot.z + 5.0);
        g.run(25.0, |g, _| g.w.weather.rain = 1.0);
        let k = g.w.index_of(stray).unwrap();
        g.w.cats[k].mind.behaviour == Behaviour::Shelter && g.w.is_sheltered(k)
    };
    assert!(sheltered(1.0));
    assert!(!sheltered(0.1));
}

// ---------------------------------------------------------------- self-care

/// Sprints on the spot in the first cell that fits, for five minutes. Returns the ticks caught.
fn caught_on(fits: impl Fn(Cover, bool) -> bool) -> u8 {
    let mut g = Game::new();
    g.keep_only(&[]);
    g.w.traffic.clear();
    let edge = g.w.town.grid.edge_x();
    let n = (edge * 4.0) as i32;
    let cells = (0..n).flat_map(|i| (0..n).map(move |j| (i, j)));
    let (x, z) = cells
        .map(|(i, j)| (f64::from(i) * 0.5 - edge, f64::from(j) * 0.5 - edge))
        .find(|&(x, z)| {
            let f = g.w.town.footing(x, z);
            fits(f.cover, f.cat_path)
                && g.w.town.collision.terrain.height(x, z) == 0.0
                && g.w.town.collision.overlap(x, z, (0.02, 1.0), 0.5).is_none()
        })
        .unwrap();
    g.run(300.0, |g, _| {
        g.p().input.steer.z = 1.0;
        let m = &mut g.me().motion;
        (m.x, m.z) = (x, z);
        g.me().hunger = 0.5;
    });
    g.me().care.all_ticks()
}

#[test]
fn ticks_wait_in_tall_grass_but_not_on_cat_paths() {
    assert!(caught_on(|c, path| c == Cover::TallGrass && !path) >= 1);
    assert_eq!(caught_on(|c, path| c.is_thick() && path), 0);
    assert_eq!(caught_on(|c, path| c == Cover::Lawn && !path), 0);
}

#[test]
fn living_well_keeps_ticks_off_and_having_them_tires() {
    let mut g = Game::new();
    let i = g.w.index_of(g.cat).unwrap();
    g.me().hunger = 0.0;
    g.me().care.coat = 1.0;
    g.p().respect = 400;
    let well = g.w.tick_risk(i);
    g.me().hunger = 1.0;
    g.me().care.coat = 0.2;
    g.p().respect = 0;
    assert!(g.w.tick_risk(i) > well * 3.0);

    let before = g.me().fitness();
    g.me().care.ticks = 4;
    let after = g.me().fitness();
    assert!(after.tiring > before.tiring && after.speed == before.speed);
}

#[test]
fn washing_removes_ticks_except_on_the_neck() {
    let mut g = Game::new();
    g.keep_only(&[]);
    g.w.traffic.clear();
    put(g.me(), 0.0, -40.0);
    g.me().care = Care {
        ticks: 2,
        neck_ticks: 1,
        coat: 0.4,
    };
    g.run(60.0, |g, _| g.p().input.groom = true);
    let care = g.me().care;
    assert_eq!((care.ticks, care.neck_ticks), (0, 1));
    assert!(care.coat > 0.5);
}

#[test]
fn friends_groom_each_other_and_grow_closer() {
    let mut g = Game::new();
    let friend = g.first(Role::Stray);
    g.keep_only(&[friend]);
    g.w.traffic.clear();
    let (clan, cat) = (g.p().clan, g.cat);
    put(g.me(), 0.0, -40.0);
    let c = g.w.cat_mut(friend).unwrap();
    c.clan = Some(clan);
    c.role = Role::Member;
    put(c, 0.6, -40.0);
    let neck = Care {
        ticks: 0,
        neck_ticks: 1,
        coat: 0.5,
    };
    c.care = neck;
    c.mind.drives.post = Some(c.motion_point());
    g.me().care = neck;
    g.run(0.2, |_, _| {});
    assert!(g.p().prompt.starts_with("Groom "), "{}", g.p().prompt);
    g.p().input.interact = true;
    g.w.step();
    g.p().input.interact = false;
    assert!(g.me().acting(Act::GroomOther));
    assert_eq!(g.me().tending, Some(friend));
    g.run(12.0, |_, _| {});
    // Its neck is clean, and it returned the favour.
    let c = g.w.cat(friend).unwrap();
    assert_eq!(c.care.neck_ticks, 0);
    assert!(c.bond_with(cat) > 0.2);
    assert_eq!(g.me().care.neck_ticks, 0);
    assert_eq!(g.deeds(), [DeedKind::PickedTicks]);
}

// ---------------------------------------------------------------- abilities

#[test]
fn slow_time_runs_out_and_recharges() {
    let mut g = Game::new();
    g.keep_only(&[]);
    g.w.traffic.clear();
    assert_eq!(g.w.pace(), 1.0);
    g.p().input.ability = true;
    g.w.step();
    assert!(g.w.pace() < 0.5);
    let mut real = 0.0;
    while g.w.pace() < 1.0 {
        real += 1.0 / 60.0 / g.w.pace();
        g.w.step();
    }
    assert!((5.5..6.5).contains(&real), "{real}");
    g.p().input.ability = true;
    g.w.step();
    assert_eq!(g.w.pace(), 1.0);
    g.run(61.0, |_, _| {});
    assert!(g.me().ability.unwrap().is_ready());
}

#[test]
fn slow_time_never_touches_other_players() {
    let mut g = Game::new();
    let stray = g.first(Role::Stray);
    g.keep_only(&[stray]);
    g.w.traffic.clear();
    let rival = g.w.add_player("Zed", "Zeds", 1, 5);
    let rival = g.w.player(rival).unwrap().cat;
    put(g.me(), 0.0, -40.0);
    put(g.w.cat_mut(rival).unwrap(), 2.0, -40.0);
    put(g.w.cat_mut(stray).unwrap(), -2.0, -40.0);
    let speed = |g: &Game, id| g.w.cat(id).unwrap().fitness().speed;
    let before = (speed(&g, rival), speed(&g, stray));
    g.p().input.ability = true;
    g.run(0.1, |_, _| {});
    assert_eq!(g.w.pace(), 1.0);
    assert_eq!(speed(&g, rival), before.0);
    assert!(speed(&g, stray) < before.1 * 0.6);
}

#[test]
fn an_unshakable_cat_stays_on_its_feet() {
    let mut g = Game::new();
    g.keep_only(&[]);
    g.w.traffic.clear();
    let cat = g.cat;
    g.w.set_ability(cat, AbilityKind::Unshakable);
    g.p().input.ability = true;
    g.w.step();
    let i = g.w.index_of(cat).unwrap();
    g.w.hurt(i, 500.0, None);
    assert!(g.me().health >= 1.0 && g.me().motion.mode != Mode::Down);
    g.run(5.2, |_, _| {});
    let i = g.w.index_of(cat).unwrap();
    g.w.hurt(i, 500.0, None);
    assert!(g.me().is_down());
}

// ---------------------------------------------------------------- saves

#[test]
fn a_save_keeps_character_and_older_ones_still_load() {
    let mut g = Game::new();
    let cat = g.cat;
    g.w.set_ability(cat, AbilityKind::Unshakable);
    g.me().traits.hates_rain = 0.93;
    g.me().care.neck_ticks = 2;
    let (stray, clan) = (g.first(Role::Stray), g.p().clan);
    let s = g.w.cat_mut(stray).unwrap();
    (s.clan, s.role) = (Some(clan), Role::Member);
    let text = g.w.save(g.player).unwrap().to_json();
    let load = |text: &str| {
        let save = Save::from_json(text).unwrap();
        let mut w = World::new(save.seed);
        let p = w.add_saved_player(&save);
        w.cat(w.player(p).unwrap().cat).unwrap().clone()
    };
    let back = load(&text);
    assert_eq!(back.traits, g.me().traits);
    assert_eq!(back.care.neck_ticks, 2);
    assert_eq!(back.ability.unwrap().kind, AbilityKind::Unshakable);

    // As written before any of this existed.
    let mut old: serde_json::Value = serde_json::from_str(&text).unwrap();
    for field in ["traits", "care", "ability"] {
        old.as_object_mut().unwrap().remove(field).unwrap();
    }
    let friend = old["cats"][0].as_object_mut().unwrap();
    friend.remove("care").unwrap();
    friend.remove("bond").unwrap();
    let traits = friend["traits"].as_object_mut().unwrap();
    traits.remove("energy").unwrap();
    traits.remove("hates_rain").unwrap();
    let back = load(&old.to_string());
    assert_eq!(back.care, Care::default());
    assert_eq!(back.ability.unwrap().kind, AbilityKind::SlowTime);
    assert!(
        dist(
            back.motion.x,
            back.motion.z,
            g.me().motion.x,
            g.me().motion.z
        ) < 0.5
    );
}
