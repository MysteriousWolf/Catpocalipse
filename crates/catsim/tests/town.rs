use catsim::collision::Pond;
use catsim::math::{PI, Point, dist, heading};
use catsim::movement::{Fitness, Motion, Steer, step};
use catsim::species::Species;
use catsim::town::{BlockKind, BlockPlan, Cover, District, Grid, ItemType, Town, TownPlan};

#[test]
fn a_seed_always_gives_the_town_the_original_game_had() {
    let town = Town::first(9);
    // Recorded from the TypeScript generator, whose output for seeds 1, 9 and 77 matched to nine decimals.
    assert_eq!(town.items.len(), ITEMS);
    // Every hole in a hedge splits one shape into three.
    let holes = town.items.iter().filter(|i| !i.holes.is_empty()).count();
    assert_eq!(town.collision.shapes.len(), SHAPES + holes * 2);
    let last = town.items.last().unwrap();
    assert_eq!(last.kind, ItemType::Car);
    assert!((last.seed - LAST_SEED).abs() < 1e-9);
}
const ITEMS: usize = 2892;
const SHAPES: usize = 3416;
const LAST_SEED: f64 = 0.481662504;

#[test]
fn every_block_has_posts_and_a_den_a_cat_can_reach() {
    let mut town = Town::first(9);
    for block in town.blocks.clone() {
        for post in block.posts {
            let route = town.nav.path(block.den, post, 20_000);
            assert!(route.is_some(), "{} has a post out of reach", block.name);
        }
    }
}

#[test]
fn ground_cover_tells_roads_gardens_and_bushes_apart() {
    let town = Town::first(9);
    let grid = town.grid;
    assert_eq!(town.footing(-grid.edge_x(), 0.0).cover, Cover::Road);
    let bush = town
        .items
        .iter()
        .find(|i| i.kind == ItemType::Bush)
        .unwrap();
    assert_eq!(town.footing(bush.x, bush.z).cover, Cover::Bush);
    let pond = town
        .items
        .iter()
        .find(|i| i.kind == ItemType::Pond)
        .unwrap();
    assert_eq!(town.footing(pond.x, pond.z).cover, Cover::Water);

    let mut counts = std::collections::BTreeMap::new();
    let mut thick_paths = 0;
    for i in 0..400 {
        for j in 0..400 {
            let f = town.footing(f64::from(i) * 0.55 - 110.0, f64::from(j) * 0.55 - 110.0);
            *counts.entry(format!("{:?}", f.cover)).or_insert(0) += 1;
            thick_paths += u32::from(f.cat_path && f.cover.is_thick());
        }
    }
    println!("{counts:?}, paths through thick growth: {thick_paths}");
    assert!(counts["TallGrass"] > 1000 && counts["Lawn"] > 10_000);
    assert!(thick_paths > 100);
}

#[test]
fn cat_paths_are_marked_where_they_run() {
    let town = Town::first(9);
    assert!(town.cat_paths.len() > town.blocks.len() * 4);
    let off_road = |p: &&Point| town.grid.road_distance(p.x, p.z) > 6.0;
    for p in town.cat_paths.iter().flatten().filter(off_road) {
        let f = town.footing(p.x, p.z);
        assert!(f.cat_path || f.cover == Cover::Water, "no path at {p:?}");
    }
}

