use catsim::World;
use catsim::math::{cos, sin};
use catsim::world::Order;

/// Presses the buttons of a restless player for tick `k`.
pub fn press(world: &mut World, player: u32, k: u32) {
    let t = f64::from(k);
    let a = sin(t / 400.0) * 3.0 + t / 900.0;
    if k.is_multiple_of(3000) {
        world.order(
            player,
            [Order::Follow, Order::Hold, Order::Attack][(k / 3000 % 3) as usize],
        );
    }
    let input = &mut world.player_mut(player).expect("the player stays").input;
    input.steer.x = sin(a);
    input.steer.z = cos(a);
    input.steer.sprint = k % 500 > 260;
    input.steer.jump = k % 110 > 90;
    input.interact = k % 300 > 220;
    input.attack = k.is_multiple_of(45);
    input.blink = k % 400 == 10;
    input.ability = k % 5000 == 40;
    input.groom = k % 700 == 330;
}

/// A new world after `ticks` of that.
pub fn play(seed: u32, ticks: u32) -> World {
    let mut world = World::new(seed);
    let player = world.add_player("Tester", "Testers", 0xffaa00, 3);
    for k in 1..=ticks {
        press(&mut world, player, k);
        world.step();
        world.events.clear();
    }
    world
}
