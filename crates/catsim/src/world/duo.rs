//! Two cats, one player. Whichever is not played looks after itself, and has an opinion about the other.
//!
//! Staying friends takes nothing but not being a jerk: the regard of the other one drifts up by itself.
//! Hitting it, hissing at it or leaving it lying costs. First it sulks, then it walks out, and then someone
//! has to go after it and make up. The rules are the same whichever of the two is played.

use super::{Player, World};
use crate::ability::AbilityKind;
use crate::cat::{Act, Gesture, Posture, Role};
use crate::deeds::DeedKind;
use crate::math::{Point, atan2, heading, wrap_angle};
use crate::movement::TICK;
use crate::view::PartnerView;
use crate::world::{GameEvent, SoundKind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PartnerMood {
    Fond,
    Fine,
    /// Keeps its distance, does not fight for you and will not swap.
    Sulking,
    /// Walked out. Go and make up.
    Gone,
}

/// The cat of the two that is not being played, and how it feels about the other.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Duo {
    pub other: u32,
    /// 0..100.
    pub regard: f64,
    pub walked_out: bool,
    /// Seconds since it was last treated badly.
    since_hurt: f64,
    /// Seconds until a kindness of the same kind counts in full again.
    kind_in: f64,
    /// Seconds until it says something again.
    speaks_in: f64,
    /// Already cross about being left lying this time.
    left_lying: bool,
}

/// Regard at the start: they have just saved each other's fur, and neither would say so.
pub(super) const START: f64 = 50.0;
/// Below this it sulks.
const SULKS: f64 = 35.0;
/// Below this it walks out.
const LEAVES: f64 = 15.0;
/// Above this it is fond.
const FOND: f64 = 70.0;
/// Regard comes back up to here by itself, and a cat that comes back starts here.
const SETTLES: f64 = 60.0;

/// What it has to say.
#[derive(Clone, Copy)]
enum Remark {
    Hit,
    HissedAt,
    LeftLying,
    BeatStray,
    Sulks,
    WalksOut,
    Back,
    WontSwap,
    Blink,
    Fed,
}

impl Remark {
    /// Thorn hides behind manners of steel, Jinx behind jokes.
    fn words(self, is_thorn: bool) -> &'static [&'static str] {
        match (self, is_thorn) {
            (Self::Hit, true) => &[
                "Do that again. I dare you.",
                "That was your free one.",
                "Wrong cat, idiot.",
            ],
            (Self::Hit, false) => &[
                "Ow! We are on the SAME SIDE!",
                "Not the face! It is all I have!",
                "What did I do? This time?",
            ],
            (Self::HissedAt, true) => &["Mind your tone.", "Save it for the enemy."],
            (Self::HissedAt, false) => &["Rude.", "Someone needs a nap."],
            (Self::LeftLying, true) => &["You left me there. Noted."],
            (Self::LeftLying, false) => &["No, no, go on without me. Oh. You did."],
            (Self::BeatStray, true) => &["They were no threat. What was that for?"],
            (Self::BeatStray, false) => &["That one did nothing! That was my whole trick!"],
            (Self::Sulks, true) => &["I will walk over here. Alone."],
            (Self::Sulks, false) => &["I am not talking to you. Starting now. Now."],
            (Self::WalksOut, true) => &["I left one bully already. I can do it twice."],
            (Self::WalksOut, false) => &["I ran from better cats than you. Bye."],
            (Self::Back, true) => &["Fine. But I am still right."],
            (Self::Back, false) => &["All right. I missed lunch with you. Mostly lunch."],
            (Self::WontSwap, true) => &["Do it yourself.", "No."],
            (Self::WontSwap, false) => &["Oh, NOW you need me.", "Ask nicely. Another day."],
            (Self::Blink, true) => &["What? I had something in my eye."],
            (Self::Blink, false) => &["Aw. You too."],
            (Self::Fed, true) => &["I was not hungry. Give it here."],
            (Self::Fed, false) => &["You remembered! Best day this week."],
        }
    }
}

