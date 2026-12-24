//! Act one: Turf. Four missions, from lunch to the night Brick has to go.

use super::{Line, Mission, Part, Story, line};
use crate::cat::Gesture::{HoldLaugh, Knead, LookAway, LookDown, Sigh};
use crate::cat::{Food, Role};
use crate::deeds::DeedKind;
use crate::math::{Point, atan2, dist, heading};
use crate::movement::{Mode, TICK};
use crate::town::ItemType;
use crate::world::duo::START;
use crate::world::{GameEvent, Tone, World};
use Part::*;
use serde::{Deserialize, Serialize};

/// Quince Lane, where the fish is.
const LANE: usize = 9;
/// Bramble Way.
pub(super) const NURSERY: usize = 12;
/// Station Road, where Brick lives.
const YARD: usize = 13;

const BRUISERS: [Part; 2] = [Knuckles, OtherKnuckles];
const GUARDS: [Part; 3] = [Knuckles, OtherKnuckles, Dribble];

/// What Brick has to say about losing, before he does.
const ROARS: [&str; 2] = [
    "IS THAT ALL? I AM NOT EVEN TIRED!",
    "I AM A BIT TIRED! IT MEANS NOTHING!",
];

/// One step of the story: some lines, and something to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Beat {
    LunchWalk,
    LunchFish,
    LunchHome,
    LunchShare,
    LunchThanks,
    LunchEaten,
    BinVisit,
    BinSniff,
    BinOdd,
    BinBrawl,
    BinThorn,
    BinDown,
    BinDoor,
    BinThanks,
    OrderCall,
    OrderWalk,
    OrderKittens,
    OrderStop,
    OrderRefuse,
    NightPlan,
    NightSneak,
    NightMeet,
    NightBrick,
    NightOver,
    Over,
}

impl Mission {
    pub fn title(self) -> &'static str {
        match self {
            Self::Lunch => "Lunch",
            Self::WhoseBin => "Whose bin is it anyway?",
            Self::TheOrder => "The order",
            Self::BrickByBrick => "Brick by Brick",
            Self::Free => "",
        }
    }
    /// What the end of it says in big letters.
    pub fn triumph(self) -> &'static str {
        match self {
            Self::Lunch => "Lunch acquired",
            Self::WhoseBin => "Bin disputed",
            Self::TheOrder => "Order declined",
            Self::BrickByBrick => "Brick dismantled",
            Self::Free => "",
        }
    }
    pub(super) fn first_beat(self) -> Beat {
        match self {
            Self::Lunch => Beat::LunchWalk,
            Self::WhoseBin => Beat::BinVisit,
            Self::TheOrder => Beat::OrderCall,
            Self::BrickByBrick => Beat::NightPlan,
            Self::Free => Beat::Over,
        }
    }
}

impl Beat {
    pub fn mission(self) -> Mission {
        use Beat::*;
        match self {
            LunchWalk | LunchFish | LunchHome | LunchShare | LunchThanks | LunchEaten => {
                Mission::Lunch
            }
            BinVisit | BinSniff | BinOdd | BinBrawl | BinThorn | BinDown | BinDoor | BinThanks => {
                Mission::WhoseBin
            }
            OrderCall | OrderWalk | OrderKittens | OrderStop | OrderRefuse => Mission::TheOrder,
            NightPlan | NightSneak | NightMeet | NightBrick | NightOver => Mission::BrickByBrick,
            Over => Mission::Free,
        }
    }

    /// Nothing to do but listen.
    pub(super) fn is_talk(self) -> bool {
        use Beat::*;
        matches!(
            self,
            LunchThanks
                | LunchEaten
                | BinVisit
                | BinOdd
                | BinDown
                | BinThanks
                | OrderCall
                | OrderKittens
                | OrderRefuse
                | NightPlan
                | NightMeet
                | NightOver
        )
    }