#[test]
fn a_plan_can_describe_another_city() {
    let kinds = [
        BlockKind::Park,
        BlockKind::Homes,
        BlockKind::Shops,
        BlockKind::Homes,
        BlockKind::Flats,
        BlockKind::Allotments,
    ];
    let blocks = kinds.iter().enumerate().map(|(k, &kind)| BlockPlan {
        column: k % 3,
        row: k / 3,
        kind,
        name: format!("Block {k}"),
    });
    let district = District {
        name: "Seaside".into(),
        mood: "seaside".into(),
        clan: None,
        blocks: blocks.collect(),
    };
    let mut plan = TownPlan {
        grid: Grid {
            columns: 3,
            rows: 2,
        },
        districts: vec![district],
        start_block: 1,
        strays: vec![0, 2],
    };
    let town = Town::build(&plan, 5);
    assert_eq!(town.blocks.len(), 6);
    assert_eq!(town.district_at(0.0, 10.0).unwrap().mood, "seaside");
    let far = town
        .items
        .iter()
        .map(|i| dist(i.x, i.z, 0.0, 0.0))
        .fold(0.0, f64::max);
    assert!(far < 110.0);

    // It is a playable world too, with traffic that stays on its smaller grid.
    let mut world = catsim::World::with_plan(plan.clone(), 5);
    world.add_player("A", "B", 0, 1);
    for _ in 0..3600 {
        world.step();
    }
    for car in &world.traffic {
        assert!(
            town.grid.road_distance(car.x, car.z) < 2.5,
            "{car:?} left the road"
        );
        assert!(car.x.abs() < town.grid.limit_x() && car.z.abs() < town.grid.limit_z());
    }

    plan.districts[0].blocks.pop();
    assert!(plan.layout().is_err());
}

#[test]
fn cats_walk_through_holes_in_hedges() {
    let town = Town::first(9);
    let open: Vec<_> = town.items.iter().filter(|i| !i.holes.is_empty()).collect();
    assert!(open.len() > 10, "only {} hedges have a hole", open.len());
    let body = &Species::Cat.data().body;
    for hedge in &open {
        let (s, c) = heading(hedge.yaw);
        let hole = hedge.holes[0];
        // Its own +X and +Z in the world.
        let at = |x: f64, z: f64| (hedge.x + x * c + z * s, hedge.z - x * s + z * c);
        let (x, z) = at(hole.x, -0.65);
        if town.collision.overlap(x, z, (0.05, 0.3), 0.12).is_some() {
            continue;
        }
        let mut m = Motion::new(x, 0.0, z, hedge.yaw);
        let steer = Steer {
            x: s * 0.6,
            z: c * 0.6,
            ..Steer::default()
        };
        for _ in 0..75 {
            step(
                &mut m,
                &steer,
                &town.collision,
                body,
                Fitness::default(),
                &mut Vec::new(),
            );
        }
        let through = (m.x - hedge.x) * s + (m.z - hedge.z) * c;
        assert!(through > 0.35, "stuck in hedge {} at {through}", hedge.id);
        assert!(m.y < 0.2, "jumped it instead");
    }
}

#[test]
fn a_cat_swims_the_pond_slowly_and_comes_out_the_other_side() {
    let town = Town::first(9);
    let pond = town
        .items
        .iter()
        .find(|i| i.kind == ItemType::Pond)
        .unwrap();
    let ground = &town.collision.terrain;
    assert!(ground.floor(pond.x, pond.z) < Pond::SURFACE - 0.1);
    assert_eq!(ground.wading(pond.x, pond.z), 1.0);
    let shore = pond.x - pond.w / 2.0 - 0.5;
    assert_eq!(ground.wading(shore, pond.z), 0.0);
    let cross = |z: f64| {
        let mut m = Motion::new(shore, 0.0, z, PI / 2.0);
        let steer = Steer {
            x: 1.0,
            ..Steer::default()
        };
        let mut ticks = 0;
        while m.x < pond.x + pond.w / 2.0 + 0.5 && ticks < 3000 {
            step(
                &mut m,
                &steer,
                &town.collision,
                &Species::Cat.data().body,
                Fitness::default(),
                &mut Vec::new(),
            );
            ticks += 1;
        }
        assert!(m.y > -0.05, "still in the water");
        ticks
    };
    let (wet, dry) = (cross(pond.z), cross(pond.z + pond.d / 2.0 + 0.6));
    assert!(
        wet > dry * 3 / 2,
        "{wet} ticks through water, {dry} beside it"
    );
}