impl Duo {
    pub(super) fn new(other: u32, regard: f64) -> Self {
        Self {
            other,
            regard: regard.clamp(0.0, 100.0),
            walked_out: false,
            since_hurt: 1000.0,
            kind_in: 0.0,
            speaks_in: 0.0,
            left_lying: false,
        }
    }
    pub fn mood(&self) -> PartnerMood {
        if self.walked_out {
            PartnerMood::Gone
        } else if self.regard < SULKS {
            PartnerMood::Sulking
        } else if self.regard > FOND {
            PartnerMood::Fond
        } else {
            PartnerMood::Fine
        }
    }
}

impl World {
    fn duo_of(&self, cat: u32) -> Option<(usize, &Duo)> {
        let mut duos =
            (self.players.iter().enumerate()).filter_map(|(p, x)| Some((p, x.duo.as_ref()?)));
        duos.find(|(_, d)| d.other == cat)
    }
    pub(crate) fn is_partner(&self, cat: u32) -> bool {
        self.duo_of(cat).is_some()
    }
    pub(crate) fn sulks(&self, i: usize) -> bool {
        self.duo_of(self.cats[i].id)
            .is_some_and(|(_, d)| matches!(d.mood(), PartnerMood::Sulking | PartnerMood::Gone))
    }
    pub(crate) fn has_walked_out(&self, i: usize) -> bool {
        self.duo_of(self.cats[i].id)
            .is_some_and(|(_, d)| d.walked_out)
    }

    pub(crate) fn partner_view(&self, player: &Player) -> Option<PartnerView> {
        let duo = player.duo.as_ref()?;
        let cat = self.cat(duo.other)?;
        Some(PartnerView {
            id: cat.id,
            name: cat.name.clone(),
            health: cat.health,
            regard: duo.regard,
            mood: duo.mood(),
            at: [cat.motion.x, cat.motion.y, cat.motion.z],
        })
    }

    // ------------------------------------------------------------ swapping

    /// Plays the other half of the duo. False when it cannot, or does not want to.
    pub fn switch(&mut self, player: u32) -> bool {
        let Some(p) = self.players.iter().position(|p| p.id == player) else {
            return false;
        };
        let Some(duo) = self.players[p].duo.clone() else {
            return false;
        };
        let (Some(me), Some(o)) = (self.index_of(self.players[p].cat), self.index_of(duo.other))
        else {
            return false;
        };
        if self.cats[me].is_down() || self.cats[o].is_down() {
            return false;
        }
        if duo.mood() == PartnerMood::Sulking || duo.walked_out {
            self.remark(p, Remark::WontSwap);
            return false;
        }
        self.swap(p);
        true
    }
    /// The same without asking anybody.
    pub(super) fn swap(&mut self, p: usize) {
        let me = self.players[p].cat;
        if let Some(duo) = &mut self.players[p].duo {
            let other = std::mem::replace(&mut duo.other, me);
            self.take_over(p, other);
        }
    }

    /// Hands a player the reins of another cat. The one they had goes on by itself.
    pub(super) fn take_over(&mut self, p: usize, cat: u32) {
        let (old, clan) = (self.players[p].cat, self.players[p].clan);
        if old == cat {
            return;
        }
        for (id, role) in [(old, Role::Member), (cat, Role::Player)] {
            let Some(i) = self.index_of(id) else { continue };
            let c = &mut self.cats[i];
            c.role = role;
            c.action = None;
            c.tending = None;
            c.look = None;
            c.gesture = None;
            c.idle = 0.0;
            c.posture = Posture::Stand;
            c.motion.held = false;
            c.motion.charge = 0.0;
            c.mind.drives.post = None;
            c.mind.drop_everything();
        }
        let player = &mut self.players[p];
        player.cat = cat;
        player.input = super::PlayerInput::default();
        player.mark = 0.0;
        // A button still held from before means nothing to the new one.
        player.interact_was_down = true;
        let leads = self.cat(cat).is_some_and(|c| c.clan == Some(clan));
        if let Some(c) = self.clans.iter_mut().find(|c| c.id == clan && leads) {
            c.leader = Some(cat);
        }
    }