    /// What the player is told to do. `None` when there is nothing.
    pub(super) fn task(self) -> Option<&'static str> {
        use Beat::*;
        Some(match self {
            LunchWalk => "Go to *Quince Lane*. There is *a fish*.",
            LunchFish => "Take *the fish*. Creep up behind *the guard*, or do not and run.",
            LunchHome => "Bring *the fish* home.",
            LunchShare => "Give the fish to *Nan*, or *eat it* in front of everybody.",
            LunchThanks | LunchEaten => "Enjoy the quiet. It will not last.",
            BinVisit => "Hear them out. It seems to be about *a bin*.",
            BinSniff => "Sniff the mark on *the post*.",
            BinOdd => "Explain *the smell*. Good luck.",
            BinBrawl => "Get rid of *Knuckles* and *Other Knuckles*. Hiss, hit, or lose them.",
            BinThorn => "Survive *Thorn*.",
            BinDown => "Stay down.",
            BinDoor => "Get out. *The small grey cat* is holding the door.",
            BinThanks => "Say thanks.",
            OrderCall => "You are *Thorn*. Listen to the boss.",
            OrderWalk => "Go to *the shed* in *Bramble Way*.",
            OrderKittens => "Look *the enemy* in the eye. All six of them.",
            OrderStop => "Keep *the Knuckleses* away from the kittens. Hissing may do.",
            OrderRefuse => "Tell *Brick* no.",
            NightPlan => "You are *Jinx* again. Listen to *Nan*.",
            NightSneak => "Get to *Brick*. Round his guards, or through them.",
            NightMeet => "Act normal.",
            NightBrick => "Bring *Brick* down, with claws or with nerve.",
            NightOver => "Hear *Brick* out.",
            Over => return None,
        })
    }

    pub(super) fn lines(self) -> &'static [Line] {
        use Beat::*;
        match self {
            LunchWalk => {
                const {
                    &[
                        line(Nan, "Good morning, Jinx. It is half past three."),
                        line(Jinx, "Is it lunch?"),
                        line(
                            Nan,
                            "It is if you fetch it. There is a fish in Quince Lane.",
                        ),
                        line(Wobble, "It is THIS big."),
                        line(Jinx, "You are holding up a paw, Wobble."),
                        line(Wobble, "It is bigger than a paw."),
                        line(Nan, "One of Brick’s lot is guarding it. Mind yourself."),
                    ]
                }
            }
            LunchFish => const { &[line(Jinx, "One fish. One guard. Zero talent.")] },
            LunchHome => const { &[line(Jinx, "Got it. Nice and slow now. Or very fast.")] },
            LunchShare => {
                const {
                    &[
                        line(Nan, "You came back. With the fish. The whole fish."),
                        line(Wobble, "I always believed in you. Since just now."),
                    ]
                }
            }
            LunchThanks => {
                const {
                    &[
                        line(Nan, "You are a good cat, Jinx. I will tell nobody."),
                        line(Wobble, "I had the tail. Best tail of my life."),
                        line(Jinx, "See? A quiet life. Nothing ever happens here."),
                    ]
                }
            }
            LunchEaten => {
                const {
                    &[
                        line(Wobble, "He ate it. Looking right at me."),
                        line(Nan, "I have seen worse. Last week. Also him."),
                        line(Jinx, "I was testing it. For you. It was fine."),
                    ]
                }
            }
            BinVisit => {
                const {
                    &[
                        line(Brick, "OI! WHICH ONE OF YOU IS JINX?"),
                        line(Jinx, "Depends. Is it good news?"),
                        line(Brick, "THERE IS A MARK ON YOUR POST! ABOUT ME!"),
                        line(Jinx, "Posts are for marks. It is a whole thing."),
                        line(Brick, "IT SAYS MY BIN IS YOURS! AND I AM A SMALL DOG!"),
                        line(Jinx, "That is awful. Which breed?").with(HoldLaugh),
                        line(Thorn, "Boss. He has not even read it."),
                        line(Brick, "THEN HE SHALL SNIFF IT!"),
                    ]
                }
            }
            BinSniff => &[],
            BinOdd => {
                const {
                    &[
                        line(Jinx, "Huh. That is odd."),
                        line(
                            Jinx,
                            "I know every cat for six streets. This is none of them.",
                        ),
                        line(Thorn, "None of ours remembers leaving it either."),
                        line(Brick, "LIAR! KNUCKLES! OTHER KNUCKLES! GET HIM!"),
                        line(Nan, "Wobble, dear. We are leaving."),
                    ]
                }
            }
            BinBrawl => &[],
            BinThorn => {
                const {
                    &[
                        line(Thorn, "My turn. Nothing personal. Orders."),
                        line(Jinx, "You could just not!"),
                    ]
                }
            }
            BinDown => {
                const {
                    &[
                        line(Thorn, "Stay down."),
                        line(Jinx, "Way ahead of you."),
                        line(Brick, "HA! THIS STREET IS MINE! TELL YOUR FRIENDS!"),
                        line(Jinx, "I think they heard. I think the moon heard."),
                        line(Thorn, "He is done, boss. We are going.").with(LookAway),
                    ]
                }
            }
            BinDoor => {
                const {
                    &[line(
                        GreyCat,
                        "This way. I am holding the door. Sorry about all this.",
                    )
                    .with(LookDown)]
                }
            }
            BinThanks => {
                const {
                    &[
                        line(Jinx, "Cheers. What was your name again?"),
                        line(GreyCat, "Gary."),
                        line(Jinx, "You are a star, Perry."),
                        line(GreyCat, "It’s Gary.").by("Perry").with(Sigh),
                        line(Jinx, "I will not forget this, Barry."),
                    ]
                }
            }
            OrderCall => {
                const {
                    &[
                        line(Brick, "THORN! GOOD WORK TODAY!"),
                        line(Thorn, "He was lying on the floor telling jokes, boss."),
                        line(
                            Brick,
                            "WINTER IS COMING! WE NEED FOOD! THERE IS A SHED IN BRAMBLE WAY!",
                        ),
                        line(Thorn, "Whose shed?"),
                        line(Brick, "Some nursery."),
                        line(Thorn, "A nursery."),
                        line(Brick, "SMALL ONES! THEY WILL HARDLY NOTICE! CLEAR IT OUT!"),
                        line(Thorn, "Yes, boss.").with(LookDown),
                    ]
                }
            }
            OrderWalk => {
                const {
                    &[line(
                        Thorn,
                        "An order is an order. It is a very stupid order.",
                    )]
                }
            }
            OrderKittens => {
                const {
                    &[
                        line(Mabel, "Please. They are eight weeks old."),
                        line(Pip, "Are you the monster?"),
                        line(Thorn, "No."),
                        line(Speck, "You look like the monster."),
                        line(Thorn, "I am here to inspect the shed. It is a good shed.")
                            .with(Knead),
                        line(Pip, "What are your paws doing?"),
                        line(Thorn, "Nothing. Paws do that. Stop looking.").with(LookAway),
                        line(Boo, "More monsters are coming!"),
                        line(Thorn, "Get behind me."),
                    ]
                }
            }
            OrderStop => &[],
            OrderRefuse => {
                const {
                    &[
                        line(Brick, "THAT WAS AN ORDER!"),
                        line(Thorn, "It was. The answer is no."),
                        line(Brick, "THEN YOU ARE OUT! NO BOX! NO DINNER! NOTHING!"),
                        line(Thorn, "It was a small box."),
                        line(GreyCat, "I wouldn’t either.").by("somebody"),
                        line(Thorn, "Did you say something, Jerry?"),
                        line(GreyCat, "It’s Gary. And no.").by("Jerry").with(Sigh),
                    ]
                }
            }
            NightPlan => {
                const {
                    &[
                        line(Nan, "Brick has taken every scrap of food in the street."),
                        line(Wobble, "Even my emergency sausage."),
                        line(Jinx, "Terrible. Somebody should do something."),
                        line(Nan, "Yes. Somebody should."),
                        line(Jinx, "Why is everybody looking at me?").with(LookAway),
                        line(Wobble, "He is in Station Road. Bring back the sausage."),
                    ]
                }
            }
            NightSneak => &[],
            NightMeet => {
                const {
                    &[
                        line(Thorn, "What are YOU doing here?"),
                        line(Jinx, "Crime. You?"),
                        line(Thorn, "The same."),
                        line(Brick, "TWO OF YOU? IN MY YARD?"),
                        line(Dribble, "Nobody pays me enough for this. Nobody pays me."),
                        line(Thorn, "Try to keep up."),
                    ]
                }
            }
            NightBrick => &[],
            NightOver => {
                const {
                    &[
                        line(Brick, "Enough. Enough!"),
                        line(
                            Brick,
                            "It was for the winter. There is never enough in winter.",
                        ),
                        line(Thorn, "There is if you share it."),
                        line(Brick, "Nobody ever said that.").with(LookDown),
                        line(Thorn, "Go, Brick. And do it quietly."),
                        line(GreyCat, "Somebody should give this food back.").by("Barry"),
                        line(Jinx, "Good thinking, Greg."),
                        line(GreyCat, "Gary.").by("Greg").with(Sigh),
                        line(
                            Thorn,
                            "I happen to be going the same way as you. That is all.",
                        ),
                        line(Jinx, "There is only one way. It is a street."),
                        line(Thorn, "Do not make it weird.").with(LookAway),
                    ]
                }
            }
            Over => &[],
        }
    }
}

