//! Weather, food lying about, and things that break.

use super::{GameEvent, World};
use crate::cat::Food;
use crate::math::{Rng, dist2, heading};
use crate::movement::TICK;
use crate::town::ItemType;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize)]
pub struct Weather {
    /// 0 dry, 1 pouring.
    pub rain: f64,
    raining: bool,
    /// Seconds until it turns.
    changes_in: f64,
}

impl Default for Weather {
    fn default() -> Self {
        Self {
            rain: 0.0,
            raining: false,
            changes_in: 260.0,
        }
    }
}

impl Weather {
    /// The rain has turned, and what still falls is the end of it.
    pub fn is_easing(&self) -> bool {
        !self.raining
    }
    pub(super) fn step(&mut self, rng: &mut Rng) {
        self.changes_in -= TICK;
        if self.changes_in < 0.0 {
            self.raining = self.rain <= 0.5;
            self.changes_in = if self.raining {
                rng.range(70.0, 160.0)
            } else {
                rng.range(300.0, 600.0)
            };
        }
        let change = if self.raining { 0.08 } else { -0.05 };
        self.rain = (self.rain + change * TICK).clamp(0.0, 1.0);
    }
}

/// Food on the ground.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Loot {
    pub id: u32,
    pub kind: Food,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// Seconds until it is gone.
    pub left: f64,
}

/// Something broken, and the seconds until it may be put back.
#[derive(Clone, Copy, Debug, Serialize)]
pub(super) struct Broken {
    item: u32,
    left: f64,
}

impl World {
    pub(super) fn drop_food(&mut self, kind: Food, x: f64, y: f64, z: f64) {
        let id = self.new_id();
        let y = self.town.collision.ground(x, z, y + 0.3).y;
        self.loot.push(Loot {
            id,
            kind,
            x,
            y,
            z,
            left: 150.0,
        });
    }

    /// Breaks an item, or tips it over, in a direction. Does nothing if it is broken already.
    pub fn smash(&mut self, item: u32, (dx, dz): (f64, f64), v: f64) {
        let it = &self.town.items[item as usize];
        if it.broken {
            return;
        }
        let (x, y, z, h) = (it.x, it.y, it.z, it.h);
        let half = it.w.max(it.d) / 2.0;
        let tip = it.kind == ItemType::Bin;
        self.town.set_broken(item, true);
        self.broken.push(Broken { item, left: 420.0 });
        self.events.push(GameEvent::Break {
            item,
            dx,
            dz,
            v,
            tip,
        });
        for p in 0..self.players.len() {
            if self
                .cat(self.players[p].cat)
                .is_some_and(|c| c.distance_to(x, z) < 3.0)
            {
                self.players[p].stats.broken += 1;
            }
        }
        if tip {
            for far in [0.7, 1.0] {
                let kind = if self.rng.chance(0.4) {
                    Food::Fish
                } else {
                    Food::Scraps
                };
                let fx = x + dx * far + self.rng.range(-0.2, 0.2);
                let fz = z + dz * far + self.rng.range(-0.2, 0.2);
                self.drop_food(kind, fx, y + 0.05, fz);
            }
        }
        // Anything resting on it goes too.
        let town = &self.town;
        let rests_on_it = |id: &u32| {
            let o = &town.items[*id as usize];
            !o.broken && (o.y - y - h).abs() < 0.08 && o.kind.breaks_at().is_some()
        };
        let above: Vec<u32> = town
            .collision
            .near(x, z, half)
            .map(|s| s.item)
            .filter(rests_on_it)
            .collect();
        for id in above {
            self.smash(id, (dx, dz), v * 0.7);
        }
        for i in 0..self.cats.len() {
            let c = &self.cats[i];
            if c.is_stray() && dist2(c.motion.x, c.motion.z, x, z) < 25.0 {
                self.spook(i, (x, z), 0.25);
            }
        }
    }

    /// Running into something: it may give way.
    pub(super) fn bump(&mut self, i: usize, shape: u32, speed: f64) {
        let item = self.town.item_of(shape);
        let Some(limit) = item.kind.breaks_at() else {
            return;
        };
        let (id, toughness) = (item.id, 0.75 + item.seed * 0.5);
        if speed * self.cats[i].scale > limit * toughness {
            self.smash(id, heading(self.cats[i].motion.yaw), speed);
            self.cats[i].motion.speed *= 0.6;
            if limit > 5.0 {
                self.hurt(i, 4.0, None);
            }
        }
    }

    /// Landing: on something fragile, or too hard for the cat.
    pub(super) fn land(&mut self, i: usize, speed: f64, roll: f64, shape: Option<u32>) {
        self.sound(super::SoundKind::Land, i, speed);
        if let Some(item) = shape.map(|s| self.town.item_of(s))
            && let Some(limit) = item.kind.breaks_at()
            && limit < 4.0
            && speed > limit * 1.25
        {
            self.smash(item.id, heading(self.cats[i].motion.yaw), speed * 0.6);
        }
        self.cats[i].pouncing = false;
        self.fall_damage(i, speed, roll > 1.1);
    }

    /// Leaping off something light knocks it over.
    pub(super) fn kick_over(&mut self, i: usize) {
        let from = self.cats[i].last_pose;
        let under = self
            .town
            .collision
            .ground(from.x, from.z, from.y + 0.05)
            .shape;
        if let Some(item) = under.map(|s| self.town.item_of(s))
            && item.kind.is_light()
        {
            let (dx, dz) = heading(self.cats[i].motion.yaw);
            self.smash(item.id, (-dx, -dz), 1.5);
        }
    }

    /// Puts broken things back once nobody is around to see it.
    pub(super) fn repair(&mut self, seconds: f64) {
        let mut broken = std::mem::take(&mut self.broken);
        broken.retain_mut(|b| {
            b.left -= seconds;
            let it = &self.town.items[b.item as usize];
            if b.left >= 0.0 || self.player_within(it.x, it.z, 45.0) {
                return true;
            }
            self.town.set_broken(b.item, false);
            self.events.push(GameEvent::Restore { item: b.item });
            false
        });
        self.broken = broken;
    }
}
