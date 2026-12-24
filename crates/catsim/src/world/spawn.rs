use super::{Car, Clan, World};
use crate::cat::{Care, Cat, Feelings, Personality, Pose, Posture, Role, Scar, Traits};
use crate::design::Design;
use crate::math::{Point, Rng};
use crate::mind::Mind;
use crate::movement::Motion;
use crate::names::{CAT_NAMES, DOG_NAMES};
use crate::species::Species;
use crate::town::BlockKind;

/// Who a cat is before chance fills in the rest.
pub(super) struct Newcomer {
    pub clan: Option<u32>,
    pub role: Role,
    pub home: usize,
    /// Looks. `None` draws one.
    pub seed: Option<u32>,
}

impl World {
    pub(super) fn populate(&mut self) {
        let mut id = 0;
        for d in 0..self.plan.districts.len() {
            let district = &self.plan.districts[d];
            let Some(plan) = district.clan.clone() else {
                continue;
            };
            id += 1;
            let homes: Vec<usize> = district
                .blocks
                .iter()
                .map(|b| b.row * self.plan.grid.columns + b.column)
                .collect();
            // Clans take turns: each one waits longer for its first attack.
            let attack_in = 110.0 + f64::from(id) * 90.0;
            self.clans.push(Clan {
                id,
                name: plan.name,
                color: plan.color,
                leader: None,
                rival: true,
                attack_in,
            });
            for &block in &homes {
                self.turf[block].owner = Some(id);
            }
            let newcomer = Newcomer {
                clan: Some(id),
                role: Role::Leader,
                home: homes[0],
                seed: Some(plan.leader_seed),
            };
            let l = self.spawn_cat(newcomer);
            let leader = &mut self.cats[l];
            leader.name = plan.leader;
            leader.scale = 1.16;
            leader.girth = 0.006;
            leader.traits.strength = 1.55;
            leader.traits.boldness = 1.0;
            let leader = leader.id;
            self.clans.last_mut().expect("just added").leader = Some(leader);
            for k in 1..=6 {
                let home = homes[k % homes.len()];
                self.spawn_cat(Newcomer {
                    clan: Some(id),
                    role: Role::Member,
                    home,
                    seed: None,
                });
            }
            for block in homes {
                self.scent_block(block, id);
            }
        }
        for k in 0..self.plan.strays.len() {
            let home = self.plan.strays[k];
            self.spawn_cat(Newcomer {
                clan: None,
                role: Role::Stray,
                home,
                seed: None,
            });
        }
        self.house_dogs();
        for id in 0..7 {
            let car = Car::new(id, self.town.grid, &mut self.rng);
            self.traffic.push(car);
        }
        for _ in 0..26 {
            self.spawn_prey();
        }
    }

    /// Adds a cat somewhere free around its home block and returns its position in the list.
    pub(super) fn spawn_cat(&mut self, who: Newcomer) -> usize {
        let id = self.new_id();
        let r = &mut self.rng;
        let seed = who.seed.unwrap_or_else(|| r.int(1, 1_000_000) as u32);
        let block = &self.town.blocks[who.home];
        let mut at = block.den;
        for _ in 0..40 {
            let (x, z) = (
                block.x + r.range(-20.0, 20.0),
                block.z + r.range(-20.0, 20.0),
            );
            let free = self
                .town
                .collision
                .overlap(x, z, (0.02, 1.5), 0.35)
                .is_none();
            if free && self.town.nav.cost_at(x, z) == 1 {
                at = Point { x, z };
                break;
            }
        }
        let name = r.pick(&CAT_NAMES).to_owned();
        let scale = r.range(0.9, 1.08);
        let girth = if r.chance(0.2) {
            r.range(0.004, 0.012)
        } else {
            r.range(0.0, 0.003)
        };
        let strength = r.range(0.75, 1.15);
        let y = self.town.collision.terrain.floor(at.x, at.z);
        let motion = Motion::new(at.x, y, at.z, r.range(-3.0, 3.0));
        let mind = Mind::new(at, r.range(0.0, 6.0), r.side(), r.range(0.0, 0.3));
        let is_rival = who.clan.is_some_and(|c| !super::is_player_clan(c));
        let scarred = r.chance(if is_rival { 0.6 } else { 0.3 });
        let scars = if scarred {
            vec![Scar::random(r)]
        } else {
            Vec::new()
        };
        let nature = Nature::of(seed);
        self.cats.push(Cat {
            id,
            name,
            species: Species::Cat,
            clan: who.clan,
            role: who.role,
            seed,
            scale,
            girth,
            age: nature.age,
            traits: Traits {
                strength,
                ..nature.traits
            },
            last_pose: Pose::of(&motion),
            motion,
            health: 100.0,
            morale: 1.0,
            hunger: 0.2,
            wounds: [0.0; 4],
            scars,
            feelings: Feelings::default(),
            wet: 0.0,
            care: if who.role == Role::Player {
                Care::default()
            } else {
                nature.care
            },
            tending: None,
            gesture: None,
            truce: false,
            floor: 0.0,
            ability: None,
            slowed: 0.0,
            posture: Posture::Stand,
            look: None,
            carry: None,
            action: None,
            combo: 0,
            cooldown: 0.0,
            blink_cooldown: 0.0,
            pouncing: false,
            down_left: 0.0,
            lost: false,
            idle: 0.0,
            safe_from_cars_until: 0,
            voiced_at: None,
            trail: at,
            home: who.home,
            trust: Vec::new(),
            bonds: Vec::new(),
            mind,
        });
        self.cats.len() - 1
    }