fn beside(p: Point, dx: f64, dz: f64) -> Point {
    Point {
        x: p.x + dx,
        z: p.z + dz,
    }
}

impl World {
    /// Sets the stage for a beat.
    pub(super) fn begin(&mut self, s: &mut Story, p: usize) {
        use Beat::*;
        let home = self.plan.start_block;
        let Some(me) = self.index_of(self.players[p].cat) else {
            return;
        };
        let here = self.cats[me].motion_point();
        match s.beat {
            LunchWalk => {
                self.time = 15.5;
                self.cats[me].hunger = 0.6;
                self.bring(s, Nan, beside(here, 1.3, 1.6));
                self.bring(s, Wobble, beside(here, -1.2, 1.9));
                s.goal = Some(self.spot_in(LANE, -3.0, 2.0));
                s.refuge = here;
            }
            LunchFish => {
                let fish = self.spot_in(LANE, -3.0, 2.0);
                s.goal = Some(fish);
                self.loot.retain(|l| dist(l.x, l.z, fish.x, fish.z) > 1.0);
                self.drop_food(Food::Fish, fish.x, 0.3, fish.z);
                self.loot.last_mut().expect("just dropped").left = 1e6;
                let i = self.bring(s, Dribble, beside(fish, 1.1, 1.0));
                self.cats[i].truce = false;
            }
            LunchHome | LunchShare => {
                s.goal = s
                    .cast(Nan)
                    .and_then(|id| Some(self.cat(id)?.motion_point()));
                if s.beat == LunchShare {
                    self.dismiss(s, Dribble);
                    s.count = self.shared_meals(p);
                }
            }
            BinVisit => {
                // They come up the street in a bunch, the boss in front.
                self.cats[me].health = 100.0;
                self.time = self.time.max(16.0);
                let from = self.spot_in(home, 14.0, 12.0);
                let to = here;
                let away = atan2(from.x - to.x, from.z - to.z);
                for (part, side, back) in [
                    (Brick, 0.0, 2.2),
                    (Thorn, -1.3, 2.7),
                    (Knuckles, 1.5, 3.0),
                    (OtherKnuckles, 2.6, 3.4),
                    (GreyCat, -2.8, 4.6),
                ] {
                    let i = self.bring(s, part, beside(from, side, back));
                    let (fx, fz) = heading(away);
                    let place = Point {
                        x: to.x + fx * back + fz * side,
                        z: to.z + fz * back - fx * side,
                    };
                    self.walk_up(i, place);
                }
                for (part, side) in [(Nan, 1.4), (Wobble, -1.4)] {
                    if s.cast(part).is_none() {
                        self.bring(s, part, beside(here, side, -1.6));
                    }
                }
                s.refuge = self.spot_in(home, 0.0, 0.0);
            }
            BinSniff => {
                let posts = self.town.blocks[home].posts;
                let near = |p: &Point| dist(p.x, p.z, here.x, here.z);
                s.goal = (posts.into_iter()).min_by(|a, b| near(a).total_cmp(&near(b)));
                s.use_text = Some("Sniff the mark");
            }
            BinBrawl => {
                let foe = self.cats[me].id;
                for part in BRUISERS {
                    if s.cast(part).is_none() {
                        self.bring(s, part, beside(here, 3.0, 3.0));
                    }
                    self.unleash(s, part, foe);
                }
                for part in [Nan, Wobble] {
                    if let Some(i) = s.cast(part).and_then(|id| self.index_of(id)) {
                        let spot = self.spot_in(home, -15.0, -8.0);
                        self.walk_up(i, spot);
                    }
                }
                s.refuge = self.spot_in(home, 0.0, 0.0);
            }
            BinThorn => {
                let near = s
                    .cast(Thorn)
                    .and_then(|id| self.cat(id))
                    .is_some_and(|c| c.distance(&self.cats[me]) < 12.0);
                if !near {
                    self.bring(s, Thorn, beside(here, 5.0, 4.0));
                }
                for part in BRUISERS {
                    self.dismiss(s, part);
                }
            }
            BinDown => {
                let cat = &mut self.cats[me];
                cat.health = 0.0;
                cat.motion.mode = Mode::Down;
                cat.down_left = 1e6;
                for (part, dx) in [(Thorn, 1.0), (Brick, -1.6), (GreyCat, 3.0)] {
                    let i = match s.cast(part).and_then(|id| self.index_of(id)) {
                        Some(i) if self.cats[i].distance_to(here.x, here.z) < 14.0 => i,
                        _ => self.bring(s, part, beside(here, dx * 4.0, 5.0)),
                    };
                    self.cats[i].truce = true;
                    self.walk_up(i, beside(here, dx, 0.9));
                }
            }
            BinDoor => {
                for part in [Thorn, Brick, Knuckles, OtherKnuckles] {
                    self.dismiss(s, part);
                }
                let sheds =
                    self.town.items.iter().filter(|i| {
                        i.kind == ItemType::Shed && dist(i.x, i.z, here.x, here.z) > 4.0
                    });
                let near = |i: &&crate::town::Item| dist(i.x, i.z, here.x, here.z);
                let shed = sheds.min_by(|a, b| near(a).total_cmp(&near(b)));
                let door = shed.map_or(beside(here, 6.0, 3.0), |i| {
                    let (fx, fz) = heading(i.yaw);
                    Point {
                        x: i.x + fx * (i.d / 2.0 + 0.5),
                        z: i.z + fz * (i.d / 2.0 + 0.5),
                    }
                });
                let i = self.bring(s, GreyCat, door);
                s.goal = Some(self.cats[i].motion_point());
            }
            OrderCall => {
                self.time = 19.6;
                let yard = self.spot_in(YARD, 0.0, 0.0);
                let i = self.bring(s, Thorn, yard);
                let (thorn, her_place) = (self.cats[i].id, self.cats[i].motion_point());
                for (part, dx, dz) in [
                    (Brick, 0.2, 2.0),
                    (Knuckles, 1.8, 2.2),
                    (OtherKnuckles, 2.4, 1.0),
                    (Dribble, -2.0, 1.6),
                    (GreyCat, -3.2, 3.0),
                ] {
                    self.bring(s, part, beside(her_place, dx, dz));
                }
                self.dismiss(s, Nan);
                self.dismiss(s, Wobble);
                self.take_over(p, thorn);
                if let Some(i) = s.cast(Jinx).and_then(|id| self.index_of(id)) {
                    let den = self.spot_in(home, 0.0, 0.0);
                    self.cats[i].truce = true;
                    self.cats[i].health = 100.0;
                    self.cats[i].mind.drives.post = Some(den);
                    self.place(i, den.x, 0.3, den.z);
                }
                s.refuge = her_place;
            }
            OrderWalk => {
                let spot = self.spot_in(NURSERY, 0.0, 2.0);
                for (part, dx, dz) in [
                    (Mabel, 0.0, 0.0),
                    (Pip, 0.9, 0.9),
                    (Speck, -0.9, 0.7),
                    (Boo, 0.2, -0.9),
                ] {
                    self.bring(s, part, beside(spot, dx, dz));
                }
                s.goal = Some(spot);
            }
            OrderKittens => {}
            OrderStop => {
                // She has picked a side.
                let clan = self.players[p].clan;
                let cat = &mut self.cats[me];
                cat.clan = Some(clan);
                cat.truce = false;
                cat.floor = 0.0;
                let spot = self.spot_in(NURSERY, 0.0, 2.0);
                s.goal = Some(spot);
                s.refuge = self.spot_in(NURSERY, 2.0, 0.0);
                for (part, dx) in [(Knuckles, 9.0), (OtherKnuckles, 12.0)] {
                    let i = self.bring(s, part, beside(spot, dx, 9.0));
                    self.cats[i].truce = false;
                    self.cats[i].mind.drives.post = None;
                    // Their hearts are not in it.
                    self.cats[i].morale = 0.5;
                }
            }
            OrderRefuse => {
                for (part, dx) in [(Brick, 1.0), (GreyCat, -2.4)] {
                    let i = self.bring(s, part, beside(here, dx * 5.0, 7.0));
                    self.walk_up(i, beside(here, dx, 1.9));
                }
            }
            NightPlan => {
                self.time = 22.4;
                if let Some(jinx) = s.cast(Jinx) {
                    self.take_over(p, jinx);
                }
                let Some(me) = self.index_of(self.players[p].cat) else {
                    return;
                };
                let den = self.spot_in(home, 0.0, 0.0);
                self.place(me, den.x, 0.3, den.z);
                let cat = &mut self.cats[me];
                cat.truce = false;
                cat.health = 100.0;
                self.bring(s, Nan, beside(den, 1.3, 1.4));
                self.bring(s, Wobble, beside(den, -1.2, 1.6));
                let hers = self.spot_in(YARD, -6.0, 5.0);
                self.bring(s, Thorn, hers);
                for part in [Knuckles, OtherKnuckles, Brick, GreyCat, Dribble] {
                    self.drop_from_cast(s, part);
                }
                s.refuge = den;
            }
            NightSneak => {
                let yard = self.spot_in(YARD, 0.0, 0.0);
                self.bring(s, Brick, yard);
                for (part, dx, dz) in [
                    (Knuckles, 7.0, -7.0),
                    (OtherKnuckles, -7.0, -6.0),
                    (Dribble, 1.0, 8.0),
                ] {
                    let i = self.bring(s, part, beside(yard, dx, dz));
                    self.cats[i].truce = false;
                }
                self.loot.retain(|l| dist(l.x, l.z, yard.x, yard.z) > 4.0);
                for (dx, dz) in [(0.7, 0.4), (-0.6, 0.6), (0.1, 0.9), (0.5, -0.7)] {
                    self.drop_food(Food::Scraps, yard.x + dx, 0.3, yard.z + dz);
                    self.loot.last_mut().expect("just dropped").left = 1e4;
                }
                s.goal = Some(yard);
            }
            NightMeet => {
                for part in GUARDS {
                    if let Some(i) = s.cast(part).and_then(|id| self.index_of(id)) {
                        self.cats[i].truce = true;
                        self.cats[i].mind.drives.foe = None;
                    }
                }
                let (dx, dz) = heading(self.cats[me].motion.yaw);
                let i = self.bring(
                    s,
                    Thorn,
                    beside(here, dx * 7.0 + dz * 2.0, dz * 7.0 - dx * 2.0),
                );
                self.walk_up(i, beside(here, 1.4, 0.5));
                if s.cast(Brick).is_none() {
                    self.bring(s, Brick, beside(here, 2.0, 2.0));
                }
            }
            NightBrick => {
                for part in GUARDS {
                    self.dismiss(s, part);
                }
                if self.players[p].duo.is_none()
                    && let Some(thorn) = s.cast(Thorn)
                {
                    self.form_duo(p, thorn, START);
                    let text = "Thorn fights beside you. You can swap places with her at any time.";
                    self.toast(s.player, text, Tone::Good);
                }
                let i = match s.cast(Brick).and_then(|id| self.index_of(id)) {
                    Some(i) if self.cats[i].distance_to(here.x, here.z) < 12.0 => i,
                    _ => self.bring(s, Brick, self.spot_in(YARD, 0.0, 0.0)),
                };
                let brick = &mut self.cats[i];
                brick.health = 100.0;
                brick.morale = 1.0;
                brick.floor = 20.0;
                let (brick, me) = (brick.id, self.cats[me].id);
                self.unleash(s, Brick, me);
                self.unleash(s, Thorn, brick);
                s.refuge = self.spot_in(YARD, -8.0, 2.0);
                s.goal = Some(self.spot_in(YARD, 0.0, 0.0));
            }
            NightOver => {
                if let Some(i) = s.cast(Brick).and_then(|id| self.index_of(id)) {
                    let brick = &mut self.cats[i];
                    brick.truce = true;
                    brick.mind.drives = Default::default();
                    brick.mind.drives.post = Some(brick.motion_point());
                }
                self.log_deed(p, DeedKind::DroveOutBoss, here, "Brick");
                let i = self.bring(s, GreyCat, beside(here, -5.0, 4.0));
                self.walk_up(i, beside(here, -2.0, 1.6));
            }
            Over => {
                for part in [Brick, GreyCat] {
                    self.dismiss(s, part);
                }
                self.free_neighbours(s);
            }
            LunchThanks | LunchEaten | BinOdd | BinThanks => {}
        }
    }