    // ------------------------------------------------------------ what it thinks of all this

    fn change_regard(&mut self, p: usize, by: f64) {
        let Some(duo) = &mut self.players[p].duo else {
            return;
        };
        let before = duo.mood();
        duo.regard = (duo.regard + by).clamp(0.0, 100.0);
        if by < 0.0 {
            duo.since_hurt = 0.0;
        }
        let other = duo.other;
        if duo.walked_out {
            if duo.regard >= SULKS {
                duo.walked_out = false;
                duo.regard = SULKS + 8.0;
                duo.speaks_in = 0.0;
                self.remark(p, Remark::Back);
                if let Some(i) = self.index_of(other) {
                    self.cats[i].mind.drives.post = None;
                    self.cats[i].mind.drop_everything();
                }
            }
            return;
        }
        if duo.regard < LEAVES {
            duo.walked_out = true;
            duo.speaks_in = 0.0;
            self.remark(p, Remark::WalksOut);
            self.walk_out(other);
        } else if before != PartnerMood::Sulking && duo.mood() == PartnerMood::Sulking {
            duo.speaks_in = 0.0;
            self.remark(p, Remark::Sulks);
        }
    }

    /// Goes off to be alone, a few streets away.
    fn walk_out(&mut self, cat: u32) {
        let Some(i) = self.index_of(cat) else { return };
        let here = self.cats[i].motion_point();
        let far = |b: &&crate::town::Block| {
            let d = crate::math::dist(b.den.x, b.den.z, here.x, here.z);
            (d - 60.0).abs()
        };
        let free = self.town.blocks.iter().filter(|b| {
            let owner = self.turf[b.id].owner;
            owner.is_none() || owner == self.cats[i].clan
        });
        let Some(den) = free.min_by(|a, b| far(a).total_cmp(&far(b))).map(|b| b.den) else {
            return;
        };
        self.send_to(i, den, 60.0);
        self.cats[i].mind.drives.post = Some(den);
    }

    fn remark(&mut self, p: usize, what: Remark) {
        let Some(duo) = &mut self.players[p].duo else {
            return;
        };
        if duo.speaks_in > 0.0 {
            return;
        }
        duo.speaks_in = 5.0;
        let other = duo.other;
        let Some(i) = self.index_of(other) else {
            return;
        };
        let words = what.words(self.is_thorn(i));
        let text = self.rng.pick(words);
        self.say(p, i, None, text);
    }

    /// Lets a cat say something to a player in words. `name` is for those who are called something else.
    pub(super) fn say(&mut self, p: usize, i: usize, name: Option<&str>, text: &str) -> f64 {
        let seconds = (1.2 + text.chars().count() as f64 * 0.052).clamp(1.9, 6.5);
        let cat = &mut self.cats[i];
        if cat.action.is_none() && !cat.is_down() {
            cat.begin(Act::Meow, 0.6);
        }
        let event = GameEvent::Say {
            to: self.players[p].id,
            id: cat.id,
            name: name.unwrap_or(&cat.name).to_owned(),
            text: text.to_owned(),
            seconds,
        };
        self.events.push(event);
        self.sound(SoundKind::Meow, i, 0.6);
        seconds
    }

    fn is_thorn(&self, i: usize) -> bool {
        self.cats[i]
            .ability
            .is_some_and(|a| a.kind == AbilityKind::Unshakable)
    }

