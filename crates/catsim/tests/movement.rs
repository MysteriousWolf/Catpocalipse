use catsim::collision::{Collision, Material};
use catsim::math::{cos, dist, heading, hypot, sin};
use catsim::movement::{Fitness, Mode, Motion, MoveEvent, Steer, TICK, step};
use catsim::species::Species;
use catsim::town::{ItemType, Town};

const NORTH: Steer = Steer {
    x: 0.0,
    z: 1.0,
    sprint: false,
    crouch: false,
    jump: false,
};
const STILL: Steer = Steer {
    x: 0.0,
    z: 0.0,
    sprint: false,
    crouch: false,
    jump: false,
};

fn run_until(
    world: &Collision,
    m: &mut Motion,
    steer: Steer,
    seconds: f64,
    done: impl Fn(&Motion) -> bool,
) -> Vec<MoveEvent> {
    let mut events = Vec::new();
    let body = &Species::Cat.data().body;
    for _ in 0..(seconds / TICK).ceil() as u32 {
        step(m, &steer, world, body, Fitness::default(), &mut events);
        if done(m) {
            break;
        }
    }
    events
}
fn run(world: &Collision, m: &mut Motion, steer: Steer, seconds: f64) -> Vec<MoveEvent> {
    run_until(world, m, steer, seconds, |_| false)
}
fn cat() -> Motion {
    Motion::new(0.0, 0.0, 0.0, 0.0)
}
fn grabbed(events: &[MoveEvent]) -> bool {
    events.contains(&MoveEvent::Grab)
}
fn wall(height: f64, material: Material) -> Collision {
    let mut world = Collision::default();
    world.add_box(0.0, 1.2, (1.0, 0.5), (0.0, height), material);
    world
}

#[test]
fn trots_and_sprints_at_feline_speeds() {
    let (world, mut m) = (Collision::default(), cat());
    run(&world, &mut m, NORTH, 1.5);
    assert!((m.speed - 2.1).abs() < 0.05);
    run(
        &world,
        &mut m,
        Steer {
            sprint: true,
            ..NORTH
        },
        1.5,
    );
    assert!(m.speed > 7.8);
}

#[test]
fn never_tunnels_through_a_thin_wall_at_a_sprint() {
    let mut world = Collision::default();
    world.add_box(0.0, 5.0, (4.0, 0.03), (0.0, 3.0), Material::Metal);
    let mut m = cat();
    run(
        &world,
        &mut m,
        Steer {
            sprint: true,
            ..NORTH
        },
        4.0,
    );
    assert!(m.z < 5.0);
}

#[test]
fn leaps_onto_a_fence_and_balances_there() {
    let mut world = Collision::default();
    world.add_box(0.0, 1.4, (3.0, 0.035), (0.0, 1.75), Material::Wood);
    let mut m = cat();
    run(
        &world,
        &mut m,
        Steer {
            jump: true,
            ..STILL
        },
        0.5,
    );
    run(&world, &mut m, STILL, 1.2);
    assert_eq!(m.mode, Mode::Ground);
    assert!((m.y - 1.75).abs() < 0.005);
    run(&world, &mut m, Steer { x: 1.0, ..STILL }, 0.8);
    assert!((m.y - 1.75).abs() < 0.005 && m.x > 0.5);
}

#[test]
fn climbs_timber_and_hauls_over_the_top() {
    let (world, mut m) = (wall(4.0, Material::Wood), cat());
    run(
        &world,
        &mut m,
        Steer {
            jump: true,
            ..NORTH
        },
        0.12,
    );
    let events = run_until(&world, &mut m, NORTH, 6.0, |m| m.on_ground() && m.y > 3.9);
    assert!(grabbed(&events));
    assert!((m.y - 4.0).abs() < 0.05);
}

#[test]
fn cannot_climb_metal() {
    let (world, mut m) = (wall(4.0, Material::Metal), cat());
    run(
        &world,
        &mut m,
        Steer {
            jump: true,
            ..NORTH
        },
        0.12,
    );
    assert!(!grabbed(&run(&world, &mut m, NORTH, 2.0)));
}

#[test]
fn slips_off_brick_once_winded() {
    let (world, mut m) = (wall(9.0, Material::Brick), cat());
    run(
        &world,
        &mut m,
        Steer {
            jump: true,
            ..NORTH
        },
        0.12,
    );
    assert!(run(&world, &mut m, NORTH, 5.0).contains(&MoveEvent::Slip));
}

#[test]
fn rights_itself_in_the_air_when_there_is_height_to_do_it() {
    let world = Collision::default();
    let landing_roll = |height: f64| {
        let mut m = Motion {
            y: height,
            mode: Mode::Air,
            roll: 3.0,
            ..cat()
        };
        let events = run(&world, &mut m, STILL, 2.0);
        events.iter().find_map(|e| {
            if let MoveEvent::Land { roll, .. } = e {
                Some(*roll)
            } else {
                None
            }
        })
    };
    assert_eq!(landing_roll(3.0), Some(0.0));
    assert!(landing_roll(0.35).unwrap() > 0.5);
}