    /// One tick of a beat. Returns the next one when this is over.
    pub(super) fn play(&mut self, s: &mut Story, p: usize, talking: bool) -> Option<Beat> {
        use Beat::*;
        let me = self.index_of(self.players[p].cat)?;
        let down = self.cats[me].is_down();
        // Beats that are only talk.
        let then = |next| (!talking).then_some(next);
        if matches!(s.beat, LunchHome | LunchShare) {
            // Nan does not sit still for ever.
            s.goal = (s.cast(Nan).and_then(|id| self.cat(id)))
                .map(crate::cat::Cat::motion_point)
                .or(s.goal);
        }
        match s.beat {
            LunchWalk => (self.near_goal(s, p, 15.0) && s.said > 2).then_some(LunchFish),
            LunchFish => {
                if let Some(i) = s.cast(Dribble).and_then(|id| self.index_of(id)) {
                    self.watch_out(i, 0.6, s.time);
                }
                s.loud |= self.is_seen_by(s, p, &[Dribble]);
                let fish = s.goal?;
                let lies = |l: &super::super::Loot| dist(l.x, l.z, fish.x, fish.z) < 1.5;
                if self.cats[me].carry == Some(Food::Fish) {
                    return Some(LunchHome);
                }
                if !self.loot.iter().any(lies) && !down {
                    self.drop_food(Food::Fish, fish.x, 0.3, fish.z);
                }
                None
            }
            LunchHome => {
                s.loud |= self.is_seen_by(s, p, &[Dribble]);
                let has_it = self.cats[me].carry == Some(Food::Fish);
                self.near_goal(s, p, 2.6)
                    .then_some(if has_it { LunchShare } else { LunchEaten })
            }
            LunchShare => {
                let shared = self.shared_meals(p) > s.count;
                (self.cats[me].carry.is_none() && !talking).then_some(if shared {
                    LunchThanks
                } else {
                    LunchEaten
                })
            }
            LunchThanks | LunchEaten => then(BinVisit).filter(|_| s.time > 12.0),
            BinVisit => then(BinSniff),
            BinSniff => s.used.then_some(BinOdd),
            BinOdd => then(BinBrawl),
            BinBrawl => {
                self.rout_for_good(s, &BRUISERS);
                if down {
                    s.loud = true;
                    return Some(BinDown);
                }
                if self.standing(s, &BRUISERS) == 0 {
                    s.loud = true;
                    return Some(BinThorn);
                }
                let far = BRUISERS
                    .iter()
                    .filter_map(|&b| self.cat(s.cast(b)?))
                    .all(|c| c.distance(&self.cats[me]) > 15.0);
                s.count = if far { s.count + TICK } else { 0.0 };
                (s.count > 2.5).then_some(BinThorn)
            }
            BinThorn => {
                if down {
                    return Some(BinDown);
                }
                if talking {
                    return None;
                }
                let foe = self.cats[me].id;
                let t = s.cast(Thorn).and_then(|id| self.index_of(id))?;
                let thorn = &mut self.cats[t];
                thorn.floor = 40.0;
                thorn.morale = 1.0;
                if thorn.truce || thorn.mind.drives.foe != Some(foe) {
                    self.unleash(s, Thorn, foe);
                }
                if self.cats[t].distance(&self.cats[me]) > 20.0 {
                    // Nobody outruns her for long.
                    let at = beside(self.cats[me].motion_point(), 7.0, 4.0);
                    self.bring(s, Thorn, at);
                }
                s.count += TICK;
                (self.cats[me].health < 22.0 || s.count > 70.0).then_some(BinDown)
            }
            BinDown => {
                if !talking && down {
                    self.cats[me].down_left = 0.0;
                }
                (!talking && !down).then_some(BinDoor)
            }
            BinDoor => (self.near_goal(s, p, 2.2) && !talking).then_some(BinThanks),
            BinThanks => then(OrderCall).filter(|_| s.time > 3.0),
            OrderCall => then(OrderWalk),
            OrderWalk => self.near_goal(s, p, 4.0).then_some(OrderKittens),
            OrderKittens => then(OrderStop),
            OrderStop => self.keep_them_off(s, p),
            OrderRefuse => then(NightPlan),
            NightPlan => then(NightSneak),
            NightSneak => {
                for (k, guard) in GUARDS.into_iter().enumerate() {
                    if let Some(i) = s.cast(guard).and_then(|id| self.index_of(id)) {
                        self.watch_out(i, k as f64 * 2.1 + 2.4, s.time + k as f64 * 4.0);
                    }
                }
                s.loud |= self.is_seen_by(s, p, &GUARDS);
                (self.near_goal(s, p, 3.6) && !down).then_some(NightMeet)
            }
            NightMeet => then(NightBrick),
            NightBrick => {
                let me = self.cats[me].id;
                let b = s.cast(Brick).and_then(|id| self.index_of(id))?;
                let brick = &self.cats[b];
                if brick.health <= 21.0 || brick.morale < 0.25 {
                    s.rough |= brick.health < 45.0;
                    // Loud is not the same as strong, but it takes him a while to notice.
                    let Some(roar) = ROARS.get(s.count as usize) else {
                        return Some(NightOver);
                    };
                    s.count += 1.0;
                    let brick = &mut self.cats[b];
                    brick.health = 75.0;
                    brick.morale = 1.0;
                    // Shouting takes all of his attention.
                    brick.truce = true;
                    brick.mind.drives.foe = None;
                    s.pause = self.say(p, b, None, roar) + 0.6;
                    return None;
                }
                if s.pause > 0.0 {
                    s.pause -= TICK;
                    if s.pause <= 0.0 {
                        self.unleash(s, Brick, me);
                    }
                    return None;
                }
                let brick = &self.cats[b];
                if brick.mind.drives.foe.is_none() && !brick.is_down() {
                    self.unleash(s, Brick, me);
                }
                None
            }
            NightOver => then(Over),
            Over => {
                if s.leaving.is_empty() && self.clan(super::GANG).is_some() {
                    self.clans.retain(|c| c.id != super::GANG);
                }
                None
            }
        }
    }