    /// Players can hit their own partner, but not by accident in a fight.
    pub(super) fn may_hit_partner(&self, i: usize, o: usize) -> bool {
        self.cats[i].role == Role::Player
            && self.player_of(self.cats[i].id).is_some_and(|p| {
                (self.players[p].duo.as_ref()).is_some_and(|d| d.other == self.cats[o].id)
            })
            && self.nearest_foe(i, 6.0).is_none()
    }

    /// True when the blow came from its own partner: it does not hit back. It remembers.
    pub(super) fn partner_was_hit(&mut self, i: usize, by: usize) -> bool {
        let Some(p) = self.player_of(self.cats[by].id) else {
            return false;
        };
        if self.players[p]
            .duo
            .as_ref()
            .is_none_or(|d| d.other != self.cats[i].id)
        {
            return false;
        }
        let (at, name) = (self.cats[i].motion_point(), self.cats[i].name.clone());
        let cat = &mut self.cats[i];
        cat.health = cat.health.max(30.0);
        cat.feelings.anger = 0.8;
        self.log_deed(p, DeedKind::HurtPartner, at, &name);
        // A flurry is one bad moment, not four.
        let again = self.players[p]
            .duo
            .as_ref()
            .is_some_and(|d| d.since_hurt < 1.5);
        self.change_regard(p, if again { -3.0 } else { -8.0 });
        self.remark(p, Remark::Hit);
        true
    }

    pub(super) fn partner_was_hissed_at(&mut self, i: usize) {
        let Some(p) = self.player_of(self.cats[i].id) else {
            return;
        };
        let Some(o) = self.players[p]
            .duo
            .as_ref()
            .and_then(|d| self.index_of(d.other))
        else {
            return;
        };
        if self.cats[o].distance(&self.cats[i]) < 2.5 && self.nearest_foe(i, 9.0).is_none() {
            self.change_regard(p, -4.0);
            self.remark(p, Remark::HissedAt);
        }
    }

    pub(super) fn partner_saw_knockout(&mut self, p: usize, stray: bool) {
        if stray {
            self.change_regard(p, -12.0);
            self.remark(p, Remark::BeatStray);
        } else if self.players[p].duo.as_ref().is_some_and(|d| !d.walked_out) {
            self.change_regard(p, 1.5);
        }
    }

    /// A kindness. The second one right after the first counts for little.
    fn be_kind(&mut self, p: usize, much: f64) {
        let Some(duo) = &mut self.players[p].duo else {
            return;
        };
        let share = if duo.kind_in > 0.0 { 0.15 } else { 1.0 };
        duo.kind_in = if duo.walked_out { 4.0 } else { 25.0 };
        self.change_regard(p, much * share);
    }

    /// Slow blinking at the partner. False when it is not in front of the player.
    pub(super) fn blink_at_partner(&mut self, p: usize, i: usize) -> bool {
        let Some(o) = self.players[p]
            .duo
            .as_ref()
            .and_then(|d| self.index_of(d.other))
        else {
            return false;
        };
        let (me, other) = (&self.cats[i], &self.cats[o]);
        let (dx, dz) = (other.motion.x - me.motion.x, other.motion.z - me.motion.z);
        let off = wrap_angle(atan2(dx, dz) - me.motion.yaw).abs();
        if other.distance(me) > 5.0 || off > 1.2 || other.is_down() {
            return false;
        }
        let gone = self.players[p].duo.as_ref().is_some_and(|d| d.walked_out);
        self.be_kind(p, if gone { 9.0 } else { 4.0 });
        let regard = self.players[p].duo.as_ref().map_or(0.0, |d| d.regard);
        let me = self.cats[i].id;
        let other = &mut self.cats[o];
        other.look = Some(me);
        if regard > 45.0 {
            other.mind.blink_back = 0.9;
            self.remark(p, Remark::Blink);
        } else {
            other.gesture = Some((Gesture::LookAway, 1.6));
        }
        true
    }

