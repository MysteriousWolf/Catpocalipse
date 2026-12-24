//! The interact button: eat, give, pick up, steal, greet and mark, whichever comes first.

use super::{SoundKind, Tone, World};
use crate::cat::{Act, Food, Role};
use crate::deeds::DeedKind;
use crate::math::{Point, dist};
use crate::movement::TICK;
use crate::scent::{Message, PostId};
use crate::town::ItemType;

/// The interact button of one player this tick.
#[derive(Clone, Copy)]
struct Button {
    held: bool,
    /// Pressed just now.
    tapped: bool,
}

/// Seconds until an emptied food spot has something again.
const RESTOCK: f64 = 75.0;

impl World {
    pub(super) fn interact(&mut self, p: usize, i: usize, held: bool) {
        let cat = &self.cats[i];
        let free = cat.action.is_none() || cat.acting(Act::Mark) || cat.acting(Act::Eat);
        if !free || !cat.motion.on_ground() {
            self.players[p].mark = 0.0;
            return;
        }
        let player = &mut self.players[p];
        let button = Button {
            held,
            tapped: held && !player.interact_was_down,
        };
        player.interact_was_down = held;
        let handled = self.offer_next_line(p, button.tapped)
            || self.offer_story(p, i, button.tapped)
            || self.offer_food_to_partner(p, i, button.tapped)
            || self.offer_carried(p, i, button)
            || self.offer_loot(p, i, button)
            || self.offer_food_spot(p, i, button)
            || self.offer_greeting(p, i, button)
            || self.offer_post(p, i, button)
            || self.offer_grooming_to_friend(p, i, button);
        if !handled {
            self.stop_marking(p, i);
        }
    }

    pub(super) fn prompt(&mut self, p: usize, text: impl Into<String>) {
        self.players[p].prompt = text.into();
    }

    /// Give what you carry to a stray, or eat it.
    fn offer_carried(&mut self, p: usize, i: usize, button: Button) -> bool {
        let Some(food) = self.cats[i].carry else {
            return false;
        };
        if let Some(o) = self.nearest_stray(i, 1.3) {
            let name = self.cats[o].name.clone();
            self.prompt(p, format!("Give the {} to {name}", food.name()));
            if button.tapped {
                self.cats[i].carry = None;
                self.cats[o].carry = None;
                self.cats[o].begin(Act::Eat, 2.4);
                self.sound(SoundKind::Eat, o, 1.0);
                self.log_deed(p, DeedKind::FedStray, self.cats[o].motion_point(), &name);
                let text = format!("{name} takes the {}. That helps.", food.name());
                self.toast(self.players[p].id, text, Tone::Good);
                self.gain_trust(p, o, 45.0);
            }
            return true;
        }
        self.prompt(p, format!("Eat the {}", food.name()));
        if button.held && !self.cats[i].acting(Act::Eat) {
            self.cats[i].begin(Act::Eat, 1.9);
            self.sound(SoundKind::Eat, i, 1.0);
        }
        if self.cats[i]
            .action
            .is_some_and(|a| a.kind == Act::Eat && a.progress > 0.9)
        {
            self.feed(p, i, food);
            self.cats[i].carry = None;
            self.cats[i].action = None;
        }
        true
    }

    fn feed(&mut self, p: usize, i: usize, food: Food) {
        let cat = &mut self.cats[i];
        cat.hunger = (cat.hunger - food.filling()).max(0.0);
        cat.health = (cat.health + food.filling() * 45.0).min(100.0);
        self.players[p].stats.eaten += 1;
    }