    /// The Knuckleses want the food behind the kittens.
    fn keep_them_off(&mut self, s: &mut Story, p: usize) -> Option<Beat> {
        let food = s.goal?;
        self.rout_for_good(s, &BRUISERS);
        let mut at_it = false;
        for part in BRUISERS {
            let Some(i) = s.cast(part).and_then(|id| self.index_of(id)) else {
                continue;
            };
            if s.is_leaving(self.cats[i].id) || self.cats[i].is_down() {
                continue;
            }
            s.loud |= self.cats[i].health < 95.0;
            if self.cats[i].mind.drives.foe.is_some() {
                continue;
            }
            if self.cats[i].distance_to(food.x, food.z) < 1.3 {
                at_it = true;
            } else if self.cats[i].mind.drives.errand.is_none() {
                self.send_to(i, food, 20.0);
            }
        }
        for part in [Pip, Speck, Boo] {
            if let Some(i) = s.cast(part).and_then(|id| self.index_of(id)) {
                self.cats[i].feelings.fear = if at_it { 1.0 } else { 0.3 };
            }
        }
        s.count += if at_it { TICK } else { 0.0 };
        if s.count > 10.0 {
            self.events.push(GameEvent::Card {
                to: s.player,
                word: "Shed emptied".into(),
                line: "The kittens would like you to try that again.".into(),
                score: None,
            });
            return Some(Beat::OrderStop);
        }
        if self.standing(s, &BRUISERS) > 0 {
            return None;
        }
        self.log_deed(p, DeedKind::ProtectedKittens, food, "Mabel’s kittens");
        Some(Beat::OrderRefuse)
    }