    pub(super) fn partner_was_groomed(&mut self, p: usize, cat: u32) {
        if self.players[p].duo.as_ref().is_some_and(|d| d.other == cat) {
            self.be_kind(p, 6.0);
        }
    }

    /// Sharing food, when the partner needs it more or needs convincing.
    pub(super) fn offer_food_to_partner(&mut self, p: usize, i: usize, tapped: bool) -> bool {
        let (Some(food), Some(duo)) = (self.cats[i].carry, self.players[p].duo.as_ref()) else {
            return false;
        };
        let upset = duo.regard < 45.0;
        let Some(o) = self.index_of(duo.other) else {
            return false;
        };
        let (me, other) = (&self.cats[i], &self.cats[o]);
        let wants = upset || other.hunger > me.hunger + 0.15;
        if !wants || other.is_down() || other.distance(me) > 1.4 || me.acting(Act::Eat) {
            return false;
        }
        let name = other.name.clone();
        self.prompt(p, format!("Give the {} to {name}", food.name()));
        if tapped {
            self.cats[i].carry = None;
            let other = &mut self.cats[o];
            other.hunger = (other.hunger - food.filling()).max(0.0);
            other.begin(Act::Eat, 2.0);
            self.sound(SoundKind::Eat, o, 1.0);
            // Food is hard to argue with.
            self.change_regard(p, if upset { 20.0 } else { 7.0 });
            self.remark(p, Remark::Fed);
        }
        true
    }

    // ------------------------------------------------------------ time passes

    pub(super) fn step_duo(&mut self, p: usize) {
        let Some(duo) = &mut self.players[p].duo else {
            return;
        };
        duo.since_hurt += TICK;
        duo.kind_in = (duo.kind_in - TICK).max(0.0);
        duo.speaks_in = (duo.speaks_in - TICK).max(0.0);
        // Let it be for a while and it comes round by itself. Walking out is another matter.
        if !duo.walked_out && duo.since_hurt > 40.0 && duo.regard < SETTLES {
            duo.regard += TICK / 9.0;
        }
        let other = duo.other;
        let (Some(i), Some(o)) = (self.index_of(self.players[p].cat), self.index_of(other)) else {
            return;
        };
        let (down, d) = (self.cats[o].is_down(), self.cats[o].distance(&self.cats[i]));
        let duo = self.players[p].duo.as_mut().expect("checked");
        if !down {
            duo.left_lying = false;
        } else if d > 25.0 && !duo.left_lying && !self.cats[i].is_down() {
            duo.left_lying = true;
            self.change_regard(p, -8.0);
            self.remark(p, Remark::LeftLying);
        }
        self.knead_in_secret(p, i, o);
    }

    /// Thorn treads with her paws when she feels safe, and stops the moment anyone looks.
    fn knead_in_secret(&mut self, p: usize, i: usize, o: usize) {
        if !self.is_thorn(o) {
            return;
        }
        let regard = self.players[p].duo.as_ref().map_or(0.0, |d| d.regard);
        let (me, her) = (&self.cats[i], &self.cats[o]);
        let d = her.distance(me);
        let (fx, fz) = heading(me.motion.yaw);
        let to = Point {
            x: her.motion.x - me.motion.x,
            z: her.motion.z - me.motion.z,
        };
        let seen = d < 12.0 && to.x * fx + to.z * fz > 0.25 * d;
        let at_ease = matches!(her.posture, Posture::Sit | Posture::Loaf)
            && her.action.is_none()
            && her.motion.speed < 0.1
            && her.feelings.anger < 0.2
            && regard > 55.0;
        let kneads = her.gesture.is_some_and(|g| g.0 == Gesture::Knead);
        let her = &mut self.cats[o];
        if kneads && (seen || !at_ease) {
            her.gesture = seen.then_some((Gesture::LookAway, 1.4));
        } else if at_ease && !seen && (kneads || her.gesture.is_none()) {
            her.gesture = Some((Gesture::Knead, 0.5));
        }
    }
}
