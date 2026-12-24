//! A world with one player in it, and shorthand to move things about.
#![allow(dead_code)]

use catsim::World;
use catsim::cat::{Cat, Role};
use catsim::deeds::DeedKind;
use catsim::movement::Mode;
use catsim::world::Player;

pub struct Game {
    pub w: World,
    pub player: u32,
    pub cat: u32,
}

impl Game {
    pub fn new() -> Self {
        let mut w = World::new(9);
        let player = w.add_player("Tester", "Testers", 0xffaa00, 3);
        let cat = w.player(player).unwrap().cat;
        Self { w, player, cat }
    }
    pub fn p(&mut self) -> &mut Player {
        self.w.player_mut(self.player).unwrap()
    }
    pub fn me(&mut self) -> &mut Cat {
        self.w.cat_mut(self.cat).unwrap()
    }
    pub fn keep_only(&mut self, others: &[u32]) {
        let me = self.cat;
        self.w.cats.retain(|c| c.id == me || others.contains(&c.id));
    }
    pub fn first(&self, role: Role) -> u32 {
        self.w.cats.iter().find(|c| c.role == role).unwrap().id
    }
    /// Runs the world, calling `each` before every tick with its number.
    pub fn run(&mut self, seconds: f64, mut each: impl FnMut(&mut Self, u32)) {
        for k in 0..(seconds * 60.0).ceil() as u32 {
            each(self, k);
            self.w.step();
        }
    }
    pub fn mark(&mut self, block: usize, post: usize, seconds: f64) {
        let q = self.w.town.blocks[block].posts[post];
        put(self.me(), q.x + 0.35, q.z);
        self.run(seconds, |g, _| {
            g.me().health = 100.0;
            g.p().input.interact = true;
        });
        self.p().input.interact = false;
        self.run(0.1, |_, _| {});
    }
    pub fn deeds(&mut self) -> Vec<DeedKind> {
        self.p().deeds.deeds.iter().map(|d| d.kind).collect()
    }
}

pub fn put(c: &mut Cat, x: f64, z: f64) {
    let m = &mut c.motion;
    (m.x, m.y, m.z) = (x, 0.0, z);
    (m.vx, m.vy, m.vz, m.speed) = (0.0, 0.0, 0.0, 0.0);
    m.mode = Mode::Ground;
}