    /// Whoever turns to run keeps running.
    fn rout_for_good(&mut self, s: &mut Story, parts: &[Part]) {
        for &part in parts {
            let runs = |id: &u32| self.cat(*id).is_some_and(|c| c.mind.drives.alarm.is_some());
            if let Some(id) = s.cast(part).filter(runs) {
                self.send_away(s, id);
            }
        }
    }

    /// Has a cat come over and stay there.
    fn walk_up(&mut self, i: usize, to: Point) {
        let to = self.clear_spot(to);
        self.send_to(i, to, 25.0);
        self.cats[i].mind.drives.post = Some(to);
    }

    /// Times this player gave food away.
    fn shared_meals(&self, p: usize) -> f64 {
        let deeds = self.players[p].deeds.deeds.iter();
        deeds.filter(|d| d.kind == DeedKind::FedStray).count() as f64
    }

    fn drop_from_cast(&mut self, s: &mut Story, part: Part) {
        if let Some(id) = s.cast(part) {
            s.cast.retain(|c| c.1 != id);
            s.leaving.retain(|l| l.0 != id);
            self.cats.retain(|c| c.id != id);
        }
    }

    /// Nan and Wobble become strays like any other, who may join.
    pub(super) fn free_neighbours(&mut self, s: &Story) {
        for part in [Nan, Wobble] {
            if let Some(cat) = s.cast(part).and_then(|id| self.cat_mut(id)) {
                cat.truce = false;
                cat.floor = 0.0;
                debug_assert!(cat.role != Role::Player);
            }
        }
    }
}