    /// One dog per scrapyard, and one for every few back gardens. Their natures are spread evenly, so
    /// every town has some to fear and some to laugh at. None lives where a player starts.
    fn house_dogs(&mut self) {
        const GARDENS_PER_DOG: usize = 6;
        let start = self.plan.start_block;
        let scrapyards = self.town.blocks.iter();
        let mut yards: Vec<Point> = scrapyards
            .filter(|b| b.kind == BlockKind::Scrapyard && b.id != start)
            .map(|b| b.den)
            .collect();
        let gardens = self.town.lots.iter().filter(|l| {
            self.town.grid.block_at(l.x, l.z) != Some(start) && self.town.nav.cost_at(l.x, l.z) == 1
        });
        yards.extend(gardens.skip(2).step_by(GARDENS_PER_DOG));
        let mut r = Rng::new(self.town.seed ^ 0x0d06_0d06);
        let n = yards.len();
        let shift = r.int(0, n.max(1) as i32 - 1) as usize;
        for (k, yard) in yards.into_iter().enumerate() {
            // Scrapyards come first and get the fierce end.
            let rank = if k < 2 {
                n - 1 - k
            } else {
                (k + shift) % (n - 2).max(1)
            };
            let mettle = (rank as f64 + r.unit()) / n as f64;
            self.spawn_dog(yard, mettle, &mut r, k + shift);
        }
    }

    fn spawn_dog(&mut self, yard: Point, mettle: f64, r: &mut Rng, k: usize) {
        let home = self.town.grid.block_at(yard.x, yard.z).unwrap_or(0);
        let i = self.spawn_cat(Newcomer {
            clan: None,
            role: Role::Dog,
            home,
            seed: Some(r.int(1, 1_000_000) as u32),
        });
        let mut near = |v: f64| (v + r.range(-0.12, 0.12)).clamp(0.0, 1.0);
        let (boldness, skittish, dominant) = (near(mettle), near(1.0 - mettle), near(mettle));
        let dog = &mut self.cats[i];
        dog.species = Species::Dog;
        dog.name = DOG_NAMES[k % DOG_NAMES.len()].into();
        // Size says little about nerve.
        dog.scale = r.range(0.7, 1.25);
        dog.girth = 0.0;
        dog.scars.clear();
        dog.care = Care::default();
        dog.traits.boldness = boldness;
        dog.traits.personality.skittish = skittish;
        dog.traits.personality.dominant = dominant;
        dog.mind.drives.post = Some(yard);
        self.place(i, yard.x, 0.3, yard.z);
    }

    /// Puts a cat down somewhere, standing still.
    pub(crate) fn place(&mut self, i: usize, x: f64, y: f64, z: f64) {
        let floor = self.town.collision.ground(x, z, y + 0.4).y;
        let cat = &mut self.cats[i];
        cat.motion = Motion::new(x, floor, z, cat.motion.yaw);
        cat.last_pose = Pose::of(&cat.motion);
        cat.trail = Point { x, z };
        cat.mind.forget_route();
        cat.mind.route.last = Point { x, z };
    }
}

/// What follows from the looks alone, so that the same cat always has the same character.
/// Adults only: kittens will need rules of their own.
struct Nature {
    age: f64,
    traits: Traits,
    care: Care,
}

impl Nature {
    fn of(seed: u32) -> Self {
        let mut r = Rng::new(seed ^ 0x5eed_cafe);
        let drawn = r.range(1.5, 11.0);
        let age = Design::read(seed).map_or(drawn, |d| d.years());
        let personality = Personality {
            skittish: r.unit(),
            outgoing: r.unit(),
            dominant: r.unit(),
            spontaneous: r.unit(),
            friendly: r.unit(),
        };
        // Skittish cats are rarely bold, and old ones slow down.
        let boldness = (0.95 - 0.55 * personality.skittish + r.range(-0.25, 0.1)).clamp(0.15, 0.95);
        let energy = (r.unit() * 1.1 - (age - 5.0) * 0.03).clamp(0.0, 1.0);
        let hates_rain = r.unit();
        let lives_rough = r.chance(0.3);
        let mut care = Care {
            coat: r.range(0.7, 0.95),
            ..Care::default()
        };
        if lives_rough {
            care.ticks = r.int(0, 2) as u8;
            care.neck_ticks = r.int(0, 1) as u8;
            care.coat -= 0.2;
        }
        Self {
            age,
            traits: Traits {
                strength: 1.0,
                boldness,
                personality,
                energy,
                hates_rain,
                responses: Vec::new(),
            },
            care,
        }
    }
}