    fn nearest_stray(&self, i: usize, r: f64) -> Option<usize> {
        let me = &self.cats[i];
        let near = |o: &crate::cat::Cat| {
            let level = o.motion.on_ground() && (o.motion.y - me.motion.y).abs() < 0.6;
            (o.role == Role::Stray && o.is_stray() && level)
                .then(|| o.distance(me))
                .filter(|&d| d < r)
        };
        let strays = self
            .cats
            .iter()
            .enumerate()
            .filter_map(|(k, o)| near(o).map(|d| (k, d)));
        strays.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(k, _)| k)
    }

    fn offer_loot(&mut self, p: usize, i: usize, button: Button) -> bool {
        let m = &self.cats[i].motion;
        let in_reach = self
            .loot
            .iter()
            .enumerate()
            .filter(|(_, l)| (l.y - m.y).abs() < 0.4);
        let in_reach = in_reach
            .map(|(k, l)| (k, dist(l.x, l.z, m.x, m.z)))
            .filter(|l| l.1 < 0.55);
        let Some((k, _)) = in_reach.min_by(|a, b| a.1.total_cmp(&b.1)) else {
            return false;
        };
        self.prompt(p, format!("Pick up the {}", self.loot[k].kind.name()));
        if button.tapped {
            self.cats[i].carry = Some(self.loot.remove(k).kind);
        }
        true
    }

    /// Dumpsters, fish stalls and other cats' bowls.
    fn offer_food_spot(&mut self, p: usize, i: usize, button: Button) -> bool {
        let m = &self.cats[i].motion;
        let spot = self.town.food.iter().find(|f| {
            let it = &self.town.items[f.item as usize];
            let stocked = self.restock.get(&f.item).is_none_or(|&t| t <= self.tick);
            let in_reach = dist(f.x, f.z, m.x, m.z) < 1.25 && m.y < it.y + it.h + 0.3;
            !it.broken && it.kind != ItemType::Bin && in_reach && stocked
        });
        let Some(item) = spot.map(|f| f.item) else {
            return false;
        };
        let kind = self.town.items[item as usize].kind;
        self.prompt(
            p,
            match kind {
                ItemType::Stall => "Steal a fish",
                ItemType::Bowl => "Eat someone else’s dinner",
                _ => "Root through the dumpster",
            },
        );
        if !button.tapped {
            return true;
        }
        self.restock
            .insert(item, self.tick + (RESTOCK / TICK).round() as u64);
        let at = self.cats[i].motion_point();
        match kind {
            ItemType::Bowl => {
                self.feed(p, i, Food::Scraps);
                self.cats[i].begin(Act::Eat, 1.4);
                self.log_deed(p, DeedKind::AteSomeonesDinner, at, "bowl");
            }
            ItemType::Stall => {
                self.cats[i].carry = Some(Food::Fish);
                self.log_deed(p, DeedKind::StoleFish, at, "stall");
            }
            _ => self.cats[i].carry = Some(Food::Scraps),
        }
        true
    }

    /// Head-bump a stray that trusts you. False when there is none.
    fn offer_greeting(&mut self, p: usize, i: usize, button: Button) -> bool {
        let Some(o) = self.nearest_stray(i, 1.3) else {
            return false;
        };
        if self.cats[o].trust_in(self.players[p].id) < 55.0 {
            return false;
        }
        if self.cats[o].care.all_ticks() > 0 {
            self.prompt(p, format!("Pick the ticks off {}", self.cats[o].name));
            if button.tapped {
                self.begin_grooming(i, o);
            }
            return true;
        }
        self.prompt(p, format!("Head-bump {}", self.cats[o].name));
        if button.tapped {
            self.cats[i].begin(Act::Rub, 1.2);
            self.cats[o].begin(Act::Rub, 1.2);
            self.sound(SoundKind::Purr, i, 1.0);
            self.leave_scent(i, Message::Friendship, None);
            self.gain_trust(p, o, 25.0);
        }
        true
    }

    /// Groom a cat of your clan that sits next to you. False when there is none.
    fn offer_grooming_to_friend(&mut self, p: usize, i: usize, button: Button) -> bool {
        let me = &self.cats[i];
        let calm = me.look.is_none() && me.motion.speed < 0.5;
        let near = self.cats.iter().enumerate().filter(|(k, o)| {
            let level = o.motion.on_ground() && (o.motion.y - me.motion.y).abs() < 0.4;
            *k != i && o.clan == me.clan && !o.is_down() && level && o.motion.speed < 0.5
        });
        let near = near
            .map(|(k, o)| (k, o.distance(me)))
            .filter(|n| calm && n.1 < 1.1);
        let Some((o, _)) = near.min_by(|a, b| a.1.total_cmp(&b.1)) else {
            return false;
        };
        let (name, ticks) = (&self.cats[o].name, self.cats[o].care.all_ticks());
        let text = match ticks {
            0 => format!("Groom {name}"),
            1 => format!("Groom {name} (has a tick)"),
            n => format!("Groom {name} (has {n} ticks)"),
        };
        self.prompt(p, text);
        if button.tapped {
            self.begin_grooming(i, o);
        }
        true
    }

    /// Mark a scent post. False when none is in reach.
    fn offer_post(&mut self, p: usize, i: usize, button: Button) -> bool {
        let Point { x, z } = self.cats[i].motion_point();
        let Some(block) = self.town.grid.block_at(x, z) else {
            return false;
        };
        let posts = &self.town.blocks[block].posts;
        let in_reach = |q: &Point| dist(q.x, q.z, x, z) <= 0.75 && self.cats[i].motion.y <= 1.0;
        let Some(post) = posts.iter().position(in_reach) else {
            return false;
        };
        let clan = self.players[p].clan;
        if self.cats[i].clan != Some(clan) {
            return false;
        }
        let owner = self.turf[block].owner;
        let at_war = self.wars.iter().any(|w| w.block == block);
        let post = PostId { block, post };
        let already = if at_war {
            Some("Win the fight first")
        } else if owner == Some(clan) {
            Some("Your scent is fresh here")
        } else if owner.is_none()
            && self
                .scents
                .on_post(post)
                .is_some_and(|s| s.clan == Some(clan))
        {
            Some("Marked. Find the other posts")
        } else {
            None
        };
        if let Some(text) = already {
            self.prompt(p, text);
            return true;
        }
        let text = match owner {
            Some(rival) => format!("Mark over the {}: this means war", self.clan_name(rival)),
            None => "Hold to mark this post".into(),
        };
        self.prompt(p, text);
        if !button.held {
            self.stop_marking(p, i);
            return true;
        }
        if !self.cats[i].acting(Act::Mark) {
            self.cats[i].begin(Act::Mark, 1.8);
            self.sound(SoundKind::Mark, i, 1.0);
        }
        self.players[p].mark += TICK / 1.7;
        if self.players[p].mark >= 1.0 {
            self.stop_marking(p, i);
            self.mark_post(p, i, post);
        }
        true
    }

    fn stop_marking(&mut self, p: usize, i: usize) {
        self.players[p].mark = 0.0;
        if self.cats[i].acting(Act::Mark) {
            self.cats[i].action = None;
        }
    }

    fn mark_post(&mut self, p: usize, i: usize, post: PostId) {
        let (player, clan) = (self.players[p].id, self.players[p].clan);
        self.players[p].stats.posts += 1;
        self.players[p].respect += 2;
        if let Some(owner) = self.turf[post.block].owner {
            self.start_war(post.block, clan, owner);
            return;
        }
        self.leave_scent(i, Message::Territory, Some(post));
        let name = self.town.blocks[post.block].name.clone();
        let marked = self.posts_marked_by(post.block, clan);
        if marked < 3 {
            self.toast(
                player,
                format!("{name}: {marked} of 3 posts marked."),
                Tone::Info,
            );
            return;
        }
        self.take_block(post.block, clan);
        self.players[p].respect += 10;
        self.log_deed(
            p,
            DeedKind::ClaimedBlock,
            self.cats[i].motion_point(),
            &name,
        );
        self.toast(player, format!("{name} is yours."), Tone::Good);
    }
}