#[test]
fn fits_under_a_car_only_when_crouched() {
    let mut world = Collision::default();
    world.add_box(0.0, 2.0, (1.0, 1.0), (0.2, 1.2), Material::Metal);
    let mut m = cat();
    run(&world, &mut m, NORTH, 2.0);
    assert!(m.z < 1.0);
    run(
        &world,
        &mut m,
        Steer {
            crouch: true,
            ..NORTH
        },
        3.0,
    );
    assert!(m.z > 1.3);
}

/// A run through the real town, to notice any change in how cats move. It matched the TypeScript game to
/// six decimals until hops onto something right in front of the cat were fixed; this is the end point since.
#[test]
fn moves_exactly_as_before() {
    let town = Town::first(9);
    let body = &Species::Cat.data().body;
    let mut m = Motion::new(10.0, 0.0, 10.0, 0.0);
    let mut events = Vec::new();
    for k in 0..3000 {
        let t = f64::from(k);
        let steer = Steer {
            x: sin(t / 50.0),
            z: cos(t / 70.0),
            sprint: k % 200 > 100,
            crouch: false,
            jump: k % 90 > 70,
        };
        step(
            &mut m,
            &steer,
            &town.collision,
            body,
            Fitness::default(),
            &mut events,
        );
    }
    let now = [m.x, m.y, m.z, m.yaw, m.speed, m.stamina];
    println!("{now:?}");
    let expected = [
        6.892657786964943,
        0.998236111111111,
        0.5856863252736426,
        1.3022091348117733,
        2.402242479360413,
        0.0145,
    ];
    for (value, golden) in now.into_iter().zip(expected) {
        assert!((value - golden).abs() < 1e-6, "{value} is not {golden}");
    }
}

#[test]
fn every_house_has_a_climbable_way_onto_its_roof() {
    let town = Town::first(9);
    for house in town.items.iter().filter(|i| i.kind == ItemType::House) {
        let pipes = town.items.iter().filter(|i| i.kind == ItemType::Drainpipe);
        let far = |p: &&catsim::town::Item| dist(p.x, p.z, house.x, house.z);
        let pipe = pipes.min_by(|a, b| far(a).total_cmp(&far(b))).unwrap();
        let (s, c) = heading(house.yaw);
        let mut m = Motion::new(
            pipe.x + s * 0.35,
            0.0,
            pipe.z + c * 0.35,
            house.yaw + catsim::math::PI,
        );
        let up = Steer {
            x: -s,
            z: -c,
            ..STILL
        };
        run(&town.collision, &mut m, Steer { jump: true, ..up }, 0.1);
        run_until(&town.collision, &mut m, up, 9.0, |m| {
            m.on_ground() && m.y > house.h - 0.1
        });
        assert!(
            m.y > house.h - 0.1,
            "house {} at {:?}",
            house.id,
            (m.y, hypot(m.vx, m.vz))
        );
    }
}

#[test]
fn gets_over_thin_fences_instead_of_bouncing_on_the_edge() {
    let away = |x: f64, z: f64| hypot(x, z);
    for height in [0.7, 0.95, 1.3, 1.75, 2.1] {
        for angle in [0.0, 0.3, 0.6] {
            let mut world = Collision::default();
            world.add_box(0.0, 1.2, (3.0, 0.035), (0.0, height), Material::Wood);
            let mut m = cat();
            let steer = |jump| Steer {
                x: sin(angle),
                z: cos(angle),
                sprint: true,
                crouch: false,
                jump,
            };
            let mut mantles = 0;
            for charge in [0.3, 1.5] {
                let mut events = run(&world, &mut m, steer(true), charge);
                events.extend(run(&world, &mut m, steer(false), 1.5));
                mantles += events.iter().filter(|e| **e == MoveEvent::Mantle).count();
            }
            assert!(
                m.z > 1.5,
                "{height} m at {angle}: still at {:.2} after {:.1} m",
                m.z,
                away(m.x, m.z)
            );
            assert!(
                mantles <= 2,
                "{height} m at {angle}: hauled itself up {mantles} times"
            );
        }
    }
}

#[test]
fn hops_onto_a_hedge_from_right_in_front_of_it() {
    for gap in [0.1, 0.12, 0.2, 0.5] {
        let world = wall(0.95, Material::Leaf);
        let mut m = cat();
        m.z = 0.7 - gap;
        let ahead = Steer {
            z: 1.0,
            ..Steer::default()
        };
        run(
            &world,
            &mut m,
            Steer {
                jump: true,
                ..ahead
            },
            0.5,
        );
        run_until(&world, &mut m, ahead, 1.2, |m| m.on_ground() && m.y > 0.9);
        assert!(m.y > 0.9, "from {gap} m away: {:?}", (m.z, m.y));
    }
}
